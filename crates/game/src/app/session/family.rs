//! The craft a LAN room of a title family is raced in (`docs/gameplay/cross-play.md`,
//! "Which craft a room offers"): 2048's own craft are no HD title's, so its pages offer the
//! family's beside them on a circuit the family shares, and a joiner of another title's room
//! never asks for a craft that room cannot have.

use oag_ui::menu;

use super::Session;
#[cfg(not(target_arch = "wasm32"))]
use super::menus::combine_variant;

impl Session {
    /// The teams the RACE page offers: the title's own, and the family's where the race HOST
    /// GAME's page describes is one the family shares.
    pub(crate) fn room_teams(&self) -> Vec<menu::Choice> {
        let Some(shell) = self.shell.as_ref() else {
            return Vec::new();
        };
        let mut teams = shell.teams.clone();
        if self.lan_hosting_settings() && self.family_race() {
            teams.extend_from_slice(&shell.family_teams);
        }
        teams
    }

    /// Whether the race the RACE page describes is one the title's family shares.
    fn family_race(&self) -> bool {
        let mode = self.race_mode();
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
        if self
            .shell
            .as_ref()
            .is_none_or(|shell| shell.family_teams.is_empty())
        {
            return;
        }
        let teams = self.room_teams();
        let stored = menu::Value::Text(self.settings.race.team.clone());
        if let Some(stage) = self.stack.menus_mut() {
            stage.menu.supply(menu::ValueSource::Teams, &teams);
            stage.menu.seed("race.team", &stored);
        }
        self.resupply_race_variant();
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Session {
    /// The ship and livery to ask a room of the title `host` for (empty for this machine's
    /// own): the pick, or, where another title's room cannot have that craft, the stored
    /// family craft, or none, which is the host's to give.
    pub(super) fn lan_craft(&self, host: &str) -> (String, String) {
        let picked = (self.lan_team.clone(), self.lan_livery.clone());
        let Some(shell) = self.shell.as_ref() else {
            return picked;
        };
        let other = !host.is_empty() && host != shell.title.name;
        let Some(half) = shell.half.filter(|_| other) else {
            return picked;
        };
        let race = &self.settings.race;
        let (stored, ..) = combine_variant(shell.title, &race.team, &race.variant);
        let livery = oag_title::race::split_livery(&race.variant).1;
        family_craft(
            half,
            picked,
            (stored, livery.unwrap_or_default().to_string()),
        )
    }

    /// The line a room open to the whole family (`shared`) says to a player whose own craft and
    /// circuits it leaves out.
    pub(super) fn family_note(&self, shared: bool) -> Option<String> {
        let shell = self.shell.as_ref()?;
        shell.half.filter(|half| shared && half.is_guest())?;
        Some(
            shell
                .strings
                .get_or_fallback("OAG_LAN_HD_ONLY", "HD SHIPS AND CIRCUITS ONLY")
                .to_string(),
        )
    }

    /// The hello's pick of `team` in `livery`.
    pub(super) fn lan_pick<'a>(&self, team: &'a str, livery: &'a str) -> oag_net::wire::Pick<'a> {
        let shell = self.shell.as_ref();
        oag_net::wire::Pick {
            team,
            livery,
            title: shell.map_or("", |shell| shell.title.name),
            family: shell
                .and_then(|shell| shell.half)
                .map_or("", |half| half.play().family),
        }
    }
}

/// The first of `picked` and `stored` (a ship and its livery) the family flies, else none.
#[cfg(not(target_arch = "wasm32"))]
fn family_craft(
    half: oag_title::cross_play::Half,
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
        let vita = oag_source::title::by_slug("wipeout-2048").expect("known");
        let half =
            oag_title::cross_play::Half::of(vita, ["dlc1.psarc", "dlc2.psarc"]).expect("both");
        let craft = |ship: &str| (ship.to_string(), format!("livery of {ship}"));
        let asked = |picked: &str, stored: &str| family_craft(half, craft(picked), craft(stored)).0;
        assert_eq!(asked(r"Feisar2048\3", "Assegai"), "Assegai");
        assert_eq!(asked("Triakis_c1", "Assegai"), "Triakis_c1");
        assert_eq!(asked(r"Feisar2048\3", r"Qirex2048\1"), "");
    }

    /// Both lobbies ask for the line: the host's own and a joiner's wait.
    #[test]
    fn a_host_and_a_joiner_both_get_the_line() {
        assert!(include_str!("lan.rs").contains("screen.set_footnote(self.family_note(shared));"));
        assert!(include_str!("lan/share.rs").contains("let note = self.family_note(shared);"));
    }

    /// The lobby's HD-only line is for the title whose own craft and circuits stay out.
    #[test]
    fn only_2048_is_a_guest_in_a_room_of_both_titles() {
        let guest = |slug: &str| {
            let title = oag_source::title::by_slug(slug).expect("known");
            oag_title::cross_play::Half::of(title, ["dlc1.psarc", "dlc2.psarc"])
                .expect("both")
                .is_guest()
        };
        assert!(guest("wipeout-2048"));
        assert!(!guest("wipeout-hd"));
    }
}
