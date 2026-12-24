//! Online play from the menus: the ONLINE row of the MULTIPLAYER page, the ONLINE page's
//! CREATE GAME and JOIN GAME, the room list and the room (**ours, chosen, not measured**; the
//! order is Omega's, `docs/networking/online-lobby.md` parts 1 and 2, the protocol is
//! `oag-net`'s, part 5).
//!
//! **Connect.** Omega's PSN login has no counterpart: ONLINE asks for a name the first time
//! only and dials the default lobby, or the one last joined by CHANGE LOBBY ([`flow`] decides,
//! `connect` shows it). The connection is made off the frame thread; the lobby's welcome opens
//! the ONLINE page.
//!
//! **Create.** CREATE GAME is the RACE page, Track Select and Ship Select, exactly as LAN's
//! HOST GAME walks them; the launch makes a room of those choices on the lobby instead of a
//! race. **Join.** JOIN GAME is the lobby's list of rooms (only those this machine can join are
//! enabled), then Ship Select for the one chosen; the pick travels as the ready. Both end in the room, on the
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
use web_time::{Duration, Instant};

use crate::app::screen_stage::Screen as StackScreen;

use super::Session;

mod connect;
pub(crate) mod flow;
mod host;
mod poll;
mod rejoin;
mod room;
mod screen;

/// The name ONLINE's question opens on while the player has none: the login name as a player
/// name.
fn suggested_name(login: &str) -> String {
    crate::settings::player::clean_name(login).to_ascii_lowercase()
}

/// How often the room list is asked for again while it is on screen. **Chosen.**
const REFRESH: Duration = Duration::from_millis(1000);

/// How long a refusal stays on the room screen. **Chosen.**
const NOTICE_FOR: Duration = Duration::from_secs(5);

/// Where online play is. Lives on the session because the lobby connection outlives the menu
/// stage: the race, and the menus after it, run while it does.
pub(crate) struct Online {
    step: Step,
    lobby: Option<LobbyClient>,
    /// Which lobby, which name and what comes next.
    flow: flow::Flow,
    /// The host and port last dialled, which a race's own address is worked out from.
    address: String,
    /// What this machine can race, said in the hello.
    editions: Vec<Edition>,
    /// The ship picked for the room, sent as the ready.
    team: String,
    /// The livery folder picked for [`Self::team`], empty for the team's default paint.
    livery: String,
    /// The settings of the room being made (CREATE), set when its launch is pressed.
    pick_sent: Option<bool>,
    /// The room's TEAM row was stepped and the lobby has not been told.
    repick: bool,
    asked_list: Option<Instant>,
    /// The room chosen on the list, joined once its ship is picked.
    joining: Option<u32>,
    /// CREATE GAME has opened its RACE page once: the mode is the player's own from then on.
    mode_opened: bool,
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
    /// A finished race's link, held until the server can have confirmed the finish, and
    /// when the menus took it (`host::Online::return_from_race`).
    parted: Option<(Box<crate::net_play::NetPlay>, Instant)>,
    /// The menus came back from the race the room is still running: the room then says the
    /// race runs, not that it starts.
    back_from_race: bool,
    /// An offer to host was backed out of while the lobby was still checking the port: the
    /// room it may yet make is left, and its refusal is not said.
    withdrawn: bool,
    /// The id of a room a `Leave` has been sent for. The lobby answers a round trip later, and
    /// until then the client still reads itself in the room: it must not leave it twice.
    leaving: Option<u32>,
    /// A hosting offer's second try, over the lobby's other address family.
    families: host::Families,
    /// How the lobby is dialled, which is also the way to a host behind a router.
    lobby_way: Option<oag_net::wt::Through>,
    /// The lobby the race in hand is dialled through, if it is.
    through: Option<oag_net::wt::Through>,
    /// The certificate the lobby showed this link: what a hosting offer is signed for.
    lobby_hash: Option<[u8; 32]>,
    /// The profile's key (`crate::identity`): named in the lobby hello, it signs this
    /// player's inputs in a player-hosted race and a hosted race's checkpoints.
    key: Option<std::sync::Arc<oag_net::online::hostkey::PlayerKey>>,
}

/// A lobby link, and the other address family the lobby's name can be reached over.
type Dialled = (oag_net::wt::WtLink, Option<oag_net::wt::OtherFamily>);

enum Step {
    /// Dialling the race a record says this person was in, to see it is still there.
    Probing(Task<Result<oag_net::wt::WtLink>>),
    /// REJOIN RACE is on screen.
    Offered,
    /// A keyboard is up.
    Typing,
    /// The lobby was not reached, or CHANGE LOBBY asks which: rows with a line over them.
    Choosing(flow::Screen),
    /// Dialling the lobby (off the frame thread).
    Connecting(Task<(Result<Dialled>, Edition)>),
    /// Said hello, waiting for the lobby's welcome (or its refusal).
    Hello,
    /// A message on screen with only BACK: the lobby closed, a race could not start. It is
    /// kept, so a race under way shows it as the menus come back.
    Notice(String),
    /// Welcomed: the ONLINE page is on screen.
    Hub,
    /// CREATE GAME's RACE page, Track Select and Ship Select.
    Settings,
    /// The room owner's ROOM SETTINGS: the same RACE page and pickers, seeded with the room's own
    /// settings, and START sends an edit instead of making a room.
    Editing,
    /// The Ship Select for the room chosen on the list.
    ShipPick,
    /// The Ship Select opened from the room's SHIP row.
    RoomShip,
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

    /// [`crate::mods::race_mods::edition_reader`] of the title open here.
    fn online_edition(&self) -> impl FnOnce() -> Edition + Send + 'static {
        let shell = self.shell.as_ref();
        let family = shell
            .and_then(|s| s.half)
            .map_or_else(String::new, |half| half.play().family.to_string());
        let read = crate::mods::race_mods::edition_reader(
            shell.map_or("", |s| s.title.name).to_string(),
            shell.map_or_else(String::new, |s| s.platform.to_string()),
            self.settings.mods.clone(),
            self.settings.mod_settings.clone(),
        );
        let flies = shell.map_or_else(Vec::new, |s| {
            s.held().craft_ids().map(str::to_string).collect()
        });
        move || Edition {
            family,
            flies,
            ..read()
        }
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
            // A room is for racing others: the page opens on Single Race, not on the race box's
            // own first mode.
            if !std::mem::replace(&mut online.mode_opened, true) {
                let mode = oag_race::Mode::SingleRace.name();
                self.settings.race.mode = mode.to_string();
                stage
                    .menu
                    .seed("race.mode", &oag_ui::menu::Value::Text(mode.to_string()));
            }
        }
        self.resupply_race_modes();
        self.resupply_teams();
        self.resupply_eliminator_rules();
    }

    /// JOIN GAME: the list of rooms, then Ship Select for the one chosen.
    pub(crate) fn open_online_join(&mut self) {
        self.open_online_list();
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

    /// Whether Ship Select is up for a room, chosen on the list or waited in.
    pub(crate) fn online_picking_ship(&self) -> bool {
        matches!(
            &self.online,
            Some(Online {
                step: Step::ShipPick | Step::RoomShip,
                ..
            })
        )
    }

    /// Ends a step whose page the menu has left by BACK, and the connection with the ONLINE
    /// page; cancels the connect step when its keyboard was.
    pub(crate) fn sync_online(&mut self) {
        if matches!(
            &self.online,
            Some(Online {
                step: Step::RoomShip,
                ..
            })
        ) {
            self.sync_online_ship_pick();
            return;
        }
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
            // Escape takes a question down unanswered.
            Step::Typing | Step::Offered => stage.prompt.is_none(),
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
        if matches!(online.step, Step::Typing) {
            self.online_cancelled();
            return;
        }
        if matches!(online.step, Step::ShipPick) && online.lobby.is_some() {
            self.open_online_list();
            return;
        }
        let back_to_hub = matches!(online.step, Step::Settings) && online.lobby.is_some();
        if back_to_hub {
            if let Some(online) = &mut self.online {
                online.step = Step::Hub;
            }
            self.resupply_race_modes();
            self.resupply_teams();
            self.resupply_eliminator_rules();
        } else {
            self.end_online();
        }
    }
}

#[cfg(test)]
mod tests;
