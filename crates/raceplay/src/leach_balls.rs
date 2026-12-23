//! 2048's LeachBeam balls: `WO_LEACHBEAM_BALL` in each place a ball object of the original shows.
//!
//! An HD-lineage mode shows a ball model there; 2048's own events create this effect instead
//! (`0x811ebda8`), move it with the ball every tick (`0x811ebbf0`) and release it dead when the
//! ball is switched off. A beam owns four balls and every craft one more for the beam it holds.
//! Addresses and confidence: `docs/ghidra/functions/vita-2048-eu-v104/leach-balls.md`.

use oag_core::math::Vec3;
use oag_fx::leach_strip::Phase;
use oag_fx::psys::Playing;
use oag_gameplay::MAX_SHIPS;
use oag_title::Trigger;
use oag_weapons::projectile::leach_beam::{Kind, POOL_SIZE, trip};

use super::{Race, RaceView};

/// A ball's size word (`+0x6c`) times this is its effect's severity (`0x811ebbf0`).
const SEVERITY: f32 = 0.540_540_5;

/// The flying ball's, the drain ball's and a full held ball's size (`0x811ec7fc`, `0x811eacf0`).
const SIZE: f32 = 2.4;

/// The size of the two balls at the strip's ends (`0x811ec7fc`).
const END_SIZE: f32 = 3.0;

/// Seconds a held ball takes to grow, and to shrink once the weapon is gone (`0x811eacf0`).
const GROW_SECONDS: f32 = 0.8;
const SHRINK_SECONDS: f32 = 0.6;

/// How far up the muzzle's frame the held ball sits in the internal view (`0x811eae66`).
const INTERNAL_OFFSET: f32 = -2.6;

/// Where a beam shows a ball. The flight and the return are one object of the original, switched
/// off and on again between them, so each is its own instance here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
enum Place {
    Flight,
    Return,
    TargetEnd,
    ShooterEnd,
    Drain,
}

const PLACES: [Place; 5] = [
    Place::Flight,
    Place::Return,
    Place::TargetEnd,
    Place::ShooterEnd,
    Place::Drain,
];

impl Place {
    /// How far along the strip the ball is, 0 at the target and 1 at the shooter, `None` while
    /// it is off. `drain` is the drain trip's own fraction.
    fn fraction(self, phase: Phase, age: f32, drain: f32) -> Option<f32> {
        match (self, phase) {
            (Self::Flight, Phase::Ball) => Some(1.0 - age / oag_fx::leach_strip::BALL_SECONDS),
            (Self::Return, Phase::Revealing { reveal }) => Some(reveal),
            (Self::TargetEnd, Phase::Revealing { .. } | Phase::Held) => Some(0.0),
            (Self::ShooterEnd, Phase::Revealing { .. } | Phase::Held) => Some(1.0),
            (Self::Drain, Phase::Held) => Some(drain),
            _ => None,
        }
    }

    const fn size(self) -> f32 {
        match self {
            Self::TargetEnd | Self::ShooterEnd => END_SIZE,
            Self::Flight | Self::Return | Self::Drain => SIZE,
        }
    }
}

/// A held ball: its instance and the ramp its size follows (`0x811ec0ae`).
#[derive(Debug, Clone, Copy)]
struct Held {
    playing: Playing,
    clock: f32,
    shrinking: bool,
}

impl Held {
    fn size(self) -> f32 {
        if self.shrinking {
            SIZE * (1.0 - self.clock / SHRINK_SECONDS)
        } else {
            SIZE * (self.clock / GROW_SECONDS).min(1.0)
        }
    }
}

/// Every ball effect alive.
#[derive(Debug, Clone, Default)]
pub(crate) struct Balls {
    beams: [[Option<Playing>; PLACES.len()]; POOL_SIZE],
    held: [Option<Held>; MAX_SHIPS],
}

impl Race {
    /// One tick of every LeachBeam ball, where the title raises an effect for it.
    pub(crate) fn advance_leach_balls(&mut self) {
        let Some(effect) = self.view.handles.get(Trigger::LeachbeamBall).cloned() else {
            return;
        };
        let mut balls = std::mem::take(&mut self.view.leach_balls);
        for (entry, instances) in balls.beams.iter_mut().enumerate() {
            for (place, playing) in PLACES.into_iter().zip(instances) {
                let at = self.leach_ball_at(entry, place);
                let stage = &mut self.view.stage;
                match (at, *playing) {
                    (Some(at), Some(playing)) => stage.follow(playing, at),
                    (Some(at), None) => {
                        *playing = stage.attach(&effect, at, place.size() * SEVERITY);
                    }
                    (None, Some(gone)) => {
                        stage.kill(gone);
                        *playing = None;
                    }
                    (None, None) => {}
                }
            }
        }
        for (slot, held) in balls.held.iter_mut().enumerate() {
            self.advance_held_leach_ball(&effect, slot, held);
        }
        self.view.leach_balls = balls;
    }

    /// Where each beam's drain ball is: the point a held beam's light travels on.
    pub(crate) fn leach_drain_points(&self) -> impl Iterator<Item = Vec3> + '_ {
        (0..POOL_SIZE).filter_map(|entry| self.leach_ball_at(entry, Place::Drain))
    }

    /// Where the ball of `place` on beam `entry` is, `None` while the beam shows none.
    fn leach_ball_at(&self, entry: usize, place: Place) -> Option<Vec3> {
        let beam = self.core.sim.world.leach_beams[entry]
            .filter(|beam| beam.kind == Kind::Locked && beam.disconnected_at.is_none())?;
        let period = trip::period(self.core.sim.leach_trip_gap(beam));
        let drain = (self.view.leach_ball_elapsed[entry] / period).clamp(0.0, 1.0);
        let fraction = place.fraction(Phase::at(beam.age), beam.age, drain)?;
        self.leach_ball_on_strip(beam, fraction)
    }

    fn advance_held_leach_ball(
        &mut self,
        effect: &std::sync::Arc<oag_fx::psys::Effect>,
        slot: usize,
        held: &mut Option<Held>,
    ) {
        let ship = &self.core.sim.world.ships[slot];
        let holding =
            ship.active && ship.pickup.weapon == Some(oag_tables::weapons::Weapon::LeachBeam);
        let at = self.view.held_leach_ball_point(&self.core, slot);
        let stage = &mut self.view.stage;
        let (Some(at), Some(ball)) = (at, held.as_mut()) else {
            if let (Some(gone), None) = (*held, at) {
                stage.kill(gone.playing);
                *held = None;
            } else if let (true, Some(at)) = (holding, at) {
                *held = stage.attach(effect, at, 0.0).map(|playing| Held {
                    playing,
                    clock: 0.0,
                    shrinking: false,
                });
            }
            return;
        };
        if ball.shrinking == holding {
            (ball.shrinking, ball.clock) = (!holding, 0.0);
        } else {
            ball.clock += self.core.sim.dt;
        }
        if ball.shrinking && ball.clock >= SHRINK_SECONDS {
            stage.kill(ball.playing);
            *held = None;
            return;
        }
        stage.rescale(ball.playing, ball.size() * SEVERITY);
        stage.follow(ball.playing, at);
    }
}

impl RaceView {
    /// The held ball's place: one row of the muzzle's frame ahead of it, and
    /// [`INTERNAL_OFFSET`] up the frame for the craft the internal view sits in
    /// (`0x811eae66`). The frame faces the way a Plasma bolt leaves it (`0x811fc07e`), which is
    /// this engine's `-Z`. The rows are the model matrix's, so they carry the craft scale.
    pub(super) fn held_leach_ball_point(&self, core: &super::SimRace, slot: usize) -> Option<Vec3> {
        let model = self.ship_model_matrix_of(core, slot);
        let inside = slot == 0 && self.camera_view == oag_display::display::CameraView::Internal;
        let up = if inside { INTERNAL_OFFSET } else { 0.0 };
        let at = self.muzzle_of(core, slot)?;
        Some(at - model.z_axis.truncate() + model.y_axis.truncate() * up)
    }
}

impl Race {
    /// The ball effects alive, `(on beams, held, particles)`, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn leach_balls_for_tests(&self) -> (usize, usize, usize) {
        let view = &self.view;
        let particles = view
            .handles
            .get(Trigger::LeachbeamBall)
            .map_or(0, |effect| view.stage.alive_of_effect(effect));
        (
            view.leach_balls.beams.iter().flatten().flatten().count(),
            view.leach_balls.held.iter().flatten().count(),
            particles,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The places a ball shows in each state of `LeachBeam_Update` (`0x811e9984`), and how far
    /// along the strip each is: out to the target, back to the shooter, then the drain trip.
    #[test]
    fn each_state_shows_its_own_balls() {
        let at = |age: f32| PLACES.map(|place| place.fraction(Phase::at(age), age, 0.25));
        assert_eq!(at(0.0), [Some(1.0), None, None, None, None]);
        assert_eq!(at(0.2), [Some(0.5), None, None, None, None]);
        let [flight, back, target, shooter, drain] = at(0.55);
        assert_eq!(
            (flight, target, shooter, drain),
            (None, Some(0.0), Some(1.0), None)
        );
        assert!((back.unwrap() - 0.5).abs() < 1.0e-4, "{back:?}");
        assert_eq!(at(1.0), [None, None, Some(0.0), Some(1.0), Some(0.25)]);
        assert_eq!(PLACES.map(Place::size), [2.4, 2.4, 3.0, 3.0, 2.4]);
    }
}
