//! The spray a craft tows over water: `WO_WATER_TAIL` on 2048 and Omega
//! (`docs/ghidra/functions/vita-2048-eu-v104/surface-trails.md`).
//!
//! The original builds one instance per craft, opponents included, and switches it by the
//! surface under the craft: on over ground marked [`oag_vex::kdcol::WATER`], above
//! [`MIN_SPEED_SQUARED`], within [`REACH_SQUARED`] of the camera; off otherwise, and in
//! Zone and Zone Battle. It rides the
//! ground under the craft, turned to that ground's normal; both its emitters throw along it.
//!
//! **Omitted**: the original also rests an instance more than 35 units off and behind the
//! camera, which no frame shows.

use super::*;
use oag_physics::TriangleSoup;
use oag_physics::collide::{Ray, Raycaster, Surface};

/// The craft's speed, squared, past which it tows its spray (`0x812ca96e`: 20 units/s).
pub(crate) const MIN_SPEED_SQUARED: f32 = 400.0;

/// The distance to the camera, squared, at which the spray is off (`0x812ca96e`).
pub(crate) const REACH_SQUARED: f32 = 562_500.0;

/// Two hits this close along one ray are the same ground: the water's triangles are copied out
/// of the floor they belong to.
const SAME_GROUND: f32 = 0.01;

/// The circuit's water and what each craft tows over it.
#[derive(Debug, Clone, Default)]
pub(super) struct WaterTails {
    water: Option<std::sync::Arc<TriangleSoup>>,
    towed: [Option<psys::Playing>; MAX_SHIPS],
}

impl WaterTails {
    /// `triangles` in world space; a circuit with none tows nothing.
    pub(super) fn new(triangles: &[[[f32; 3]; 3]]) -> Self {
        let water = (!triangles.is_empty()).then(|| {
            let corners = triangles.concat();
            let indices = (0..corners.len() as u32)
                .step_by(3)
                .map(|at| [at, at + 1, at + 2])
                .collect();
            std::sync::Arc::new(TriangleSoup::new(
                corners,
                indices,
                Vec::new(),
                Surface::Floor,
                0,
            ))
        });
        Self {
            water,
            towed: [None; MAX_SHIPS],
        }
    }

    /// The water under a craft, as `(point, normal)`: what its hover rides, and marked water.
    fn under(
        &self,
        ship: &oag_gameplay::Ship,
        collision: &oag_physics::CollisionWorld,
    ) -> Option<(Vec3, Vec3)> {
        let body = &ship.physics.body;
        let reach = oag_physics::hover::target_height(
            &ship.handling,
            ship.physics.mag_lock_blend,
            ship.physics.slowdown_timer,
        ) - oag_physics::hover::probe_offsets()[0].y;
        let ray = Ray::new(body.position, -body.up(), reach);
        let water = self.water.as_ref()?.raycast(ray, None, false)?;
        let ground = collision.raycast(ray, None, false)?;
        (water.distance <= ground.distance + SAME_GROUND).then_some((water.point, water.normal))
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// Starts, moves or lets go of every craft's spray, after the simulation's step.
    pub(crate) fn advance_water_tails(&mut self, core: &SimRace) {
        let zone = matches!(core.sim.world.mode(), Mode::Zone | Mode::ZoneBattle);
        if zone || self.water_tails.water.is_none() {
            return;
        }
        let Some(effect) = self.handles.get(Trigger::WaterTail).cloned() else {
            return;
        };
        let eyes = self.view_eyes(core);
        for slot in 0..usize::from(core.sim.world.ship_count).min(MAX_SHIPS) {
            let ship = &core.sim.world.ships[slot];
            let body = &ship.physics.body;
            let tows = core.sim.ship_active(slot)
                && body.linear_velocity.length_squared() > MIN_SPEED_SQUARED
                && eyes
                    .iter()
                    .any(|eye| (body.position - *eye).length_squared() < REACH_SQUARED);
            let ground = tows
                .then(|| self.water_tails.under(ship, &core.sim.collision))
                .flatten();
            match (self.water_tails.towed[slot], ground) {
                (None, Some((at, normal))) => {
                    let playing = self.stage.play_riding(&effect, at, 1.0);
                    if let Some(playing) = playing {
                        self.stage.orient(playing, normal);
                    }
                    self.water_tails.towed[slot] = playing;
                }
                (Some(playing), Some((at, normal))) => {
                    self.stage.follow(playing, at);
                    self.stage.orient(playing, normal);
                }
                (Some(playing), None) => {
                    self.stage.detach(playing);
                    self.water_tails.towed[slot] = None;
                }
                (None, None) => {}
            }
        }
    }
}

#[cfg(feature = "view")]
impl Race {
    /// Whether craft `slot` tows its spray now, and the spray's live particles over every craft.
    #[doc(hidden)]
    #[must_use]
    pub fn water_tail_for_tests(&self, slot: usize) -> (bool, usize) {
        let alive = self
            .view
            .handles
            .get(Trigger::WaterTail)
            .map_or(0, |effect| self.view.stage.alive_of_effect(effect));
        (self.view.water_tails.towed[slot].is_some(), alive)
    }
}

#[cfg(test)]
mod tests;
