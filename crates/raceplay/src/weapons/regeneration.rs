//! A craft that authors `<BespokeStats><Misc regenerate_health>` regains shield while it races,
//! 2048's and Omega's Auricom prototype
//! (`docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md`, "regenerate_health").

use crate::sim::RaceSim;
use oag_race::Mode;

/// Whether the race reads `regenerate_health` at all. The executable's reader stores `0` in the
/// Zone family (`GameMode_IsZoneFamily`, `0x810018d4`: Zone, Nitro Battle, Detonator).
pub(crate) fn mode_regenerates(mode: Mode) -> bool {
    !matches!(mode, Mode::Zone | Mode::Detonator | Mode::ZoneBattle)
}

impl RaceSim {
    /// One tick of every regenerating craft: `shield += regenerate * dt`, clamped to the pool's
    /// maximum. It applies with the `Damage` option on; with it off the damage-off recovery
    /// ([`oag_physics::damage::regenerate`]) is what runs instead, and both never run together.
    pub(crate) fn tick_regeneration(&mut self) {
        if !mode_regenerates(self.world.mode()) || !self.damage_rules().damage {
            return;
        }
        let dt = self.dt;
        for slot in 0..self.world.ship_count as usize {
            let ship = &mut self.world.ships[slot];
            let rate = ship.armament.regenerate;
            if rate <= 0.0
                || !ship.in_world()
                || ship.physics.craft_state != oag_physics::CraftState::Racing
            {
                continue;
            }
            let dimensions = ship.handling.dimensions;
            oag_physics::damage::add(&mut ship.physics, &dimensions, rate * dt);
        }
    }
}
