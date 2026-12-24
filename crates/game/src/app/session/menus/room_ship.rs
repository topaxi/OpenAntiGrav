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

    /// [`oag_raceplay::settings::Race::in_a_room`] for the stored settings and what this install ships.
    pub(crate) fn room_race(&self) -> oag_raceplay::settings::Race {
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

    /// Whether the booted title opens an unpicked profile on a model of its own.
    pub(crate) fn has_fresh_variant(&self) -> bool {
        self.shell
            .as_ref()
            .is_some_and(|shell| shell.title.race.fresh_variant.is_some())
    }
}
