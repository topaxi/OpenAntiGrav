//! The viewer's incoming-weapon warnings: which opponent fire raises one.
//!
//! The law is `Weapon_AnnounceIncoming` (`0x08871ddc`) and the HUD half is
//! `oag_hud::incoming`; `docs/ghidra/functions/psp-pulse-usa/hud-incoming-warnings.md`.
//! A fire is judged once, at the moment it happens, from the two craft's along-track
//! progress, and the icon it earns waits in `SimRace::incoming` until the tick ends. The
//! HUD's advance takes it under `view`; a port takes it with [`Race::take_incoming_raises`].
//! Nothing here touches `World`, so no hash moves.

use super::*;

impl Race {
    /// The warnings this tick's fire raised for the viewer, for a caller that keeps its own
    /// `oag_hud::incoming::Warnings`. It also owns the two gates that are the picture's: the
    /// title's [`oag_title::HudArt::incoming_warnings`] and one view. Empty under `view`,
    /// whose HUD has taken them by the time the tick returns.
    pub fn take_incoming_raises(&mut self) -> Vec<oag_hud::incoming::Look> {
        std::mem::take(&mut self.core.incoming)
    }
}

impl SimRace {
    /// A simulation mod's `raise-warning`: lights `look`'s group on the viewer's HUD for
    /// `slot`, as a weapon fired at the viewer would. Dropped for a slot that is not the
    /// viewer and in a race where the warnings are not raised.
    #[cfg(feature = "extensions")]
    pub(super) fn raise_mod_warning(&mut self, slot: usize, look: oag_hud::incoming::Look) {
        if slot == self.player_slot() && self.raises_warnings() {
            self.incoming.push(look);
        }
    }

    /// Records that `slot` fired `weapon` this tick: raises the viewer's warning when the
    /// along-track gap `progress(viewer) - progress(slot)` is inside the weapon's window.
    ///
    /// One call per fire request (**chosen, not measured**: the original announces on every
    /// `Weapon_RequestFire` press, including a re-press mid-cluster, while this engine's driver
    /// re-rolls its mine drop every tick, so a drop is announced when it starts; the Cannon has no
    /// press edge here, so the first round of a burst stands in for one). Skipped when the firer
    /// is the viewer, outside the modes that raise them (Arcade, Tournament, Eliminator,
    /// Head2Head), and in any race with more than one person (the original's multiplayer modes
    /// never raise; a split-screen or network seat's own warnings are not wired). Every racing
    /// craft is a valid pair: the original's own refusal of a pair (its flag byte) is unread.
    pub(super) fn note_incoming_fire(&mut self, slot: usize, weapon: oag_tables::weapons::Weapon) {
        if slot == self.player_slot() || !self.raises_warnings() {
            return;
        }
        let viewer = self.player_slot();
        let ships = &self.sim.world.ships;
        let (Some(here), Some(there)) = (
            ships[viewer].standing.progress,
            ships[slot].standing.progress,
        ) else {
            return;
        };
        let length = self.sim.course.as_deref().map(oag_race::Course::length);
        let gap =
            oag_weapons::projectile::missile::wrapped_gap(here - there, length.unwrap_or(0.0));
        if let Some(icon) = oag_hud::incoming::classify(weapon, gap) {
            self.incoming.push(icon.into());
        }
    }

    /// Whether this race raises the viewer's warnings: one person, and the mode is one of
    /// those that raise them. Every raise, the original's and a mod's, goes through it.
    fn raises_warnings(&self) -> bool {
        self.sim.people <= 1
            && self.outcome.seat.is_none()
            && matches!(
                self.sim.world.mode(),
                oag_race::Mode::SingleRace
                    | oag_race::Mode::Tournament
                    | oag_race::Mode::Eliminator
                    | oag_race::Mode::Head2Head
            )
    }
}
