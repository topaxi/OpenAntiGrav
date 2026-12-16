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
use oag_net::wire::online::{Edition, Refusal, RoomSettings};
use oag_thread::Task;
use oag_ui::menu::nav::Nav;
use oag_ui_screens::join::{Event, Join, Labels};
use oag_ui_screens::prompt;
use web_time::{Duration, Instant};

use crate::app::overlay::{OnlineField as Field, Prompt, Purpose};

use crate::app::screen_stage::Screen as StackScreen;

use super::Session;

mod rejoin;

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
            key: None,
        });
        if !self.begin_rejoin_offer() {
            self.open_online_prompt(Field::Address);
        }
    }

    /// What this machine says it can race, made where it is called: it reads the mods, and
    /// hashes their files.
    fn online_edition(&self) -> impl FnOnce() -> Edition + Send + 'static {
        let shell = self.shell.as_ref();
        let title = shell.map_or("", |s| s.title.name).to_string();
        let platform = shell.map_or_else(String::new, |s| s.platform.to_string());
        let switches = self.settings.mods.clone();
        let picks = self.settings.mod_settings.clone();
        move || {
            crate::mods::Mods::load(&switches).map_or_else(
                |_| Edition {
                    title: title.clone(),
                    platform: platform.clone(),
                    build: oag_net::BUILD_VERSION.to_string(),
                    ..Edition::default()
                },
                |mods| mods.edition(&title, platform.clone(), &picks),
            )
        }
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
                match oag_net::wt::parse_hash(&hash) {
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
        let (addr, hash) = (
            with_port(&online.address),
            oag_net::wt::parse_hash(&online.hash),
        );
        let Ok(hash) = hash else {
            self.online_fail("the certificate hash is not 64 hex digits");
            return;
        };
        info!("online: dialling {addr}");
        let edition = self.online_edition();
        let Some(online) = &mut self.online else {
            return;
        };
        online.step = Step::Connecting(Task::spawn("online-connect", move || {
            (oag_net::wt::connect(&addr, hash), edition())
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
        warn!("online: {why}");
        let notice = format!(
            "{} - {why}",
            self.online_say("OAG_ONLINE_FAILED", "COULD NOT CONNECT")
        );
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

    /// Opens the hosting port and offers it to the lobby as the host of a room with `settings`,
    /// signed with this profile's key. The lobby answers with the room, or a refusal that says
    /// why (the port is closed, a ban).
    fn online_offer_host(
        online: &mut Online,
        settings: RoomSettings,
        source: &str,
        port: u16,
        mods: crate::settings::Mods,
    ) -> Result<()> {
        let lobby_hash = oag_net::wt::parse_hash(&online.hash)?;
        let peer = online
            .lobby_peer
            .ok_or_else(|| anyhow::anyhow!("the lobby's address is not known"))?;
        let lobby = online
            .lobby
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("not connected to a lobby"))?;
        let key = match &online.key {
            Some(key) => key.clone(),
            None => std::sync::Arc::new(crate::identity::load_or_create()?),
        };
        let mut hosting = crate::online::Hosting::open(source, port, peer, mods)?;
        hosting.sign_with(key.clone());
        info!("online: hosting on UDP port {}", hosting.port());
        hosting.offer(lobby, &lobby_hash, &key, settings)?;
        online.hosting = Some(hosting);
        Ok(())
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

    /// The team a person goes into a room with: the settings' own, or - when a title with no
    /// Ship Select does not offer the stored one (2048 has no `Assegai`) - the title's own
    /// default, so a joiner who never saw a picker still has a pick to send as the ready.
    fn online_team(&self, options: &oag_raceplay::Options) -> String {
        let Some(shell) = self.shell.as_ref() else {
            return options.team.clone().unwrap_or_default();
        };
        crate::online_screen::room_team(
            options.team.as_deref(),
            shell.title.race.team,
            &shell.teams,
        )
    }

    /// The RACE page's choices as a room's settings, `max_players` seats.
    fn room_settings_from(
        &self,
        options: &oag_raceplay::Options,
        max_players: u8,
    ) -> Option<RoomSettings> {
        let shell = self.shell.as_ref()?;
        // The RACE page's RULES, TARGET and KILLS picks, which the launch path put on `options`.
        let picks = oag_net::race::eliminator_picks(options);
        Some(RoomSettings {
            title: shell.title.name.to_string(),
            track: options.track.clone().unwrap_or_default(),
            class: options.class.clone(),
            // A stored Head to Head or Detonator, or a mode whose package is not mounted,
            // is a Single Race here.
            mode: if shell.network_modes_withheld.contains(&options.mode) {
                oag_race::Mode::SingleRace
            } else {
                oag_net::race::network_mode(options.mode)
            }
            .name()
            .to_string(),
            max_players,
            opponents: options.opponents,
            laps: options
                .laps_override
                .map_or(0, |laps| u8::try_from(laps).unwrap_or(u8::MAX)),
            // The room-only rows (`crate::online_screen::setting_rows`): a new room has
            // rolls on, the assist allowed (chosen: Omega's list names On first) and Omega's
            // own default zone target in Zone.
            no_barrel_rolls: false,
            pilot_assist: true,
            weapons: oag_net::race::network_weapons(options),
            zone_target: if options.mode == oag_race::Mode::Zone {
                crate::online_screen::DEFAULT_ZONE_TARGET
            } else {
                0
            },
            eliminator_rules: picks.rules,
            eliminator_score_target: picks.score_target,
            eliminator_kill_target: picks.kill_target,
        })
    }

    /// The RACE page's launch while online: CREATE GAME's choices become a room, or the owner's
    /// ROOM SETTINGS become an edit of the room they are in.
    pub(crate) fn open_online_room_from_settings(&mut self) {
        let Some(options) = self.race_options.clone() else {
            return;
        };
        let editing = matches!(
            &self.online,
            Some(Online {
                step: Step::Editing,
                ..
            })
        );
        let max_players = self
            .online
            .as_ref()
            .and_then(|online| online.lobby.as_ref())
            .and_then(|lobby| lobby.room.as_ref())
            .filter(|_| editing)
            .map_or(oag_net::wire::online::MAX_PLAYERS, |room| {
                room.settings.max_players
            });
        let Some(mut settings) = self.room_settings_from(&options, max_players) else {
            return;
        };
        // The RACE page has none of the room-only rows (laps, barrel rolls, Pilot Assist, the
        // zone target): an edit keeps the room's own, which the room screen's rows set. WEAPONS
        // is on both where the page has the row, seeded with the room's (`open_online_edit`).
        if editing
            && let Some(room) = self
                .online
                .as_ref()
                .and_then(|online| online.lobby.as_ref())
                .and_then(|lobby| lobby.room.as_ref())
        {
            settings.laps = room.settings.laps;
            settings.no_barrel_rolls = room.settings.no_barrel_rolls;
            settings.pilot_assist = room.settings.pilot_assist;
            if let Some(shell) = &self.shell {
                settings.weapons = crate::rules_row::edited_weapons(
                    &shell.weapons,
                    room.settings.mode == settings.mode,
                    room.settings.weapons,
                    settings.weapons,
                );
            }
            // Changing the mode to Zone starts from Omega's default; Zone to Zone keeps the
            // room's choice, including none.
            if room.settings.mode == settings.mode {
                settings.zone_target = room.settings.zone_target;
            }
        }
        let team = self.online_team(&options);
        let host_port = crate::online::hosting_port(self.settings.online.host_port);
        let mods = self.settings.mods.clone();
        let Some(online) = &mut self.online else {
            return;
        };
        if online.lobby.is_none() {
            return;
        }
        online.team = team;
        online.pick_sent = false;
        let mut failed = None;
        if !editing && online.host_wanted {
            if let Err(e) =
                Self::online_offer_host(online, settings, &options.source, host_port, mods)
            {
                failed = Some(format!("{e:#}"));
            }
        } else if let Some(lobby) = &mut online.lobby {
            if editing {
                lobby.edit(settings);
            } else {
                lobby.create(settings);
            }
        }
        if let Some(why) = failed {
            warn!("online: cannot host: {why}");
            online.notice = Some((why.to_uppercase(), Instant::now()));
            online.step = Step::Hub;
        } else {
            online.step = Step::Room;
        }
        // The room stands over the ONLINE page, not over the RACE page it was made on, so
        // BACK from the room lands on the page the player chose CREATE GAME from.
        if let Some(stage) = self.stack.menus_mut() {
            for _ in 0..4 {
                if stage.menu.page().id == "online" {
                    break;
                }
                stage.menu.back();
            }
            let _ = stage.menu.take_nav();
        }
        self.show_room_screen();
    }

    /// ROOM SETTINGS: the RACE page again, showing the room's own mode, class and circuit; START
    /// sends the owner's changes as an edit.
    fn open_online_edit(&mut self) {
        let Some(room) = self
            .online
            .as_ref()
            .and_then(|online| online.lobby.as_ref())
            .and_then(|lobby| lobby.room.clone())
        else {
            return;
        };
        let track_id = self.shell.as_ref().and_then(|shell| {
            shell
                .tracks
                .iter()
                .find(|(track, _)| track.entry_name() == room.settings.track)
                .map(|(track, _)| track.id.clone())
        });
        let seeded = self.settings.race.take_room(&room.settings);
        if let Some(id) = &track_id {
            self.settings.race.track = id.clone();
        }
        self.close_lan_screen();
        if !self
            .stack
            .menus_mut()
            .is_some_and(|stage| stage.menu.push("race"))
        {
            return;
        }
        // The rows first: which of RULES, KILLS and TARGET stand follows the room's picks.
        self.resupply_eliminator_rules();
        if let Some(stage) = self.stack.menus_mut() {
            use oag_ui::menu::Value;
            for (key, value) in seeded {
                stage.menu.seed(key, &Value::Text(value));
            }
            if let Some(id) = track_id {
                stage.menu.seed("race.track", &Value::Text(id));
            }
        }
        if let Some(online) = &mut self.online {
            online.step = Step::Editing;
        }
        self.resupply_race_modes();
    }

    /// One of the owner's rows on the room screen (laps, barrel rolls, Pilot Assist, the zone
    /// target) stepped by `by`, sent as an edit like MAX PLAYERS.
    fn online_step_setting(&mut self, setting: oag_ui_screens::join::Setting, by: i32) {
        let Some(lobby) = self
            .online
            .as_mut()
            .and_then(|online| online.lobby.as_mut())
        else {
            return;
        };
        let Some(room) = lobby.room.as_ref() else {
            return;
        };
        let mut settings = room.settings.clone();
        crate::online_screen::step_setting(&mut settings, setting, by);
        lobby.edit(settings);
    }

    /// MAX PLAYERS on the room screen: one more or fewer seat (`by`), never fewer than the people
    /// already seated, wrapping round at the ends. The server holds the number and tells everyone.
    fn online_step_max_players(&mut self, by: i32) {
        let Some(lobby) = self
            .online
            .as_mut()
            .and_then(|online| online.lobby.as_mut())
        else {
            return;
        };
        let Some(room) = lobby.room.as_ref() else {
            return;
        };
        let fewest = i32::try_from(room.members.len())
            .unwrap_or(0)
            .max(i32::from(oag_net::wire::online::MIN_PLAYERS));
        let most = i32::from(oag_net::wire::online::MAX_PLAYERS);
        let next = crate::online_screen::step_max_players(
            i32::from(room.settings.max_players),
            by,
            fewest,
            most,
        );
        let mut settings = room.settings.clone();
        settings.max_players = u8::try_from(next).unwrap_or(settings.max_players);
        lobby.edit(settings);
    }

    /// The pick is made on JOIN GAME: the list is next.
    pub(crate) fn open_online_list(&mut self) {
        let team = self
            .race_options
            .as_ref()
            .map(|options| self.online_team(options))
            .unwrap_or_default();
        let Some(online) = &mut self.online else {
            return;
        };
        online.team = team;
        online.step = Step::List;
        online.asked_list = None;
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let screen = Join::new(Labels::read_online_list(&shell.strings), 16).as_list();
        self.show_online_screen(screen);
    }

    fn show_room_screen(&mut self) {
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let screen = Join::new(
            Labels::read_online_room(&shell.strings),
            usize::from(oag_net::wire::online::MAX_PLAYERS),
        );
        self.show_online_screen(screen);
    }

    /// One tick of the open online screen: the pad and keys move and confirm, the pointer
    /// answers the same.
    pub(crate) fn tick_online(&mut self, pointer: &oag_ui::pointer::Pointer) {
        let presses: u32 = self
            .controls
            .device_presses()
            .iter()
            .fold(0, |all, press| all | press.buttons);
        let back = self.roles().back;
        let Some((StackScreen::Lan(screen), stage)) = self.stack.screen_and_menus_mut() else {
            return;
        };
        let skin = &stage.skin;
        let mut events: Vec<Event> = Vec::new();
        if presses & Button::Down.bit() != 0 {
            screen.step(1);
        }
        if presses & Button::Up.bit() != 0 {
            screen.step(-1);
        }
        if presses & Button::Cross.bit() != 0 {
            events.extend(screen.confirm());
        }
        if presses & Button::Left.bit() != 0 {
            events.extend(screen.adjust(-1));
        }
        if presses & Button::Right.bit() != 0 {
            events.extend(screen.adjust(1));
        }
        if presses & Button::Start.bit() != 0 {
            if screen.is_list() {
                events.extend(screen.confirm());
            } else if screen.can_start() {
                events.push(Event::Start);
            }
        }
        if presses & back.bit() != 0 {
            events.push(Event::Back);
        }
        events.extend(screen.pointer(pointer, skin));
        for event in events {
            if !self.stack.lan_screen().is_some() {
                break;
            }
            self.handle_online(event);
        }
    }

    /// Escape on the open online screen is BACK.
    pub(crate) fn escape_online(&mut self) {
        self.handle_online(Event::Back);
    }

    fn handle_online(&mut self, event: Event) {
        match event {
            Event::Moved => {}
            Event::Back => self.online_back(),
            Event::Start => {
                if let Some(online) = &mut self.online
                    && matches!(online.step, Step::Room)
                    && let Some(lobby) = &mut online.lobby
                {
                    lobby.start();
                    self.play_navs(Some(Nav::Accept));
                }
            }
            Event::Settings => {
                if matches!(
                    &self.online,
                    Some(Online {
                        step: Step::Room,
                        ..
                    })
                ) {
                    self.open_online_edit();
                    self.play_navs(Some(Nav::Accept));
                }
            }
            Event::Setting(setting, by) => {
                if matches!(
                    &self.online,
                    Some(Online {
                        step: Step::Room,
                        ..
                    })
                ) {
                    self.online_step_setting(setting, by);
                    self.play_navs(Some(Nav::Accept));
                }
            }
            Event::MaxPlayers(by) => {
                if matches!(
                    &self.online,
                    Some(Online {
                        step: Step::Room,
                        ..
                    })
                ) {
                    self.online_step_max_players(by);
                    self.play_navs(Some(Nav::Accept));
                }
            }
            // The empty row of the list makes a room of one's own.
            Event::Join => {
                if matches!(
                    &self.online,
                    Some(Online {
                        step: Step::List,
                        ..
                    })
                ) {
                    self.online_list_to_create();
                }
            }
            Event::Leave(chosen) => {
                if matches!(
                    &self.online,
                    Some(Online {
                        step: Step::List,
                        ..
                    })
                ) {
                    self.online_join_room(chosen);
                } else if matches!(
                    &self.online,
                    Some(Online {
                        step: Step::Room,
                        ..
                    })
                ) {
                    self.online_kick(chosen);
                }
            }
        }
    }

    /// RACE AGAIN on an online race's end screen: asks the room for another race with the same
    /// settings (see `oag_net::wire::online::Message::Rematch`). The room is where the menus come
    /// back to either way; this is what tells it this person wants another.
    pub(crate) fn online_rematch(&mut self) {
        if let Some(lobby) = self
            .online
            .as_mut()
            .and_then(|online| online.lobby.as_mut())
        {
            lobby.rematch();
        }
    }

    /// The owner's confirm or click on another person's seat removes them from the room. The
    /// server checks the owner again; a seat that is not another person's does nothing.
    fn online_kick(&mut self, seat: usize) {
        let Some(online) = &mut self.online else {
            return;
        };
        let Some(lobby) = &mut online.lobby else {
            return;
        };
        let Some(room) = &lobby.room else {
            return;
        };
        let owner = room.members.first().map(|m| &m.name) == lobby.name.as_ref();
        let target = room.members.get(seat).map(|m| m.name.clone());
        if owner
            && room.phase == oag_net::wire::online::Phase::Open
            && seat > 0
            && let Some(name) = target
        {
            lobby.kick(&name);
            self.play_navs(Some(Nav::Accept));
        }
    }

    fn online_back(&mut self) {
        let Some(online) = &mut self.online else {
            return;
        };
        match online.step {
            Step::Room => {
                if let Some(lobby) = &mut online.lobby {
                    lobby.leave();
                }
                // The hosting port closes with the room.
                online.hosting = None;
                online.step = Step::Hub;
                self.close_lan_screen();
            }
            Step::List => {
                online.step = Step::Hub;
                self.close_lan_screen();
            }
            Step::Notice => {
                if online
                    .lobby
                    .as_mut()
                    .is_some_and(|lobby| lobby.poll().is_ok())
                {
                    online.step = Step::Hub;
                    self.close_lan_screen();
                } else {
                    self.end_online();
                }
            }
            Step::Probing(_)
            | Step::Connecting(_)
            | Step::Hello
            | Step::Dialing(..)
            | Step::Waiting(_) => {
                self.end_online();
            }
            _ => {}
        }
        self.play_navs(Some(Nav::Decline));
    }

    fn online_list_to_create(&mut self) {
        self.close_lan_screen();
        self.open_online_create();
    }

    fn online_join_room(&mut self, chosen: usize) {
        let Some(online) = &mut self.online else {
            return;
        };
        let Some(lobby) = &mut online.lobby else {
            return;
        };
        let Some(room) = lobby.rooms.get(chosen) else {
            return;
        };
        if !room.joinable {
            self.play_navs(Some(Nav::Decline));
            return;
        }
        let id = room.id;
        lobby.join(id);
        online.pick_sent = false;
        online.step = Step::Room;
        self.show_room_screen();
        self.play_navs(Some(Nav::Accept));
    }

    /// Every tick, in every stage: reads the lobby, advances the connection and hand-off, and
    /// refreshes the screen.
    pub(crate) fn poll_online(&mut self) {
        let Some(mut online) = self.online.take() else {
            return;
        };
        let mut lost = None;
        let mut refused = None;
        if let Some(lobby) = &mut online.lobby {
            if let Err(why) = lobby.poll() {
                lost = Some(format!(
                    "{}: {why}",
                    self.online_say("OAG_ONLINE_LOST", "THE LOBBY CLOSED")
                ));
            }
            if let Some(hosting) = &mut online.hosting {
                let _ = hosting.pump(lobby);
            }
            // The room closed under a race that is being flown (its host left, or was banned):
            // the race ends with the lobby's reason, and the menus show it when they reopen.
            // A case against the race's host goes to the lobby, which judges it.
            if let (Some(net), Some(room)) = (&self.net, lobby.room.as_ref().map(|room| room.id))
                && let Some(proof) = net.take_report()
            {
                lobby.queue_report(room, &proof.encode());
            }
            if let (Some(net), Some(reason)) = (&self.net, &lobby.left)
                && matches!(online.step, Step::Waiting(_) | Step::Dialing(..))
            {
                net.lobby_closed(reason);
            }
            if let Some((code, text)) = lobby.refused.take() {
                warn!("online: the lobby refused: {text}");
                let text = if code == Refusal::NotOffered {
                    self.shell
                        .as_ref()
                        .and_then(|shell| shell.strings.get("OAG_ONLINE_NOT_OFFERED"))
                        .map_or(text, str::to_string)
                } else {
                    text
                };
                if matches!(online.step, Step::Hello) {
                    refused = Some(text);
                } else {
                    online.notice = Some((text.to_uppercase(), Instant::now()));
                    // A refused join leaves the room list where it was; a refused offer to host
                    // closes the hosting port and goes back to the ONLINE page.
                    if matches!(online.step, Step::Room) && lobby.room.is_none() {
                        online.step = if online.hosting.take().is_some() {
                            Step::Hub
                        } else {
                            Step::List
                        };
                    }
                }
            }
        }
        if let Some(why) = refused.or(lost) {
            let before_welcome = matches!(
                online.step,
                Step::Typing | Step::Connecting(_) | Step::Hello
            );
            self.online = Some(online);
            if before_welcome {
                self.online_fail(&why);
            } else {
                self.online_notice(why);
            }
            return;
        }
        let step = std::mem::replace(&mut online.step, Step::Hub);
        let mut probed = None;
        let mut gone = false;
        online.step = match step {
            Step::Probing(mut task) if task.is_finished() => {
                probed = Some(matches!(task.join(), Some(Ok(Ok(_)))));
                Step::Offered
            }
            Step::Connecting(mut task) if task.is_finished() => match task.join() {
                Some(Ok((Ok(link), edition))) => {
                    online.editions = vec![edition];
                    online.lobby_peer = Some(link.peer().ip());
                    online.key = match crate::identity::load_or_create() {
                        Ok(key) => Some(std::sync::Arc::new(key)),
                        Err(e) => {
                            warn!(
                                "online: no player key, a player-hosted race will refuse this seat's inputs: {e:#}"
                            );
                            None
                        }
                    };
                    online.lobby = Some(LobbyClient::connect_keyed(
                        Box::new(link),
                        &online.name,
                        &online.editions,
                        "",
                        online.key.as_ref().map_or([0; 32], |key| key.public()),
                    ));
                    Step::Hello
                }
                other => {
                    let why = match other {
                        Some(Ok((Err(e), _))) => format!("{e:#}"),
                        _ => "the connection thread stopped".to_string(),
                    };
                    self.online = Some(online);
                    self.online_fail(&why);
                    return;
                }
            },
            Step::Dialing(mut task, handoff) if task.is_finished() => match task.join() {
                Some(Ok(Ok(link))) => {
                    let rejoin = crate::net_play::rejoin::Rejoin {
                        addr: crate::online::race_addr(
                            &with_port(&online.address),
                            &handoff,
                            online.hosting.as_ref(),
                        ),
                        cert_hash: handoff.cert_hash,
                        room: online
                            .lobby
                            .as_ref()
                            .and_then(|lobby| lobby.room.as_ref())
                            .map_or(0, |room| room.id),
                        team: online.team.clone(),
                        name: handoff.name.clone(),
                        token: handoff.token.clone(),
                    };
                    let mut pending = Pending::new(
                        Box::new(link),
                        &handoff.name,
                        &online.team,
                        &handoff.token,
                        self.net_bot,
                        "the online race",
                        Some((rejoin, None)),
                    );
                    pending.guard(handoff.params, handoff.host_key, online.key.clone());
                    Step::Waiting(Box::new(pending))
                }
                other => {
                    let why = match other {
                        Some(Ok(Err(e))) => format!("{e:#}"),
                        _ => "the connection thread stopped".to_string(),
                    };
                    if online.rejoining() {
                        warn!("online: the race to rejoin did not answer: {why}");
                        gone = true;
                        Step::Typing
                    } else {
                        online.notice = Some((why.to_uppercase(), Instant::now()));
                        Step::Hub
                    }
                }
            },
            other => other,
        };
        self.online = Some(online);
        if let Some(answered) = probed {
            self.rejoin_probed(answered);
        }
        if gone {
            self.rejoin_gone();
        }
        self.advance_online();
    }

    /// A message on a screen of its own with only BACK; the connection is dropped when it is
    /// the lobby that is gone (BACK then ends online play).
    fn online_notice(&mut self, text: String) {
        warn!("online: {text}");
        let Some(online) = &mut self.online else {
            return;
        };
        online.step = Step::Notice;
        if self.stack.menus().is_some() {
            let screen = self.online_waiting_screen(text.to_uppercase());
            self.show_online_screen(screen);
        }
    }

    /// Moves the steps that wait on something on, and refreshes what the screen says.
    fn advance_online(&mut self) {
        let Some(mut online) = self.online.take() else {
            return;
        };
        let mut hub = false;
        let mut launch = None;
        // The welcome opens the ONLINE page.
        if matches!(online.step, Step::Hello)
            && let Some(lobby) = &online.lobby
            && lobby.welcomed()
        {
            info!(
                "online: welcomed as {:?}, the server races {:?}",
                lobby.name, lobby.served
            );
            hub = true;
        }
        // The hand-off dials the race.
        let mut dial = None;
        if let Some(lobby) = &mut online.lobby
            && lobby.has_handoff()
            && matches!(online.step, Step::Room)
            && let Some(handoff) = lobby.take_handoff()
        {
            dial = Some(handoff);
        }
        if let Some(handoff) = dial {
            online.seat_names = online
                .lobby
                .as_ref()
                .and_then(|lobby| lobby.room.as_ref())
                .map(|room| room.members.iter().map(|m| m.name.clone()).collect())
                .unwrap_or_default();
            let addr = crate::online::race_addr(
                &with_port(&online.address),
                &handoff,
                online.hosting.as_ref(),
            );
            let hash = handoff.cert_hash;
            info!("online: the race is on {addr}");
            online.step = Step::Dialing(
                Task::spawn("online-race-connect", move || {
                    oag_net::wt::connect(&addr, hash)
                }),
                handoff,
            );
        }
        if let Step::Waiting(pending) = &mut online.step {
            match pending.poll() {
                Ok(Some(net)) => {
                    net.set_names(online.seat_names.clone());
                    let mine = self.shell.as_ref().map_or("", |shell| shell.title.name);
                    match oag_net::race::check_title(net.params(), mine) {
                        Ok(()) => launch = Some(net),
                        Err(e) => {
                            online.notice = Some((format!("{e:#}").to_uppercase(), Instant::now()));
                            online.step = Step::Hub;
                        }
                    }
                }
                Ok(None) => {}
                Err(e) if online.rejoining() => {
                    warn!("online: the seat could not be taken back: {e:#}");
                    self.online = Some(online);
                    self.rejoin_gone();
                    return;
                }
                Err(e) => {
                    online.notice = Some((format!("{e:#}").to_uppercase(), Instant::now()));
                    online.step = Step::Hub;
                }
            }
        }
        // The pick is the ready, once in the room; an edit clears it and it goes again. It
        // carries the Pilot Assist level this person flies with if the room allows it.
        let assist = self.settings.controls.pilot_assist;
        if matches!(online.step, Step::Room)
            && let Some(lobby) = &mut online.lobby
        {
            let me = lobby.name.clone();
            let mine_ready = lobby
                .room
                .as_ref()
                .and_then(|room| room.members.iter().find(|m| Some(&m.name) == me.as_ref()))
                .map(|m| m.ready);
            // A pick is only taken while the room is open: one sent into a room whose race is
            // still running is refused, and would never be sent again.
            let open = lobby
                .room
                .as_ref()
                .is_some_and(|room| room.phase == oag_net::wire::online::Phase::Open);
            if !open {
                online.pick_sent = false;
            }
            if open && mine_ready == Some(false) && !online.team.is_empty() && !online.pick_sent {
                lobby.ready(&online.team, true, assist);
                online.pick_sent = true;
            }
            if mine_ready == Some(true) {
                online.pick_sent = false;
            }
        }
        // The list is asked for again now and then.
        if matches!(online.step, Step::List)
            && let Some(lobby) = &mut online.lobby
            && online.asked_list.is_none_or(|at| at.elapsed() > REFRESH)
        {
            lobby.list();
            online.asked_list = Some(Instant::now());
        }
        // The lobby sent this person out of the room.
        if matches!(online.step, Step::Room)
            && let Some(lobby) = &mut online.lobby
            && lobby.room.is_none()
            && let Some(reason) = lobby.left.take()
        {
            online.notice = Some((reason.to_uppercase(), Instant::now()));
            online.step = Step::Hub;
        }
        // What the screen shows.
        if online
            .notice
            .as_ref()
            .is_some_and(|(_, at)| at.elapsed() > NOTICE_FOR)
        {
            online.notice = None;
        }
        let mut notice = online.notice.as_ref().map(|(text, _)| text.clone());
        // An offer to host waits on the lobby's check of this machine's port.
        if notice.is_none()
            && matches!(online.step, Step::Room)
            && online.hosting.is_some()
            && online
                .lobby
                .as_ref()
                .is_some_and(|lobby| lobby.room.is_none())
        {
            notice = Some(self.online_say(
                "OAG_ONLINE_HOST_CHECKING",
                "CHECKING THAT THE LOBBY CAN REACH THIS MACHINE...",
            ));
        }
        let hub_notice = matches!(online.step, Step::Hub)
            .then(|| online.notice.take().map(|(text, _)| text))
            .flatten();
        let screen_rows = match (&online.step, &online.lobby) {
            (Step::List, Some(lobby)) => Some(Rows::Rooms(lobby.rooms.clone())),
            (Step::Room, Some(lobby)) => lobby.room.as_ref().map(|room| {
                let owner = room.members.first().is_some_and(|m| m.owner)
                    && room.members.first().map(|m| &m.name) == lobby.name.as_ref();
                Rows::Room(Box::new(room.clone()), owner)
            }),
            _ => None,
        };
        let to_hub = matches!(online.step, Step::Hub) && online.lobby.is_some();
        self.online = Some(online);
        if hub {
            self.online_enter_hub();
        } else if let Some(text) = hub_notice {
            self.online_notice(text);
        } else if to_hub {
            self.online_leave_screens_for_hub();
        }
        if let Some(net) = launch {
            self.net = Some(Box::new(net));
            self.close_lan_screen();
            if let Err(e) = self.launch_race() {
                error!("cannot start the online race: {e:#}");
                self.online_back_to_room();
            }
            return;
        }
        let track_labels: Vec<(String, String)> =
            self.shell.as_ref().map_or_else(Vec::new, |shell| {
                shell
                    .tracks
                    .iter()
                    .map(|(track, name)| (track.entry_name().to_string(), name.clone()))
                    .collect()
            });
        // The game list titles a circuit by the title's alias table where it has a row
        // (`crate::boot::tiers2048::alias_title`); the room form keeps the picker's names.
        let list_labels: Vec<(String, String)> =
            self.shell.as_ref().map_or_else(Vec::new, |shell| {
                let aliases = shell
                    .title
                    .front_end
                    .map_or(&[][..], |front_end| front_end.card_track_aliases);
                shell
                    .tracks
                    .iter()
                    .map(|(track, name)| {
                        let title =
                            crate::boot::tiers2048::alias_title(aliases, &track.id, &shell.strings);
                        (
                            track.entry_name().to_string(),
                            title.unwrap_or_else(|| name.clone()),
                        )
                    })
                    .collect()
            });
        let (Some(shell), Some(StackScreen::Lan(screen))) =
            (self.shell.as_ref(), self.stack.screen_mut())
        else {
            return;
        };
        // A refused join leaves the room form on screen over the list: the form follows the step.
        let wrong_form = match &screen_rows {
            Some(Rows::Rooms(_)) => !screen.is_list(),
            Some(Rows::Room(..)) => screen.is_list(),
            None => false,
        };
        if wrong_form {
            *screen = match &screen_rows {
                Some(Rows::Rooms(_)) => {
                    Join::new(Labels::read_online_list(&shell.strings), 16).as_list()
                }
                _ => Join::new(
                    Labels::read_online_room(&shell.strings),
                    usize::from(oag_net::wire::online::MAX_PLAYERS),
                ),
            };
        }
        {
            match screen_rows {
                Some(Rows::Rooms(rooms)) => {
                    crate::online_screen::fill_list(screen, &rooms, &shell.strings, &|entry| {
                        list_labels
                            .iter()
                            .find(|(known, _)| known == entry)
                            .map(|(_, name)| name.clone())
                    });
                    if let Some(notice) = notice {
                        screen.set_hint(notice);
                    }
                }
                Some(Rows::Room(room, owner)) => {
                    crate::online_screen::fill_room(
                        screen,
                        &room,
                        owner,
                        &shell.strings,
                        &|entry| {
                            track_labels
                                .iter()
                                .find(|(known, _)| known == entry)
                                .map(|(_, name)| name.clone())
                        },
                    );
                    if let Some(notice) = notice {
                        screen.set_hint(notice);
                    }
                }
                None => {
                    if let Some(notice) = notice {
                        screen.set_hint(notice);
                    }
                }
            }
        }
    }

    /// The welcome has come: remember the answers and open the ONLINE page.
    fn online_enter_hub(&mut self) {
        let Some(online) = &mut self.online else {
            return;
        };
        online.step = Step::Hub;
        self.settings.online = crate::settings::Online {
            address: online.address.clone(),
            hash: online.hash.clone(),
            name: online.name.clone(),
            host_port: self.settings.online.host_port,
        };
        if let Err(e) = self.save_settings() {
            warn!("online: cannot remember the lobby: {e:#}");
        }
        self.close_lan_screen();
        if let Some(stage) = self.stack.menus_mut() {
            stage.menu.push("online");
        }
    }

    /// Out of a room or list back to the ONLINE page, with the notice on its subtitle line.
    fn online_leave_screens_for_hub(&mut self) {
        self.close_lan_screen();
    }

    /// Called as the menus reopen: a race that ended (or was left) lands back in the room.
    pub(crate) fn online_menus_opened(&mut self) {
        let Some(online) = &mut self.online else {
            return;
        };
        if !matches!(
            online.step,
            Step::Waiting(_) | Step::Dialing(..) | Step::Room
        ) {
            return;
        }
        if online.rejoining() {
            // Nothing to be back in: the lobby was never dialled.
            self.end_online();
            return;
        }
        // A host back in the menus has left the race it hosts, if it is still running.
        if let Some(hosting) = &online.hosting {
            hosting.end_race();
        }
        online.step = Step::Room;
        online.pick_sent = false;
        if let Some(stage) = self.stack.menus_mut() {
            stage.menu.push("multiplayer");
            stage.menu.push("online");
        }
        self.show_room_screen();
    }

    fn online_back_to_room(&mut self) {
        if let Some(online) = &mut self.online {
            online.step = Step::Room;
        }
        self.show_room_screen();
    }
}

enum Rows {
    Rooms(Vec<oag_net::wire::online::RoomInfo>),
    Room(Box<oag_net::wire::online::Snapshot>, bool),
}

#[cfg(test)]
mod tests;
