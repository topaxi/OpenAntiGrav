//! An opponent flying the original's player driver while it holds an
//! Autopilot (`docs/gameplay/ai.md`, "An opponent's Autopilot, wired below
//! PHANTOM").

use super::*;

impl RaceSim {
    /// Lets an opponent on this project's driver fly the original's player
    /// driver while it holds an Autopilot ([`Self::engage_opponent_autopilot`]),
    /// where it otherwise absorbs the pickup. A race starts with the title's
    /// per-class rule (`oag_title::RaceDefaults::opponent_autopilot`: on at
    /// VENOM and FLASH, chosen); this overrides it, for the paired-fork sweep. It
    /// speeds an opponent up in every cell measured, and at PHANTOM it also
    /// hits more walls and, on HD, gets rescued more (`docs/gameplay/ai.md`,
    /// "An opponent's Autopilot, wired below PHANTOM").
    pub fn set_opponent_autopilot(&mut self, on: bool) {
        self.opponent_autopilot = on;
    }

    /// Hands opponent `slot` to the original's player driver for the
    /// authored Autopilot `time`, as `Autopilot_Fire` arms the player's.
    /// Returns whether it did: the switch is on, the table authors an
    /// Autopilot, and the slot is an opponent.
    pub fn engage_opponent_autopilot(&mut self, slot: usize) -> bool {
        // The original's own field never fires it outside an Eliminator
        // (`WeaponAi_Update`'s default arm): it keeps the absorb.
        if !self.opponent_autopilot || self.world.person_flown(slot) || self.original_ai_active() {
            return false;
        }
        let Some(time) = self
            .weapons
            .as_deref()
            .and_then(|weapons| weapons.simple(oag_tables::weapons::Weapon::Autopilot))
            .map(|simple| simple.time)
        else {
            return false;
        };
        self.world.ships[slot].autopilot_timer = time;
        true
    }

    /// Whether the original's autopilot flies opponent `slot` this tick: it
    /// holds an Autopilot under [`Self::set_opponent_autopilot`] and is not on
    /// a jump's run-up. Otherwise its stint is released.
    pub(crate) fn opponent_autopilot_flies(&mut self, slot: usize) -> bool {
        if !self.opponent_autopilot {
            return false;
        }
        let route = self.world.ships[slot].driver.branching.route;
        let line = super::routes::line_for(&self.routes, &self.racing_line, route);
        // A jump's run-up is flown by this project's driver, which takes it
        // at the plan's clearing speed: chosen, `docs/gameplay/ai.md`.
        if self.world.ships[slot].autopilot_timer <= 0.0
            || self.world.ships[slot].driver.on_run_up(line)
        {
            self.release_autopilot(slot);
            return false;
        }
        true
    }

    /// The original's autopilot for an opponent [`Self::steer_opponent`] said
    /// it flies, with its rail write; `None` when the original cannot fly it.
    pub(crate) fn opponent_autopilot_controls(
        &mut self,
        slot: usize,
    ) -> Option<(
        oag_physics::ShipControls,
        Option<oag_ai::original::RailCorrection>,
    )> {
        let controls = self.original_autopilot_controls(slot, false)?;
        Some((controls, self.autopilot_rail[slot].take()))
    }
}
