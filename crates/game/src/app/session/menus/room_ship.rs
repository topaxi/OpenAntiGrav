//! The ship a network room opens Ship Select on and races
//! (`docs/networking/online-lobby.md` part 17).

use super::{Session, variant};

impl Session {
    /// Whether Ship Select and the launch are for a network room, hosted or joined.
    pub(crate) fn picks_for_a_room(&self) -> bool {
        self.lan_hosting_settings()
            || self.lan_picking_ship()
            || self.online_creating()
            || self.online_picking_ship()
    }

    /// [`settings::Race::in_a_room`] for the stored settings and what this install ships.
    pub(crate) fn room_race(&self) -> crate::settings::Race {
        let race = &self.settings.race;
        let Some(shell) = self.shell.as_ref() else {
            return race.clone();
        };
        let held = shell.held();
        race.in_a_room(shell.title, |variant| {
            let (team, ..) = variant::combine_variant(shell.title, &race.team, variant);
            held.lacks_ship(&team)
        })
    }

    /// The craft the room open behind Ship Select lets this person choose, empty for any.
    pub(crate) fn room_ship_list(&self) -> Vec<String> {
        if self.lan_picking_ship() {
            return self
                .lan_room()
                .map_or_else(Vec::new, |room| room.flies.clone());
        }
        if self.online_picking_ship() {
            return self.online_room_flies();
        }
        Vec::new()
    }

    /// The team `by` steps on from the one `current` belongs to, and the craft it names, among
    /// those the room's people can all fly (`flies`, empty for any).
    pub(crate) fn next_room_team(
        &self,
        flies: &[String],
        current: &str,
        by: i32,
    ) -> Option<(String, String)> {
        let shell = self.shell.as_ref()?;
        let title = shell.title;
        let stored = &self.settings.race.variant;
        let teams: Vec<(String, String)> = self
            .native_teams()
            .iter()
            .filter_map(|choice| {
                let craft = variant::combine_variant(title, &choice.value, stored).0;
                oag_net::wire::can_fly(flies, &craft).then(|| (choice.value.clone(), craft))
            })
            .collect();
        let count = i32::try_from(teams.len()).ok().filter(|n| *n > 0)?;
        let at = teams
            .iter()
            .position(|(_, craft)| craft.eq_ignore_ascii_case(current))
            .and_then(|at| i32::try_from(at).ok())
            .unwrap_or(0);
        let next = usize::try_from((at + by).rem_euclid(count)).unwrap_or(0);
        Some(teams[next].clone())
    }

    /// Whether the booted title opens an unpicked profile on a model of its own.
    pub(crate) fn has_fresh_variant(&self) -> bool {
        self.shell
            .as_ref()
            .is_some_and(|shell| shell.title.race.fresh_variant.is_some())
    }
}
