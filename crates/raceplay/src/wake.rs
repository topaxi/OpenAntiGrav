//! The wake 2048's own craft lay instead of HD's exhaust ribbon: when a point is laid, and what a
//! view draws of it. The law is [`oag_fx::exhaust::wake`]'s.

use crate::{Race, RaceView, SimRace};
use oag_core::Rng;
use oag_core::math::{Mat4, Vec3};
use oag_fx::exhaust::wake::pipeline::Placement;
use oag_fx::exhaust::wake::{Craft, Wake};
use oag_physics::damage::CraftState;
use oag_physics::hover::TARGET_GLOBAL_SCALE;

/// Seed for the wakes' draws, apart from every other effect's so that none of their streams moves.
const WAKE_SEED: u64 = 0x7_0b_2b_31;

/// The wake of the craft in `slot`, with nothing laid yet.
pub(super) fn laid_by(slot: usize) -> Box<Wake> {
    Box::new(Wake::new(Rng::new(WAKE_SEED + slot as u64)))
}

impl RaceView {
    /// Lays this tick's points behind `slot`, drawn at `position` with `thrust` on the engine's
    /// own scale. Nothing on a craft that lays no wake.
    pub(super) fn advance_wake(
        &mut self,
        core: &SimRace,
        slot: usize,
        position: Vec3,
        thrust: f32,
    ) {
        let Some(wake) = &mut self.wakes[slot] else {
            return;
        };
        let ship = &core.sim.world.ships[slot].physics;
        wake.push(&Craft {
            position,
            right: ship.body.right() * TARGET_GLOBAL_SCALE,
            up: ship.body.up() * TARGET_GLOBAL_SCALE,
            forward: ship.body.forward() * TARGET_GLOBAL_SCALE,
            speed_kmh: self.exhaust[slot].speed_kmh(),
            throttle: (thrust / oag_physics::controls::CONTROL_MAX).clamp(0.0, 1.0),
            gone: matches!(
                ship.craft_state,
                CraftState::Destroyed | CraftState::Eliminated
            ),
        });
    }
}

impl RaceView {
    /// Keeps the wakes empty until GO: in the grid state the original collapses each stream onto
    /// its newest point every update, so a craft waiting on the grid shows none.
    pub(super) fn hold_wakes_on_the_grid(&mut self, core: &SimRace) {
        if oag_race::RaceState::thrust_gated(core.sim.world.tick) {
            for wake in self.wakes.iter_mut().flatten() {
                wake.clear();
            }
        }
    }
}

impl Race {
    /// Whether any craft of this race lays a wake, so a scene for it needs the pass.
    #[must_use]
    pub fn lays_wakes(&self) -> bool {
        self.view.wakes.iter().any(Option::is_some)
    }

    /// The wakes as the view being drawn sees them, `None` where there is nothing to draw.
    pub(crate) fn wake_placement(
        &self,
        projection: Mat4,
        viewport: (f32, f32, f32, f32),
    ) -> Option<Placement> {
        if !self.lays_wakes() {
            return None;
        }
        let view = self.view.view(&self.core);
        let eye = view.inverse().w_axis.truncate();
        let alpha = self.world_alpha().unwrap_or(1.0);
        let mut placement = Placement {
            view_projection: projection * view,
            projection,
            viewport: [viewport.0, viewport.1, viewport.2, viewport.3],
            ..Placement::default()
        };
        for (wake, ship) in self.view.wakes.iter().zip(&self.core.sim.world.ships) {
            if let Some(wake) = wake.as_ref().filter(|_| ship.in_world()) {
                placement
                    .strips
                    .extend(wake.extend_vertices(&mut placement.vertices, eye, alpha));
            }
        }
        (!placement.is_empty()).then_some(placement)
    }
}
