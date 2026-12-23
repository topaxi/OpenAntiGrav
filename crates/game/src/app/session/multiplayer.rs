//! LOCAL MULTIPLAYER: the flow that replaces the per-title split-screen entries
//! (**chosen, not measured**).
//!
//! 1. The **MULTIPLAYER** main-menu row opens the page whose LOCAL MULTIPLAYER row starts the
//!    flow; LAN opens its own page (`session::lan`); ONLINE connects to a lobby and opens its own page (`session::online`).
//! 2. **Join** (`session::join`): each person takes a seat with their device; the devices
//!    seated earlier this session are seated again where they are still connected.
//! 3. **Layout** (`session::window_layout`): windows, monitors, the cut, fullscreen.
//!    Remembered on disk.
//! 4. **Seat assignment** (`session::seat_assign`): after the layout, each person moves their own
//!    marker onto the pane they want; [`Session::pane_people`] is the answer, dealt by
//!    `split_screen::deal_windows`. Remembered on disk. Skipped when the layout has one view in all.
//! 5. **Race settings**: the RACE page, remembered. The mode row marks a mode that takes fewer
//!    people than are seated ([`Session::resupply_race_modes`], `Mode::max_people`).
//! 6. **Track Select**, then **Ship Select** per seat, then the race (`session::picker`).
//!
//! **Quick paths.** A race again from the end screen keeps the seats and the windows and skips
//! 2 to 4 (the devices stay seated, and so does the assignment, `Session::seat_the_windows`). RETURN TO MENU after a
//! multiplayer race lands on step 5 with everyone still seated
//! ([`Session::reenter_multiplayer`]): change the track and race again. Leaving through BACK
//! to the MULTIPLAYER page, or any other page, ends the flow ([`Session::sync_multiplayer`]).
//! A fresh entry from the main menu pre-fills every step, so it is OK, OK, OK.

use crate::app::screen_stage::Screen;
use oag_input::lobby::{Device, Lobby};

use super::Session;

impl Session {
    /// LOCAL MULTIPLAYER fired on the MULTIPLAYER page: the first step is the join screen.
    pub(crate) fn open_multiplayer_local(&mut self) {
        self.open_join();
    }

    /// The step after join, layout and seat assignment: the RACE page, with `lobby` carried to
    /// the race. A lobby of fewer than two is not multiplayer
    /// and goes no further.
    pub(crate) fn continue_multiplayer(&mut self, lobby: Lobby) {
        if lobby.count() < 2 {
            return;
        }
        if self.stack.menus().is_none() {
            return;
        }
        // The flow's own screens are done with: the RACE page is the menus' own.
        while self.pop_screen().is_some() {}
        self.remember_devices(&lobby);
        self.split_lobby = Some(lobby);
        self.open_multiplayer_settings();
    }

    /// Keeps `lobby`'s devices for the next time the join screen opens this session. In memory
    /// only: a restart joins again.
    fn remember_devices(&mut self, lobby: &Lobby) {
        self.mp_devices = lobby.seats().to_vec();
    }

    /// The RACE page as the flow's settings step: pushed over the MULTIPLAYER page, so BACK
    /// from it lands there, with the mode row marked for the people seated.
    fn open_multiplayer_settings(&mut self) {
        let Some(stage) = self.stack.menus_mut() else {
            return;
        };
        if !stage.menu.push("race") {
            log::warn!("multiplayer: the menu has no RACE page to open");
            return;
        }
        self.multiplayer = true;
        self.resupply_race_modes();
    }

    /// The cut a layout screen that is not shown leaves (the web and the phones, which get
    /// the one surface the platform makes): the first window of the remembered layout, else
    /// the horizontal cut every split defaults to.
    pub(crate) fn remembered_cut(&self) -> oag_render::viewport::Cut {
        crate::split_screen::parse_window_seats(
            &self.settings.race.window_seats,
            oag_render::viewport::Cut::Horizontal,
        )
        .ok()
        .and_then(|layout| layout.first().map(|window| window.cut))
        .unwrap_or_default()
    }

    /// The MODE row's options with every mode that takes fewer people than are seated marked
    /// unusable ([`oag_ui::menu::cap_modes`]). Head to Head is the one today (`Mode::max_people`).
    pub(crate) fn resupply_race_modes(&mut self) {
        let people = self.split_lobby.as_ref().map_or(1, Lobby::count);
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let reason = shell
            .strings
            .get("OAG_MP_MODE_CAPPED")
            .unwrap_or("For %d people at most")
            .to_string();
        let two = shell
            .strings
            .get("OAG_ONLINE_MODE_TWO_ONLY")
            .unwrap_or("Head to Head is for two people")
            .to_string();
        let flow = if self.lan_hosting_settings() {
            ModeFlow::LanHost
        } else if self.online_creating() {
            ModeFlow::OnlineRoom
        } else {
            ModeFlow::Local(people)
        };
        // START of a hosted game's page leads on to the circuit and the ship, not to a race.
        let start = if matches!(flow, ModeFlow::OnlineRoom | ModeFlow::LanHost) {
            shell
                .strings
                .get_or_fallback("OAG_ONLINE_CONTINUE", "CONTINUE")
        } else {
            shell.strings.get_or_fallback("OAG_RACE_START", "START")
        }
        .to_string();
        let network = !matches!(flow, ModeFlow::Local(_));
        let tournament = self.tournament_title().unwrap_or(shell.title);
        let listed = crate::rules_row::offers_tournament(tournament, network);
        let picked = self.settings.race.picks_tournament();
        let races = crate::rules_row::tournament_races(tournament, network, picked);
        let mut modes = mode_choices(
            &shell.modes,
            flow,
            &shell.network_modes_withheld,
            &two,
            |most| reason.replace("%d", &most.to_string()),
        );
        if listed {
            list_tournament(&mut modes, &shell.strings);
        }
        let shown = if listed {
            oag_race::Mode::Tournament
        } else {
            oag_race::Mode::SingleRace
        };
        if let Some(stage) = self.stack.menus_mut() {
            stage
                .menu
                .relabel_action(oag_ui::menu::Action::LaunchRace, &start);
            stage
                .menu
                .supply(oag_ui::menu::ValueSource::RaceModes, &modes);
            // The list just supplied may have gained or lost the row's own pick.
            if picked {
                stage.menu.seed(
                    "race.mode",
                    &oag_ui::menu::Value::Text(shown.name().to_string()),
                );
            }
            stage
                .menu
                .supply(oag_ui::menu::ValueSource::TournamentRaces, &races);
            stage.menu.seed(
                "race.tournament_races",
                &oag_ui::menu::Value::Text(self.settings.race.tournament_races.clone()),
            );
        }
    }

    /// Ends the flow once the menu has left the RACE page: it is on some other page with none of
    /// the flow's own screens (join, layout, Track and Ship Select) open over it. The lobby the
    /// join screen made goes with it, and the MODE row is whole again.
    pub(crate) fn sync_multiplayer(&mut self) {
        if !self.multiplayer {
            return;
        }
        let Some(stage) = self.stack.menus() else {
            return;
        };
        if has_left_the_flow(
            &stage.menu.page().id,
            self.stack.pickers().is_some(),
            self.stack.screen().is_some_and(Screen::is_multiplayer_step),
        ) {
            self.multiplayer = false;
            self.pane_people.clear();
            self.controls.forget_lobby_keys();
            self.drop_split_lobby();
            self.resupply_race_modes();
        }
    }

    /// Back on the menus after a multiplayer race that was not left through the campaign: the
    /// RACE page again with the same people seated, so changing the track and racing again is
    /// one START and no join, layout or seat assignment. The devices are those the join screen
    /// last seated, if they are still there; fewer than two ends it as a plain menu.
    pub(crate) fn reenter_multiplayer(&mut self) {
        let connected = self.controls.connected_pads();
        let Some(stage) = self.stack.menus_mut() else {
            return;
        };
        let Some(lobby) = reenter(&mut stage.menu, &self.mp_devices, &connected) else {
            return;
        };
        self.split_lobby = Some(lobby);
        self.multiplayer = true;
        self.resupply_race_modes();
    }
}

/// Puts Tournament, under the disc's own name, after Single Race in the MODE row's list.
fn list_tournament(modes: &mut Vec<oag_ui::menu::Choice>, strings: &oag_ui::language::StringTable) {
    let single = oag_race::Mode::SingleRace.name();
    let at = modes
        .iter()
        .position(|choice| choice.value == single)
        .map_or(modes.len(), |at| at + 1);
    let mode = oag_race::Mode::Tournament;
    modes.insert(
        at,
        oag_ui::menu::Choice::labelled(mode.name(), oag_ui::menu::mode_label(mode, strings)),
    );
}

/// Which RACE page the MODE row is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModeFlow {
    /// A local race with this many people seated.
    Local(usize),
    /// LAN's HOST GAME.
    LanHost,
    /// Online CREATE GAME or ROOM SETTINGS.
    OnlineRoom,
}

/// The MODE row's options. A LAN host and an online room offer the same ones: a mode a network
/// race cannot run (`oag_net::race::network_mode`) stays and says why, and one of `withheld`
/// (its package not mounted) is left out, as the original's online setup leaves it. `two` is
/// Head to Head's reason there, `capped` any other mode's, given the most people it takes.
fn mode_choices(
    modes: &[oag_ui::menu::Choice],
    flow: ModeFlow,
    withheld: &[oag_race::Mode],
    two: &str,
    capped: impl Fn(usize) -> String,
) -> Vec<oag_ui::menu::Choice> {
    match flow {
        ModeFlow::Local(people) => oag_ui::menu::cap_modes(modes, people, capped),
        ModeFlow::LanHost | ModeFlow::OnlineRoom => {
            modes
                .iter()
                .filter(|choice| {
                    oag_race::Mode::from_name(&choice.value)
                        .is_none_or(|mode| !withheld.contains(&mode))
                })
                .map(|choice| match oag_race::Mode::from_name(&choice.value) {
                    Some(mode) if oag_net::race::network_mode(mode) != mode => choice
                        .clone()
                        .unusable(if mode == oag_race::Mode::Head2Head {
                            two.to_string()
                        } else {
                            capped(usize::from(mode.max_people().unwrap_or(1)))
                        }),
                    _ => choice.clone(),
                })
                .collect()
        }
    }
}

/// What RETURN TO MENU does to the menu and the people ([`Session::reenter_multiplayer`]):
/// the lobby of `devices` still `connected`, and `menu` walked to the RACE page over the
/// MULTIPLAYER page. `None`, with the menu untouched, when fewer than two are left, which ends
/// the flow as a plain menu. It writes nothing of the layout or the seat assignment
/// ([`Session::pane_people`], the window layout, the cut): those stay as the race left them
/// until [`Session::sync_multiplayer`] ends the flow, which it does not on the RACE page.
fn reenter<D: Copy + PartialEq>(
    menu: &mut oag_ui::menu::Menu,
    devices: &[Device<D>],
    connected: &[D],
) -> Option<Lobby<D>> {
    let mut lobby = Lobby::new();
    for device in devices {
        let present = match device {
            Device::Pad(id) => connected.contains(id),
            Device::Keyboard | Device::Keys(_) => true,
        };
        if present {
            lobby.join(*device);
        }
    }
    if lobby.count() < 2 {
        return None;
    }
    (menu.push("multiplayer") && menu.push("race")).then_some(lobby)
}

/// Whether the menu has left the multiplayer flow's RACE page: it is on some page but RACE, with
/// none of the flow's own screens (Track and Ship Select, the join and layout screens) open
/// over it.
fn has_left_the_flow(page: &str, picker_open: bool, setup_open: bool) -> bool {
    !picker_open && !setup_open && page != "race"
}

#[cfg(test)]
mod tests {
    use super::{ModeFlow, has_left_the_flow, mode_choices, reenter};
    use oag_input::lobby::Device;
    use oag_ui::menu::{Definition, Menu};

    /// A mode whose package is not mounted is left out of a network race's row and kept in a
    /// local one (`docs/ghidra/functions/vita-2048-eu-v104/campaign-unlocks.md`).
    #[test]
    fn a_withheld_mode_is_left_out_of_network_rows_only() {
        let all: Vec<oag_ui::menu::Choice> = oag_race::Mode::ALL
            .into_iter()
            .map(|mode| oag_ui::menu::Choice::plain(mode.name()))
            .collect();
        let withheld = [oag_race::Mode::Eliminator];
        let offers = |flow| {
            mode_choices(&all, flow, &withheld, "two", |_| String::new())
                .iter()
                .any(|choice| choice.value == oag_race::Mode::Eliminator.name())
        };
        assert!(!offers(ModeFlow::LanHost));
        assert!(!offers(ModeFlow::OnlineRoom));
        assert!(offers(ModeFlow::Local(1)));
    }

    #[test]
    fn the_flow_ends_off_the_race_page_and_not_under_its_own_screens() {
        assert!(!has_left_the_flow("race", false, false), "on the RACE page");
        assert!(
            !has_left_the_flow("multiplayer", true, false),
            "Track Select is open over it"
        );
        assert!(
            !has_left_the_flow("multiplayer", false, true),
            "the join screen is open over it"
        );
        assert!(
            has_left_the_flow("multiplayer", false, false),
            "BACK to the MULTIPLAYER page ends it"
        );
    }

    fn shipped_menu() -> Menu {
        let strings = oag_ui::language::StringTable::from_xml("<Strings/>");
        let text = include_str!("../../../../../assets/ui/menu.toml");
        Menu::new(Definition::parse_vanilla(text, &strings).expect("the shipped menu parses"))
    }

    /// RETURN TO MENU after a multiplayer race: the menu lands on the RACE page over the
    /// MULTIPLAYER page with the same people, and the flow does not end on the next tick
    /// (`Session::sync_multiplayer` would clear `pane_people` if it did). Fails if the re-entry
    /// stops at the main page, loses a person, or leaves a page the flow ends on.
    #[test]
    fn return_to_menu_lands_on_the_race_page_with_the_same_people() {
        let mut menu = shipped_menu();
        let devices = [Device::Keyboard, Device::Pad(7u32), Device::Pad(9)];
        assert!(
            has_left_the_flow(&menu.page().id, false, false),
            "the main page is not the flow: re-entry has to be what keeps it"
        );
        let lobby = reenter(&mut menu, &devices, &[7, 9]).expect("three people are still there");
        assert_eq!(lobby.seats(), devices);
        assert_eq!(menu.page().id, "race");
        assert!(
            !has_left_the_flow(&menu.page().id, false, false),
            "the flow survives the next tick"
        );
    }

    /// A pad that left while the race ran is not seated again, and below two people the menu
    /// is left on the main page, where the flow ends.
    #[test]
    fn return_to_menu_without_two_people_is_a_plain_menu() {
        let mut menu = shipped_menu();
        let root = menu.page().id.clone();
        let devices = [Device::Keyboard, Device::Pad(7u32), Device::Pad(9)];
        let two = reenter(&mut shipped_menu(), &devices, &[9]).expect("keyboard and one pad");
        assert_eq!(two.count(), 2);
        assert!(reenter(&mut menu, &devices, &[]).is_none());
        assert_eq!(menu.page().id, root, "the menu is untouched");
        assert!(has_left_the_flow(&menu.page().id, false, false));
    }

    /// A LAN host's MODE row is an online room's, mode for mode and reason for reason, and each
    /// usable mode is the one the LAN host then races; the two it cannot run become a Single Race.
    #[test]
    fn a_lan_host_offers_exactly_the_modes_an_online_room_does() {
        let all: Vec<_> = oag_race::Mode::ALL
            .iter()
            .map(|mode| oag_ui::menu::Choice::plain(mode.name()))
            .collect();
        let list = |flow| mode_choices(&all, flow, &[], "two", |most| format!("most {most}"));
        let lan = list(ModeFlow::LanHost);
        assert_eq!(lan, list(ModeFlow::OnlineRoom));
        let why: Vec<_> = lan
            .iter()
            .filter_map(|c| Some((c.value.as_str(), c.unavailable.as_deref()?)))
            .collect();
        assert_eq!(lan.len(), all.len(), "no mode is left out");
        assert_eq!(why, [("head_to_head", "two"), ("detonator", "most 1")]);
        for choice in &lan {
            let mode = oag_race::Mode::from_name(&choice.value).expect("a mode");
            let options = oag_raceplay::Options {
                mode,
                ..oag_raceplay::Options::default()
            };
            let raced = crate::app::session::lan::lan_params(
                "t",
                &options,
                oag_gameplay::ControlScheme::Veteran,
                1,
            )
            .mode;
            assert_eq!(
                raced == choice.value,
                choice.unavailable.is_none(),
                "{mode:?} races as {raced}"
            );
        }
    }
}
