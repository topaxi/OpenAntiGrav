//! How far a craft's centre is over the ground, as 2048's gearbox reads it
//! (`docs/ghidra/functions/vita-2048-eu-v104/hover-four-point.md`, "The ground height").

use oag_core::math::Vec3;
use oag_physics::{Ray, Raycaster};

use crate::sim::RaceSim;

/// The ray's length, and the height a miss reads.
pub const GROUND_REACH: f32 = 10.0;

impl RaceSim {
    /// The distance from `slot`'s centre straight down to the track, [`GROUND_REACH`] where
    /// there is none inside it.
    #[must_use]
    pub fn ground_height(&self, slot: usize) -> f32 {
        let Some(ship) = self.world.ships.get(slot) else {
            return GROUND_REACH;
        };
        let ray = Ray::new(ship.physics.body.position, Vec3::NEG_Y, GROUND_REACH);
        self.collision
            .raycast(ray, None, false)
            .map_or(GROUND_REACH, |hit| {
                (ship.physics.body.position - hit.point).length()
            })
    }
}
