//! The craft a LAN room of a title family is raced in (`docs/gameplay/cross-play.md`,
//! "Which craft a room offers"): 2048's own craft are no HD title's, so its pages offer the
//! family's beside them on a circuit the family shares, and a joiner of another title's room
//! never asks for a craft that room cannot have.

#[cfg(not(target_arch = "wasm32"))]
use oag_title::cross_play::Half;
#[cfg(not(target_arch = "wasm32"))]
use oag_ui::language::StringTable;
use oag_ui::menu;
#[cfg(not(target_arch = "wasm32"))]
use oag_ui_screens::join::{Join, Labels};

use super::Session;
use super::menus::combine_variant;

impl Session {
    /// The teams the RACE page offers: the title's own, without its pack guests where the page
    /// describes a network room, and the family's where that room's race (HOST GAME, online
    /// CREATE GAME) is one the family shares.
    pub(crate) fn room_teams(&self) -> Vec<menu::Choice> {
        let Some(shell) = self.shell.as_ref() else {
            return Vec::new();
        };
        let network = self.lan_hosting_settings() || self.online_creating();
        let mut teams = if network {
            self.native_teams()
        } else {
            shell.teams.clone()
        };
        if network && self.family_race() {
            teams.extend_from_slice(&shell.family_teams);
        }
        teams
    }

    /// [`Session::room_teams`] without the pack guests: what network rooms, the attract demo and
    /// the campaigns offer.
    pub(crate) fn native_teams(&self) -> Vec<menu::Choice> {
        let Some(shell) = self.shell.as_ref() else {
            return Vec::new();
        };
        let mut teams = shell.teams.clone();
        teams.retain(|team| !shell.title.race.is_pack_guest(&team.value));
        teams
    }

    /// The ids the grid of a race draws opponents from, the pack guests among them only where
    /// `guests` (the player picked one).
    pub(crate) fn opponent_ids(&self, guests: bool) -> Vec<String> {
        let Some(shell) = self.shell.as_ref() else {
            return Vec::new();
        };
        shell
            .teams
            .iter()
            .filter(|team| !shell.title.race.names_no_craft(&team.value))
            .filter(|team| guests || !shell.title.race.is_pack_guest(&team.value))
            .map(|team| team.value.clone())
            .collect()
    }

    /// The title whose Eliminator and Zone Battle the RACE page describes: the family's where
    /// the page is a network room this player's craft opens to it, else the title's own.
    pub(crate) fn room_rules_title(&self) -> Option<&'static oag_title::Title> {
        let shell = self.shell.as_ref()?;
        let network = self.lan_hosting_settings() || self.online_creating();
        let race = &self.settings.race;
        let (team, ..) = combine_variant(shell.title, &race.team, &race.variant);
        let mixed = shell
            .half
            .filter(|half| network && half.flies(&team) && self.family_race())
            .and_then(|half| half.play().rules);
        Some(mixed.unwrap_or(shell.title))
    }

    /// The title whose Tournament a network RACE page offers: the booted title's where it runs
    /// one, else the family's where this player's craft, circuit and class open the room to it.
    pub(crate) fn tournament_title(&self) -> Option<&'static oag_title::Title> {
        let shell = self.shell.as_ref()?;
        if shell.title.network_tournament {
            return Some(shell.title);
        }
        let half = shell.half?;
        let rules = half.play().rules.filter(|rules| rules.network_tournament)?;
        let race = &self.settings.race;
        let (team, ..) = combine_variant(shell.title, &race.team, &race.variant);
        (half.flies(&team) && self.family_race_in(oag_race::Mode::SingleRace)).then_some(rules)
    }

    /// Whether the race the RACE page describes is one the title's family shares.
    fn family_race(&self) -> bool {
        self.family_race_in(self.race_mode())
    }

    /// [`Session::family_race`] in `mode`.
    fn family_race_in(&self, mode: oag_race::Mode) -> bool {
        self.shell.as_ref().is_some_and(|shell| {
            let race = &self.settings.race;
            shell.half.is_some_and(|half| {
                shell.track(mode, &race.track).is_some_and(|track| {
                    half.shares(&track.entry_name(), mode.name(), &race.class)
                        .is_some()
                })
            })
        })
    }

    /// Re-supplies the TEAM row for the race now described, on the stored team where the row
    /// has it, which is what the launch flies.
    pub(crate) fn resupply_teams(&mut self) {
        if self.shell.as_ref().is_none_or(|shell| {
            shell.family_teams.is_empty()
                && !shell
                    .teams
                    .iter()
                    .any(|team| shell.title.race.is_pack_guest(&team.value))
        }) {
            return;
        }
        let teams = self.room_teams();
        let team = self
            .shell
            .as_ref()
            .map_or("", |shell| self.settings.race.team_on(shell.title.race));
        let stored = menu::Value::Text(team.to_string());
        if let Some(stage) = self.stack.menus_mut() {
            stage.menu.supply(menu::ValueSource::Teams, &teams);
            stage.menu.seed("race.team", &stored);
        }
        self.resupply_race_variant();
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Session {
    /// The ship and livery to ask a room for: the pick, or, in a room that is `open` to the whole
    /// family and cannot have that craft, the stored family craft, or none, which is the host's
    /// to give.
    pub(super) fn lan_craft(&self, open: bool) -> (String, String) {
        let picked = (self.lan_team.clone(), self.lan_livery.clone());
        let Some(shell) = self.shell.as_ref() else {
            return picked;
        };
        let Some(half) = shell.half.filter(|_| open) else {
            return picked;
        };
        family_craft(half, picked, self.stored_craft())
    }

    /// The ship and livery the settings last stored.
    pub(super) fn stored_craft(&self) -> (String, String) {
        let Some(shell) = self.shell.as_ref() else {
            return (String::new(), String::new());
        };
        let race = &self.settings.race;
        let (stored, ..) = combine_variant(shell.title, &race.team, &race.variant);
        let livery = oag_title::race::split_livery(&race.variant).1;
        (stored, livery.unwrap_or_default().to_string())
    }

    /// The hello's pick of `team` in `livery`.
    pub(super) fn lan_pick<'a>(
        &'a self,
        team: &'a str,
        livery: &'a str,
    ) -> oag_net::wire::Pick<'a> {
        let shell = self.shell.as_ref();
        oag_net::wire::Pick {
            team,
            livery,
            title: shell.map_or("", |shell| shell.title.name),
            family: shell
                .and_then(|shell| shell.half)
                .map_or("", |half| half.play().family),
            lacks: shell.map_or(&[][..], |shell| &shell.absent_ships),
        }
    }
}

/// Whether the room `advert` describes takes in every title of its family.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn open_to_family(advert: &oag_net::discovery::Advert) -> bool {
    !advert.family.is_empty()
}

/// The host's lobby, for a race that is `open` to the whole family or is not.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn host_screen(half: Option<Half>, open: bool, strings: &StringTable) -> Join {
    let labels = Labels::read_lan_lobby(strings);
    let mut screen = Join::new(labels, oag_gameplay::MAX_PLAYERS);
    screen.set_footnote(footnote(half, open, strings));
    // No START until the host's own seat is in the lobby: there is nobody to start a race for.
    screen.hide_start(true);
    screen
}

/// A joiner's wait in such a room.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn joined_screen(half: Option<Half>, open: bool, strings: &StringTable) -> Join {
    let mut screen = Join::new(Labels::read_lan_list(strings), 0).as_list();
    screen.set_hint(
        strings
            .get_or_fallback(
                "OAG_LAN_WAIT_HINT",
                "WAITING FOR THE HOST TO START THE RACE",
            )
            .to_string(),
    );
    screen.set_footnote(footnote(half, open, strings));
    screen
}

/// The line an `open` room says to a player whose own craft and circuits it leaves out.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn footnote(half: Option<Half>, open: bool, strings: &StringTable) -> Option<String> {
    half.filter(|half| open && half.is_guest()).map(|_| {
        strings
            .get_or_fallback("OAG_LAN_HD_ONLY", "HD SHIPS AND CIRCUITS ONLY")
            .to_string()
    })
}

/// The first of `picked` and `stored` (a ship and its livery) the family flies, else none.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn family_craft(
    half: Half,
    picked: (String, String),
    stored: (String, String),
) -> (String, String) {
    [picked, stored]
        .into_iter()
        .find(|(ship, _)| half.flies(ship))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2048's own craft are in no HD title: asked for one, an HD host turns the player away.
    #[test]
    fn a_2048_player_asks_an_hd_room_for_an_hd_craft_or_for_none() {
        let half = half("wipeout-2048");
        let craft = |ship: &str| (ship.to_string(), format!("livery of {ship}"));
        let asked = |picked: &str, stored: &str| family_craft(half, craft(picked), craft(stored)).0;
        assert_eq!(asked(r"Feisar2048\3", "Assegai"), "Assegai");
        assert_eq!(asked("Triakis_c1", "Assegai"), "Triakis_c1");
        assert_eq!(asked(r"Feisar2048\3", r"Qirex2048\1"), "");
    }

    /// A 2048 player reads the line in both lobbies of a room open to HD, and in no other; an HD
    /// player never does.
    #[test]
    fn a_2048_host_and_joiner_read_that_only_hd_craft_race() {
        let strings = StringTable::from_xml("<Strings/>");
        let (vita, hd) = (half("wipeout-2048"), half("wipeout-hd"));
        let skin = oag_ui::menu::Skin::new(
            oag_hd::TITLE.front_end.unwrap().menu.unwrap(),
            oag_display::space::Space::PSP,
            22.0,
        );
        for (half, open, reads) in [
            (Some(vita), true, true),
            (Some(vita), false, false),
            (Some(hd), true, false),
            (None, true, false),
        ] {
            for screen in [host_screen, joined_screen] {
                let drawn = screen(half, open, &strings).body(&skin, &menu::Frame::default());
                let said = drawn.iter().any(|draw| {
                    matches!(draw, oag_ui::frontend::Draw::Text { text, .. }
                        if text == "HD SHIPS AND CIRCUITS ONLY")
                });
                let title = half.map(|half| half.title());
                assert_eq!(said, reads, "{title:?}, open {open}");
            }
        }
    }

    /// A LAN host's lobby opens with no START: a press before the host's own seat is in would
    /// be dropped.
    #[test]
    fn a_lan_hosts_lobby_opens_with_no_start() {
        let strings = StringTable::default();
        let mut screen = host_screen(None, false, &strings);
        screen.set_seats(vec!["ADA".into(), "BOB".into()]);
        assert!(!screen.can_start(), "hidden until the lobby is read");
        screen.hide_start(false);
        assert!(screen.can_start());
    }

    /// The line holds before an HD player is there: a second 2048 player whose picked and stored
    /// craft are 2048's own takes the host's, and HD can still join.
    #[test]
    fn a_2048_craft_never_shuts_hd_out_of_an_open_room() {
        use oag_net::lobby::{Lobby, Titles};
        let vita = half("wipeout-2048");
        let mut lobby = Lobby::new();
        lobby.take_titles(Titles {
            host: vita.title().into(),
            half: Some(vita),
        });
        let mut ends = Vec::new();
        let mut join = |title: &str, team: &str| {
            let (end, host) = oag_net::link::Loopback::pair();
            lobby.join(Box::new(host));
            let pick = oag_net::wire::Pick {
                team,
                title,
                family: vita.play().family,
                ..Default::default()
            };
            ends.push(oag_net::client::Client::connect_as(
                Box::new(end) as Box<dyn oag_net::link::Link>,
                "p",
                pick,
            ));
            lobby.poll();
            lobby.len()
        };
        let own = |ship: &str| (ship.to_string(), String::new());
        assert_eq!(join(vita.title(), "Triakis"), 1);
        assert_eq!(
            join(vita.title(), r"Feisar2048\3"),
            1,
            "a 2048 craft got in"
        );
        let (asked, _) = family_craft(vita, own(r"Feisar2048\3"), own(r"Qirex2048\1"));
        assert_eq!(join(vita.title(), &asked), 2);
        assert_eq!(
            join(half("wipeout-hd").title(), "Assegai"),
            3,
            "HD is shut out"
        );
    }

    fn half(slug: &str) -> Half {
        let title = oag_source::title::by_slug(slug).expect("known");
        Half::of(title, ["dlc1.psarc", "dlc2.psarc"]).expect("both")
    }
}
