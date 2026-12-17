//! Online play from the menus: the ONLINE row of the MULTIPLAYER page, the ONLINE page's
//! CREATE GAME and JOIN GAME, the room list and the room (**ours, chosen, not measured**; the
//! order is Omega's, `docs/networking/online-lobby.md` parts 1 and 2, the protocol is
//! `oag-net`'s, part 5).
//!
//! **Connect.** Omega's PSN login has no counterpart: ONLINE asks for the lobby's address, the
//! SHA-256 of its certificate and a name, one on-screen keyboard each, and remembers the
//! answers (`settings.online`), so the next visit is OK, OK, OK. The connection is made off the
//! frame thread; the lobby's welcome opens the ONLINE page.
//!
//! **Create.** CREATE GAME is the RACE page, Track Select and Ship Select, exactly as LAN's
//! HOST GAME walks them; the launch makes a room of those choices on the lobby instead of a
//! race. **Join.** JOIN GAME is Ship Select, then the lobby's list of rooms (only those this
//! machine can join are enabled); the pick travels as the ready. Both end in the room, on the
//! join screen in its lobby form: who is in, who is ready, the owner's START.
//!
//! **Race and back.** The lobby's hand-off becomes the ordinary network race (the same
//! `Pending` and launch LAN uses) with the seat token; the lobby connection stays open and is
//! polled in every stage, and when the menus reopen after the race the room is shown again.
//!
//! Everything runs on [`oag_ui_screens::join`], in the LAN screen's place on the activity stack (`Screen::Lan`): only one of
//! the two is ever live.

use crate::net_play::Pending;
use crate::online_screen::with_port;
use anyhow::Result;
use log::{error, info, warn};
use oag_gameplay::input::Button;
use oag_net::online::client::{Handoff, LobbyClient};
use oag_net::wire::online::{Edition, RoomSettings};
use oag_thread::Task;
use oag_ui::menu::nav::Nav;
use oag_ui_screens::join::{Event, Join, Labels};
use oag_ui_screens::prompt;
use web_time::{Duration, Instant};

use crate::app::overlay::{OnlineField as Field, Prompt, Purpose};

use crate::app::screen_stage::Screen as StackScreen;

use super::Session;

mod certificate;
mod poll;
mod rejoin;
mod room;
mod screen;

/// The name the lobby's name field opens on: the shared player name (the lobby's keys are lower
/// case), else what the last connection went by, else the login name.
fn lobby_name(saved: &str, player: &crate::settings::Player) -> String {
    if let Some(name) = player.name() {
        name.to_ascii_lowercase()
    } else if !saved.is_empty() {
        saved.to_string()
    } else {
        super::lan::player_name()
    }
}

/// How often the room list is asked for again while it is on screen. **Chosen.**
const REFRESH: Duration = Duration::from_millis(1000);

/// The longest a name may be. **Chosen**: the lobby's own limit is checked server side, and a
/// refusal reads as a notice.
/// How long a refusal stays on the room screen. **Chosen.**
const NOTICE_FOR: Duration = Duration::from_secs(5);

const NAME_LIMIT: usize = 16;

/// Where online play is. Lives on the session because the lobby connection outlives the menu
/// stage: the race, and the menus after it, run while it does.
pub(crate) struct Online {
    step: Step,
    lobby: Option<LobbyClient>,
    /// The typed answers while the connect step runs.
    address: String,
    hash: String,
    name: String,
    /// What this machine can race, said in the hello.
    editions: Vec<Edition>,
    /// The ship picked for the room, sent as the ready.
    team: String,
    /// The settings of the room being made (CREATE), set when its launch is pressed.
    pick_sent: bool,
    asked_list: Option<Instant>,
    /// A message for the screen, shown until the next step replaces it.
    notice: Option<(String, Instant)>,
    /// The people in the room when the race was handed off, by seat: the race's end screens
    /// call them by these names.
    seat_names: Vec<String>,
    /// The seat of a race still running that REJOIN RACE offers back (`rejoin`).
    offer: Option<crate::net_play::rejoin::Rejoin>,
    /// The race was dialled from a record, so no lobby is behind it.
    rejoined: bool,
    /// HOST GAME was chosen: the room being made is one this machine hosts.
    host_wanted: bool,
    /// This machine as the host of the room it owns (ADR-0092), from the offer until the room
    /// is left.
    hosting: Option<crate::online::Hosting>,
    /// The lobby's address as the link reached it: its family is the hosting port's.
    lobby_peer: Option<std::net::IpAddr>,
    /// The certificate the lobby showed this link: what a hosting offer is signed for.
    lobby_hash: Option<[u8; 32]>,
    /// The profile's key (`crate::identity`): named in the lobby hello, it signs this
    /// player's inputs in a player-hosted race and a hosted race's checkpoints.
    key: Option<std::sync::Arc<oag_net::online::hostkey::PlayerKey>>,
}

enum Step {
    /// Dialling the race a record says this person was in, to see it is still there.
    Probing(Task<Result<oag_net::wt::WtLink>>),
    /// REJOIN RACE is on screen.
    Offered,
    /// Asking for `Field`.
    Typing,
    /// Dialling the lobby (off the frame thread).
    Connecting(Task<(Result<oag_net::wt::WtLink>, Edition)>),
    /// Said hello, waiting for the lobby's welcome (or its refusal).
    Hello,
    /// A message on screen with only BACK: the lobby closed, a race could not start.
    Notice,
    /// Welcomed: the ONLINE page is on screen.
    Hub,
    /// CREATE GAME's RACE page, Track Select and Ship Select.
    Settings,
    /// The room owner's ROOM SETTINGS: the same RACE page and pickers, seeded with the room's own
    /// settings, and START sends an edit instead of making a room.
    Editing,
    /// JOIN GAME's Ship Select.
    ShipPick,
    /// The room list.
    List,
    /// In a room.
    Room,
    /// The lobby handed a race over: dialling its port.
    Dialing(Task<Result<oag_net::wt::WtLink>>, Handoff),
    /// Said hello to the race, waiting for the welcome.
    Waiting(Box<Pending>),
}

impl Session {
    fn online_say(&self, id: &str, english: &str) -> String {
        self.shell
            .as_ref()
            .and_then(|shell| shell.strings.get(id))
            .unwrap_or(english)
            .to_string()
    }

    /// ONLINE on the MULTIPLAYER page: starts the connect step.
    pub(crate) fn open_online(&mut self) {
        if !self.stack.menus().is_some() || self.shell.is_none() {
            return;
        }
        let saved = self.settings.online.clone();
        self.online = Some(Online {
            step: Step::Typing,
            lobby: None,
            address: saved.address,
            hash: saved.hash,
            name: lobby_name(&saved.name, &self.settings.player),
            // See `lobby_name`.
            editions: Vec::new(),
            team: String::new(),
            pick_sent: false,
            asked_list: None,
            notice: None,
            seat_names: Vec::new(),
            offer: None,
            rejoined: false,
            host_wanted: false,
            hosting: None,
            lobby_peer: None,
            lobby_hash: None,
            key: None,
        });
        if !self.begin_rejoin_offer() {
            self.open_online_prompt(Field::Address);
        }
    }

    /// [`crate::mods::race_mods::edition_reader`] of the title open here.
    fn online_edition(&self) -> impl FnOnce() -> Edition + Send + 'static {
        let shell = self.shell.as_ref();
        crate::mods::race_mods::edition_reader(
            shell.map_or("", |s| s.title.name).to_string(),
            shell.map_or_else(String::new, |s| s.platform.to_string()),
            self.settings.mods.clone(),
            self.settings.mod_settings.clone(),
        )
    }

    fn open_online_prompt(&mut self, field: Field) {
        let Some(online) = &mut self.online else {
            return;
        };
        online.step = Step::Typing;
        let (title_id, title, hint_id, hint, initial, limit, keys) = match field {
            Field::Address => (
                "OAG_ONLINE_ADDRESS_TITLE",
                "LOBBY ADDRESS",
                "OAG_ONLINE_ADDRESS_HINT",
                "THE SERVER'S ADDRESS, e.g. race.example.org",
                online.address.clone(),
                60,
                prompt::ADDRESS_KEYS,
            ),
            Field::Hash => (
                "OAG_ONLINE_HASH_TITLE",
                "LOBBY CERTIFICATE",
                "OAG_ONLINE_HASH_HINT",
                "THE 64 DIGITS THE SERVER'S OWNER GIVES YOU",
                online.hash.clone(),
                64,
                "0123456789abcdef",
            ),
            Field::Name => (
                "OAG_ONLINE_NAME_TITLE",
                "YOUR NAME",
                "OAG_ONLINE_NAME_HINT",
                "HOW THE OTHER PLAYERS SEE YOU",
                online.name.clone(),
                NAME_LIMIT,
                "abcdefghijklmnopqrstuvwxyz0123456789-_",
            ),
        };
        let labels = prompt::Labels {
            title: self.online_say(title_id, title),
            delete: self.online_say("OAG_KEYBOARD_DELETE", "DEL"),
            accept: self.online_say("OAG_KEYBOARD_ACCEPT", "OK"),
            hint: self.online_say(hint_id, hint),
        };
        if let Some(stage) = self.stack.menus_mut() {
            stage.prompt = Some(Prompt::typing(
                Purpose::Online(field),
                prompt::Keyboard::with_keys(labels, &initial, limit, keys),
            ));
        }
    }

    /// A typed answer was accepted: the next question, or the connection.
    pub(crate) fn online_field_entered(&mut self, field: Field, text: &str) {
        let text = text.trim().to_string();
        let Some(online) = &mut self.online else {
            return;
        };
        match field {
            Field::Address => {
                online.address = text;
                self.open_online_prompt(Field::Hash);
            }
            Field::Hash => {
                let hash = text.to_lowercase();
                match oag_net::wt::Trust::from_field(&hash) {
                    Ok(_) => {
                        online.hash = hash;
                        self.open_online_prompt(Field::Name);
                    }
                    Err(e) => {
                        let why = format!("{e:#}");
                        self.online_fail(&why);
                    }
                }
            }
            Field::Name => {
                online.name = text;
                self.online_connect();
            }
        }
    }

    fn online_connect(&mut self) {
        let Some(online) = &mut self.online else {
            return;
        };
        let addr = with_port(&online.address);
        let Ok(trust) = oag_net::wt::Trust::from_field(&online.hash) else {
            self.online_fail("the certificate hash is not 64 hex digits");
            return;
        };
        info!("online: dialling {addr}");
        let edition = self.online_edition();
        let Some(online) = &mut self.online else {
            return;
        };
        online.step = Step::Connecting(Task::spawn("online-connect", move || {
            (oag_net::wt::connect_trusting(&addr, &trust), edition())
        }));
        let hint = self.online_say("OAG_ONLINE_CONNECTING", "CONNECTING...");
        self.show_online_screen(self.online_waiting_screen(hint));
    }

    fn online_waiting_screen(&self, hint: String) -> Join {
        let strings = self.shell.as_ref().map(|shell| &shell.strings);
        let mut labels = strings.map_or_else(
            || Labels::read(&oag_ui::language::StringTable::from_xml("<Strings/>")),
            Labels::read_online_list,
        );
        labels.hint = hint;
        Join::new(labels, 0).as_list()
    }

    /// Back to the connect step's first question with `why` on the screen.
    fn online_fail(&mut self, why: &str) {
        let failed = self.online_say("OAG_ONLINE_FAILED", "COULD NOT CONNECT");
        self.online_fail_saying(format!("{failed} - {why}"));
    }

    fn online_fail_saying(&mut self, notice: String) {
        warn!("online: {notice}");
        if let Some(online) = &mut self.online {
            online.lobby = None;
        }
        self.close_lan_screen();
        self.open_online_prompt(Field::Address);
        if let Some(stage) = self.stack.menus_mut()
            && let Some(prompt) = stage.prompt.as_mut()
        {
            prompt.set_note(Some(notice));
        }
    }

    fn show_online_screen(&mut self, screen: Join) {
        self.show_lan(screen);
    }

    /// Leaves online play altogether: the connection closes and the screen goes.
    pub(crate) fn end_online(&mut self) {
        self.online = None;
        self.close_lan_screen();
        self.resupply_race_modes();
    }

    /// CREATE GAME: the RACE page, pushed over the ONLINE page so BACK returns there.
    pub(crate) fn open_online_create(&mut self) {
        let Some(stage) = self.stack.menus_mut() else {
            return;
        };
        if self.online.is_none() || !stage.menu.push("race") {
            return;
        }
        if let Some(online) = &mut self.online {
            online.step = Step::Settings;
            online.host_wanted = false;
        }
        self.resupply_race_modes();
    }

    /// HOST GAME: CREATE GAME's pages, and the room they make is hosted by this machine.
    pub(crate) fn open_online_host(&mut self) {
        self.open_online_create();
        if let Some(online) = &mut self.online
            && matches!(online.step, Step::Settings)
        {
            online.host_wanted = true;
        }
    }

    /// JOIN GAME: Ship Select, then the list.
    pub(crate) fn open_online_join(&mut self) {
        let Some(online) = &mut self.online else {
            return;
        };
        online.step = Step::ShipPick;
        if !self.open_ship_picker() {
            // A title with no Ship Select: the settings' team stands.
            self.launch_from_settings();
        }
    }

    /// Whether the RACE page is CREATE GAME's settings step.
    pub(crate) fn online_creating(&self) -> bool {
        matches!(
            &self.online,
            Some(Online {
                step: Step::Settings | Step::Editing,
                ..
            })
        )
    }

    /// Whether JOIN GAME is in its Ship Select.
    pub(crate) fn online_picking_ship(&self) -> bool {
        matches!(
            &self.online,
            Some(Online {
                step: Step::ShipPick,
                ..
            })
        )
    }

    /// Ends a step whose page the menu has left by BACK, and the connection with the ONLINE
    /// page; cancels the connect step when its keyboard was.
    pub(crate) fn sync_online(&mut self) {
        let Some(online) = &self.online else {
            return;
        };
        let Some(stage) = self.stack.menus() else {
            return;
        };
        let page = stage.menu.page().id.as_str();
        let screens = self.stack.pickers().is_some()
            || self.stack.lan_screen().is_some()
            || stage.prompt.is_some();
        let gone = match &online.step {
            Step::Typing => stage.prompt.is_none(),
            Step::Hub => page != "online" && !screens,
            Step::Settings | Step::Editing => page != "race" && !screens,
            Step::ShipPick => !screens,
            _ => false,
        };
        if !gone {
            return;
        }
        if matches!(online.step, Step::Editing) {
            self.online_back_to_room();
            return;
        }
        let back_to_hub =
            matches!(online.step, Step::Settings | Step::ShipPick) && online.lobby.is_some();
        if back_to_hub {
            if let Some(online) = &mut self.online {
                online.step = Step::Hub;
            }
            self.resupply_race_modes();
        } else {
            self.end_online();
        }
    }
}

#[cfg(test)]
mod tests;
