//! Writes the Detonator cannon gauge into the player's hull's glow table. The law is
//! [`crate::ammo_gauge`]'s.

use super::*;
use oag_mesh_render::mesh_render::encode::Program;

impl super::Scene {
    /// Gives the player's hull this frame's `StandardColour` and `StandardBullets`.
    pub(super) fn write_ammo_gauge(&self, race: &Race, queue: &Uploads<'_>) {
        let Some(shown) = race.ammo_gauge() else {
            return;
        };
        if let Some(hull) = self.ships.get(race.core.player_slot()) {
            hull.write_program_glow(queue, Program::BulletGauge, shown.colour, shown.fill);
        }
    }

    /// Gives the player's hull this frame's `Charge1` and `Charge2`
    /// ([`crate::hull_charge`]).
    pub(super) fn write_hull_charge(&self, race: &Race, queue: &Uploads<'_>, seconds: f32) {
        let Some(shown) = race.hull_charge(seconds) else {
            return;
        };
        if let Some(hull) = self.ships.get(race.core.player_slot()) {
            for (program, charge) in [Program::HullCharge1, Program::HullCharge2]
                .into_iter()
                .zip(shown.charge)
            {
                hull.write_program_glow(queue, program, [0.0; 3], charge);
            }
        }
    }
}
