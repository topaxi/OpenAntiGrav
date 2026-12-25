//! Carrying out what [`super::flow`] decides: the keyboards, the screens of rows, the dial and
//! the saved settings.

use log::{info, warn};
use oag_net::wt::CertRefusal;
use oag_thread::Task;
use oag_ui_screens::join::{Join, Labels};
use oag_ui_screens::prompt;

use crate::app::overlay::{OnlineField as Field, Prompt, Purpose};
use crate::app::stage::StageKind;
use crate::settings::player::{MAX_NAME, NAME_KEYS};

use super::flow::{Action, Effect, Failure, Flow, Screen};
use super::{Online, Session, Step, host};

impl Session {
    /// ONLINE on the MULTIPLAYER page: starts the connect step.
    pub(crate) fn open_online(&mut self) {
        if !self.stack.menus().is_some() || self.shell.is_none() {
            return;
        }
        let flow = Flow::new(
            self.lobby.default_address(),
            self.settings.player.name.clone(),
            super::suggested_name(&crate::app::session::lan::login_name()),
            self.settings.online.clone(),
        );
        self.online = Some(Online {
            step: Step::Typing,
            lobby: None,
            flow,
            address: String::new(),
            editions: Vec::new(),
            team: String::new(),
            livery: String::new(),
            pick_sent: None,
            repick: false,
            back_from_race: false,
            asked_list: None,
            unshown: false,
            mode_opened: false,
            notice: None,
            seat_names: Vec::new(),
            player_hosted_race: false,
            offer: None,
            rejoined: false,
            host_wanted: false,
            hosting: None,
            parted: None,
            withdrawn: false,
            leaving: None,
            families: host::Families::default(),
            lobby_way: None,
            through: None,
            lobby_hash: None,
            key: None,
        });
        if !self.begin_rejoin_offer() {
            self.online_opening(None);
        }
    }

    /// The ordinary way in, with `why` a rejoin did not happen where one was tried.
    pub(super) fn online_opening(&mut self, why: Option<String>) {
        let Some(online) = &mut self.online else {
            return;
        };
        let effects = online.flow.open();
        self.online_run(effects);
        let Some(why) = why else {
            return;
        };
        let typing = self
            .stack
            .menus_mut()
            .and_then(|stage| stage.prompt.as_mut());
        match (typing, &mut self.online) {
            (Some(prompt), _) => prompt.set_note(Some(why)),
            // Said after the welcome.
            (None, Some(online)) => online.notice = Some((why, web_time::Instant::now())),
            (None, None) => {}
        }
    }

    /// Asks the flow for what follows, and carries it out.
    pub(super) fn online_flow(&mut self, decide: impl FnOnce(&mut Flow) -> Vec<Effect>) {
        let Some(online) = &mut self.online else {
            return;
        };
        let effects = decide(&mut online.flow);
        self.online_run(effects);
    }

    fn online_run(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Ask {
                    field,
                    initial,
                    why,
                } => self.online_ask(field, &initial, why.as_ref()),
                Effect::Connect => self.online_connect(),
                Effect::Show(screen) => self.online_show(screen),
                Effect::Save(saved) => {
                    let host_port = self.settings.online.host_port;
                    self.settings.online = crate::settings::Online { host_port, ..saved };
                    if let Err(e) = self.save_settings() {
                        warn!("online: cannot remember the lobby: {e:#}");
                    }
                }
                Effect::Name(name) => {
                    self.settings.player.set_name(&name);
                    if let Err(e) = self.save_settings() {
                        warn!("online: cannot remember the player name: {e:#}");
                    }
                }
                Effect::Hub => self.online_show_hub(),
                Effect::Leave => self.end_online(),
            }
        }
    }

    fn online_ask(&mut self, field: Field, initial: &str, why: Option<&Failure>) {
        if self.online.is_none() {
            return;
        }
        self.close_lan_screen();
        if let Some(online) = &mut self.online {
            online.step = Step::Typing;
        }
        let (title_id, title, hint_id, hint, limit, keys) = match field {
            Field::Address => (
                "OAG_ONLINE_ADDRESS_TITLE",
                "LOBBY ADDRESS",
                "OAG_ONLINE_ADDRESS_HINT",
                "THE SERVER'S ADDRESS, e.g. race.example.org",
                60,
                prompt::ADDRESS_KEYS,
            ),
            Field::Hash => (
                "OAG_ONLINE_HASH_TITLE",
                "LOBBY CERTIFICATE",
                "OAG_ONLINE_HASH_HINT",
                "THE SERVER OWNER'S 64 DIGITS, OR LEAVE EMPTY",
                64,
                "0123456789abcdef",
            ),
            Field::Name => (
                "OAG_ONLINE_NAME_TITLE",
                "YOUR NAME",
                "OAG_ONLINE_NAME_HINT",
                "HOW THE OTHER PLAYERS SEE YOU",
                MAX_NAME,
                NAME_KEYS,
            ),
        };
        let labels = prompt::Labels {
            title: self.online_say(title_id, title),
            delete: self.online_say("OAG_KEYBOARD_DELETE", "DEL"),
            accept: self.online_say("OAG_KEYBOARD_ACCEPT", "OK"),
            hint: self.online_say(hint_id, hint),
        };
        let note = why.map(|why| self.online_reason(why));
        if let Some(stage) = self.stack.menus_mut() {
            let mut asked = Prompt::typing(
                Purpose::Online(field),
                prompt::Keyboard::with_keys(labels, initial, limit, keys),
            );
            asked.set_note(note);
            stage.prompt = Some(asked);
        }
    }

    /// A typed answer was accepted.
    pub(crate) fn online_field_entered(&mut self, field: Field, text: &str) {
        self.online_flow(|flow| flow.entered(field, text));
    }

    /// A keyboard was closed without an answer.
    pub(super) fn online_cancelled(&mut self) {
        self.online_flow(Flow::cancelled);
    }

    /// LOBBY on the ONLINE page: the lobby's address and the name.
    pub(crate) fn open_online_lobby(&mut self) {
        if matches!(&self.online, Some(online) if matches!(online.step, Step::Hub)) {
            self.online_flow(Flow::open_lobby);
        }
    }

    /// A row of the screen of rows.
    pub(super) fn online_chose(&mut self, row: Option<usize>) {
        let Some(Online {
            step: Step::Choosing(screen),
            ..
        }) = &self.online
        else {
            return;
        };
        let screen = screen.clone();
        let action = match row {
            Some(n) => match screen.actions().get(n) {
                Some(action) => *action,
                None => return,
            },
            None => Action::Back,
        };
        self.online_flow(|flow| flow.chose(&screen, action));
    }

    /// The line a screen of rows says over them: why it is here, or which lobby it is.
    fn online_screen_line(&self, screen: &Screen) -> String {
        match screen {
            Screen::Failed(why) => self.online_reason(why),
            Screen::Lobby { .. } => self.online_lobby_line().unwrap_or_default(),
        }
    }

    /// Whether another player's machine runs the race handed off: always on a LAN.
    pub(crate) fn race_is_a_players(&self) -> bool {
        self.online
            .as_ref()
            .is_none_or(|online| online.player_hosted_race)
    }

    /// The line under the ONLINE page's rows: which lobby it is on, or, where the title draws no
    /// second line under a row, what CREATE GAME and HOST GAME say there.
    pub(crate) fn online_page_line(&self) -> Option<String> {
        let row = self
            .stack
            .menus()
            .filter(|stage| stage.menu.page().id == "online" && stage.skin.help_text().is_none())
            .and_then(|stage| {
                let page = stage.menu.page();
                let at = stage.menu.selected();
                match page.meta.get(at)?.id.as_deref()? {
                    "online_create" | "online_host" => page.subtitles.get(at)?.as_ref(),
                    _ => None,
                }
            })
            .map(|line| line.to_uppercase());
        row.or_else(|| self.online_lobby_line())
    }

    /// `LOBBY: host`, of the lobby online play is pointed at.
    pub(crate) fn online_lobby_line(&self) -> Option<String> {
        let shown = self.online.as_ref()?.flow.shown().to_uppercase();
        Some(
            self.online_say("OAG_ONLINE_LOBBY_LINE", "LOBBY: %s")
                .replace("%s", &shown),
        )
    }

    fn online_show(&mut self, screen: Screen) {
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let mut labels = Labels::read(&shell.strings);
        labels.title = match screen {
            Screen::Failed(_) => self.online_say("OAG_ONLINE_PAGE_TITLE", "ONLINE"),
            Screen::Lobby { .. } => self.online_say("OAG_ONLINE_LOBBY", "LOBBY"),
        };
        labels.hint = self.online_screen_line(&screen);
        let rows = screen
            .actions()
            .iter()
            .map(|action| self.online_action_label(*action))
            .collect();
        if let Screen::Failed(why) = &screen {
            warn!("online: {why:?}");
        }
        if let Some(online) = &mut self.online {
            // A lobby that failed is gone; the LOBBY screen stands over one still joined.
            if matches!(screen, Screen::Failed(_)) {
                online.lobby = None;
                online.hosting = None;
            }
            online.step = Step::Choosing(screen);
        }
        self.show_online_screen(Join::new(labels, 0).with_actions(rows));
    }

    fn online_action_label(&self, action: Action) -> String {
        let (id, english) = match action {
            Action::TryAgain => ("OAG_ONLINE_RETRY", "TRY AGAIN"),
            Action::ChangeLobby => ("OAG_ONLINE_CHANGE_LOBBY", "CHANGE LOBBY"),
            Action::EnterAddress => ("OAG_ONLINE_NEW_ADDRESS", "ENTER ADDRESS"),
            Action::DefaultLobby => ("OAG_ONLINE_DEFAULT_LOBBY", "DEFAULT LOBBY"),
            Action::Name => ("OAG_ONLINE_NAME", "NAME"),
            Action::Back => ("OAG_MENU_BACK", "BACK"),
        };
        self.online_say(id, english)
    }

    /// The ONLINE page of the lobby joined.
    fn online_show_hub(&mut self) {
        let Some(online) = &mut self.online else {
            return;
        };
        online.step = Step::Hub;
        self.close_lan_screen();
        if let Some(stage) = self.stack.menus_mut()
            && stage.menu.page().id != "online"
        {
            stage.menu.push("online");
        }
    }

    fn online_connect(&mut self) {
        let Some(online) = &mut self.online else {
            return;
        };
        let (addr, hash) = online.flow.dial();
        // A lobby already joined is left, with its page.
        online.lobby = None;
        online.hosting = None;
        online.leaving = None;
        online.withdrawn = false;
        online.address.clone_from(&addr);
        let trust = self.lobby.trust(&hash);
        let edition = self.online_edition();
        if let Some(stage) = self.stack.menus_mut()
            && stage.menu.page().id == "online"
        {
            stage.menu.back();
            let _ = stage.menu.take_nav();
        }
        info!("online: dialling {addr}");
        let Some(online) = &mut self.online else {
            return;
        };
        online.lobby_way = trust.as_ref().ok().map(|trust| oag_net::wt::Through {
            addr: addr.clone(),
            trust: trust.clone(),
        });
        online.step = Step::Connecting(Task::spawn("online-connect", move || {
            (
                trust.and_then(|trust| {
                    let link = oag_net::wt::connect_trusting(&addr, &trust)?;
                    let other = oag_net::wt::OtherFamily::of(&link, &addr, &trust);
                    Ok((link, other))
                }),
                edition(),
            )
        }));
        let hint = self.online_say("OAG_ONLINE_CONNECTING", "CONNECTING...");
        self.show_online_screen(self.online_waiting_screen(hint));
    }

    /// The dial failed; `error` is `None` when the connection thread died without an answer.
    pub(super) fn online_connect_failed(&mut self, error: Option<anyhow::Error>) {
        let why = error.as_ref().map_or_else(
            || "the connection thread stopped".to_string(),
            |e| format!("{e:#}"),
        );
        warn!("online: cannot connect: {why}");
        let failure = error
            .as_ref()
            .and_then(|error| error.downcast_ref::<CertRefusal>())
            .map_or(Failure::Unreachable, |refusal| {
                Failure::Certificate(*refusal)
            });
        self.online_flow(|flow| flow.failed(failure));
    }

    pub(super) fn online_waiting_screen(&self, hint: String) -> Join {
        let strings = self.shell.as_ref().map(|shell| &shell.strings);
        let mut labels = strings.map_or_else(
            || Labels::read(&oag_ui::language::StringTable::from_xml("<Strings/>")),
            Labels::read_online_list,
        );
        labels.title = self.online_say("OAG_ONLINE_PAGE_TITLE", "ONLINE");
        labels.hint = hint;
        Join::new(labels, 0).as_list()
    }

    pub(super) fn show_online_screen(&mut self, screen: Join) {
        self.show_lan(screen);
    }

    /// Leaves online play altogether: the connection closes and the screen goes.
    pub(crate) fn end_online(&mut self) {
        self.online = None;
        // The ONLINE page needs a lobby: its rows do nothing without one.
        if self.online_unwind_to_page()
            && let Some(stage) = self.stack.menus_mut()
        {
            stage.menu.back();
            let _ = stage.menu.take_nav();
        }
        self.resupply_race_modes();
    }

    /// Takes the RACE page, a selection screen and the online screen from over the ONLINE
    /// page; whether the menus are on it then.
    pub(super) fn online_unwind_to_page(&mut self) -> bool {
        self.close_lan_screen();
        let found = self
            .stack
            .menus_mut()
            .is_some_and(|stage| stage.menu.unwind_to("online"));
        if found && self.stack.screen().is_some() {
            for popped in self.stack.unwind_to(StageKind::Menu) {
                self.ended_with(popped);
            }
        }
        found
    }

    /// Why a lobby was not joined, in the player's language where the game can say it.
    fn online_reason(&self, why: &Failure) -> String {
        match why {
            Failure::Unreachable => {
                let shown = self
                    .online
                    .as_ref()
                    .map_or_else(String::new, |online| online.flow.shown().to_uppercase());
                self.online_say("OAG_ONLINE_UNREACHABLE", "COULD NOT REACH %s")
                    .replace("%s", &shown)
            }
            Failure::Certificate(refusal) => self.online_refusal(*refusal),
            Failure::Versions => {
                let strings = self.shell.as_ref().map(|shell| &shell.strings);
                crate::lan_list::versions_line(strings)
            }
            Failure::Name(said) | Failure::Said(said) => said.to_uppercase(),
        }
    }

    fn online_refusal(&self, refusal: CertRefusal) -> String {
        let (id, english) = match refusal {
            CertRefusal::WrongName => (
                "OAG_ONLINE_CERT_NAME",
                "THE CERTIFICATE IS FOR ANOTHER DOMAIN",
            ),
            CertRefusal::Expired => (
                "OAG_ONLINE_CERT_EXPIRED",
                "THE SERVER'S CERTIFICATE HAS EXPIRED",
            ),
            CertRefusal::NotYetValid => (
                "OAG_ONLINE_CERT_EARLY",
                "CERTIFICATE NOT VALID YET: CHECK YOUR CLOCK",
            ),
            CertRefusal::UnknownAuthority => (
                "OAG_ONLINE_CERT_AUTHORITY",
                "THE CERTIFICATE HAS NO TRUSTED ISSUER",
            ),
            CertRefusal::HashMismatch => (
                "OAG_ONLINE_CERT_HASH",
                "THE CERTIFICATE DOES NOT MATCH THE HASH",
            ),
            CertRefusal::Other => (
                "OAG_ONLINE_CERT_REFUSED",
                "THE SERVER'S CERTIFICATE WAS REFUSED",
            ),
        };
        self.online_say(id, english)
    }
}
