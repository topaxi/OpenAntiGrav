//! What a laid Detonator bomb is drawn as: its parts' sizes, turn, colours and brightness.
//!
//! View state, not `World` state, as [`crate::detonator_look`]'s mines are: the simulation reads
//! none of it. `DetonatorBomb_Update` and `DetonatorBomb_AnimateToMusic` rewrite the fields the
//! materials are bound to every update, and `DetonatorBomb_DrawGlowEdges` the ring's as it draws
//! (`docs/ghidra/functions/ps3-hdfury-eu/detonator-mine-material.md`, "The bomb's parts"):
//!
//! ```text
//! s      = (s + 0.3 < band 4) ? band 4 : 0.95 s
//! size   = clamp(4 s, 2, 4)              the equalisers and the rays; the body is 2
//! flash  = 1 on a cannon hit, then 0.02 less an update
//! body   BombBrightness   0.2 + 2 flash
//! plates BombEQBrightness 0.8 + 2 flash
//! rays, lamps Brightness  clamp(size / 4 + flash, 0, 1)
//! ring   V_Offset         0.5 (size - 2) + flash
//!        Brightness       1 + 3 (size - 2) + 10 flash
//!        size             0.4 size + 2.3
//! ```
//!
//! The rays' and the ring's laws each add a word of a table no write was found to
//! (`0x00994420 + 0xc` and `+ 0x4`), read as `0` on the running original and left out.

use std::collections::BTreeMap;

use oag_core::math::{Mat4, Vec3};
use oag_tables::effectsettings::DetonatorColours;

use crate::Race;
use crate::detonator_look::{band_level, follow, spin_phase, spun_basis};
use crate::weapons::camera_facing_matrix;

/// The body's size, and the smallest the equalisers take.
const BODY_SIZE: f32 = 2.0;
/// The equalisers' size is `clamp(4 s, 2, 4)`.
const SIZE_GAIN: f32 = 4.0;
/// The frequency band the bomb's envelope follows.
const BAND: usize = 4;
/// What a hit's flash loses in an update.
const FLASH_FADE: f32 = 0.02;

/// One laid bomb's envelope, flash and age. The first two are stepped; the age is the race clock's
/// when it is read, so what reads a bomb's turn need not come after the step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct BombPose {
    /// The music's envelope, `b+0x124`.
    pub(crate) envelope: f32,
    /// The hit flash, `b+0x154`.
    pub(crate) flash: f32,
    /// Seconds since it was laid, `b+0x15c`.
    pub(crate) age: f32,
    /// The hits the flash has already answered, `b+0x150`.
    hits: u8,
}

impl BombPose {
    /// One update against the music's `level` in the bomb's band and the `hits` it has taken.
    pub(crate) fn step(&mut self, level: f32, hits: u8) {
        if hits != self.hits {
            self.hits = hits;
            self.flash = 1.0;
        }
        self.flash = (self.flash - FLASH_FADE).max(0.0);
        self.envelope = follow(self.envelope, level);
    }

    /// The size the equalisers and the rays are drawn at.
    #[must_use]
    pub(crate) fn size(&self) -> f32 {
        (SIZE_GAIN * self.envelope).clamp(BODY_SIZE, SIZE_GAIN)
    }

    /// The size the glow edges are drawn at.
    #[must_use]
    pub(crate) fn ring_size(&self) -> f32 {
        0.4 * self.size() + 2.3
    }
}

/// What a bomb's five programs are handed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BombConstants {
    /// `BombColour` and `BombBrightness`: the stage's inner colour.
    pub(crate) body: ([f32; 3], f32),
    /// `BombEQColour` and `BombEQBrightness`: the stage's outer colour, as the other two parts'.
    pub(crate) equalisers: ([f32; 3], f32),
    /// The rays' and the lamps' `Colour` and `Brightness`.
    pub(crate) rays: ([f32; 3], f32),
    /// The glow edges' `RainbowColour` times their `Brightness`, and `V_Offset`.
    pub(crate) ring: ([f32; 3], f32),
}

impl BombConstants {
    #[must_use]
    pub(crate) fn of(stage: &DetonatorColours, pose: &BombPose) -> Self {
        let (size, flash) = (pose.size(), pose.flash);
        let past_rest = size - BODY_SIZE;
        let ring = 1.0 + 3.0 * past_rest + 10.0 * flash;
        Self {
            body: (stage.bomb_inner, 0.2 + 2.0 * flash),
            equalisers: (stage.bomb_outer, 0.8 + 2.0 * flash),
            rays: (stage.bomb_outer, (size / SIZE_GAIN + flash).clamp(0.0, 1.0)),
            ring: (stage.bomb_outer.map(|c| c * ring), 0.5 * past_rest + flash),
        }
    }
}

/// A laid bomb a comparison holds at the original's read: its envelope and its age.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BombPin {
    /// `b+0x124`.
    pub envelope: f32,
    /// `b+0x15c`, seconds.
    pub age: f32,
}

/// Pinned bombs by survey entry and lane.
pub(crate) type BombPins = BTreeMap<(u16, i8), BombPin>;

/// Every laid bomb's pose, the race clock it was first seen at, and the tick they were last
/// stepped to. Presentation only: nothing the simulation reads. The step counts ticks and not
/// frames, so neither a fast display, a second split view nor a paused race moves it.
#[derive(Debug, Default)]
pub(crate) struct BombPoses {
    stepped_at: Option<u64>,
    bombs: BTreeMap<(u16, i8), (BombPose, f32)>,
}

impl BombPoses {
    /// Brings every bomb of `laid` (its survey entry and lane, and the hits it has taken) up to
    /// `tick` against `level`, one update a tick, and drops the bombs no longer laid. A bomb seen
    /// for the first time is laid at the race clock `seconds`.
    pub(crate) fn advance(
        &mut self,
        laid: &[((u16, i8), u8)],
        level: f32,
        tick: u64,
        seconds: f32,
    ) {
        let updates = match self.stepped_at.replace(tick) {
            Some(last) => tick.saturating_sub(last),
            None => 1,
        };
        self.bombs
            .retain(|key, _| laid.iter().any(|(bomb, _)| bomb == key));
        for &(bomb, hits) in laid {
            let (pose, _) = self
                .bombs
                .entry(bomb)
                .or_insert((BombPose::default(), seconds));
            for _ in 0..updates {
                pose.step(level, hits);
            }
        }
    }

    /// The pose of `bomb` at the race clock `seconds`, held where `pins` names it.
    pub(crate) fn pose(&self, bomb: (u16, i8), pins: &BombPins, seconds: f32) -> BombPose {
        let mut pose = self.bombs.get(&bomb).map_or_else(Default::default, |b| {
            let age = (seconds - b.1).max(0.0);
            BombPose { age, ..b.0 }
        });
        if let Some(pin) = pins.get(&bomb) {
            pose.envelope = pin.envelope;
            pose.age = pin.age;
        }
        pose
    }
}

impl Race {
    /// Steps every laid Detonator bomb's envelope and flash up to the race's tick against the music's
    /// band `levels`. Nothing happens where the title's bomb holds still.
    pub(crate) fn step_bombs(&self, levels: &[f32]) {
        if self.view.detonator_bomb_spin.is_none() {
            return;
        }
        let field = &self.core.sim.world.detonator;
        let laid: Vec<_> = field
            .live_bombs()
            .iter()
            .zip(field.bomb_hits)
            .map(|(placed, hits)| ((placed.entry, placed.lane), hits))
            .collect();
        let mut poses = crate::drawable::lock(&self.view.bomb_poses);
        let flyby = self
            .view
            .rig
            .intro
            .as_ref()
            .map_or(0, |intro| intro.ticks());
        poses.advance(
            &laid,
            band_level(levels, BAND),
            self.core.sim.world.tick + u64::from(flyby),
            self.world_clock_seconds(),
        );
    }

    /// Holds laid bombs at the original's read (`--detonator-bomb`).
    pub fn pin_bombs(&self, pins: impl IntoIterator<Item = ((u16, i8), BombPin)>) {
        crate::drawable::lock(&self.view.bomb_pins).extend(pins);
    }

    /// Where the pose of each laid Detonator bomb begins in [`Self::bomb_model_matrices`], and
    /// those poses in its order. Empty where the title's bomb holds still.
    pub(crate) fn detonator_bomb_poses(&self) -> (usize, Vec<BombPose>) {
        let ordinary = self
            .projectile_model_matrices(oag_tables::weapons::Weapon::Bomb)
            .len();
        let (Some(detonator), Some(_)) = (&self.core.sim.detonator, self.view.detonator_bomb_spin)
        else {
            return (ordinary, Vec::new());
        };
        let lane_width = detonator.layout.values.distance_offset_between_mines;
        let poses = crate::drawable::lock(&self.view.bomb_poses);
        let pins = crate::drawable::lock(&self.view.bomb_pins);
        let seconds = self.world_clock_seconds();
        let laid = self.core.sim.world.detonator.live_bombs().iter();
        (
            ordinary,
            laid.filter(|placed| detonator.survey.point(placed, lane_width).is_some())
                .map(|placed| poses.pose((placed.entry, placed.lane), &pins, seconds))
                .collect(),
        )
    }

    /// The matrices of the equalisers and the rays for bodies drawn at `bodies`
    /// ([`Self::bomb_model_matrices`], of this tick or the one before): the same frame at the
    /// music's size.
    pub(crate) fn bomb_equaliser_matrices(&self, bodies: &[Mat4]) -> Vec<Mat4> {
        let (ordinary, poses) = self.detonator_bomb_poses();
        let mut matrices = bodies.to_vec();
        for (matrix, pose) in matrices.iter_mut().skip(ordinary).zip(&poses) {
            *matrix *= Mat4::from_scale(Vec3::splat(pose.size() / BODY_SIZE));
        }
        matrices
    }

    /// The matrices of the glow edges for bodies drawn at `bodies`: a ring at the bomb's position
    /// square to the camera's own axis `toward` (not to the line to the eye) and upright on the
    /// track, at a size of its own.
    pub(crate) fn bomb_ring_matrices(&self, bodies: &[Mat4], toward: Vec3) -> Vec<Mat4> {
        let (ordinary, poses) = self.detonator_bomb_poses();
        let mut matrices = bodies.to_vec();
        for (matrix, pose) in matrices.iter_mut().skip(ordinary).zip(&poses) {
            let position = matrix.w_axis.truncate();
            let up = matrix.y_axis.truncate();
            *matrix = camera_facing_matrix(position, up, position + toward)
                * Mat4::from_scale(Vec3::splat(pose.ring_size()));
        }
        matrices
    }
}

/// The basis of a laid bomb's body `age` seconds after it was laid, turning at `rate`: the world
/// axes turned about `up`, at the body's own size. A bomb turns the other way round from a mine:
/// `DetonatorBomb_AnimateToMusic` negates the phase it hands the same helper (`0x006772d8`).
pub(crate) fn body_matrix(position: Vec3, up: Vec3, rate: f32, age: f32) -> Mat4 {
    Mat4::from_translation(position)
        * Mat4::from_mat3(spun_basis(up, -spin_phase(rate, age)))
        * Mat4::from_scale(Vec3::splat(BODY_SIZE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loud(envelope: f32) -> BombPose {
        BombPose {
            envelope,
            ..BombPose::default()
        }
    }

    /// The live bomb the law was read against: `b+0x124` at 0.87375 gives the fields beside it.
    #[test]
    fn a_loud_bombs_values_are_the_running_originals() {
        let stage = DetonatorColours {
            mine: [0.0; 3],
            mine_electricity: [0.0; 3],
            bomb_inner: [1.0, 0.502, 0.255],
            bomb_outer: [1.0, 0.439, 0.098],
        };
        let pose = loud(0.873_75);
        let near = |a: f32, b: f32| assert!((a - b).abs() < 1.0e-3, "{a} against {b}");
        near(pose.size(), 3.495);
        near(pose.ring_size(), 3.698);
        let look = BombConstants::of(&stage, &pose);
        assert_eq!(look.body, (stage.bomb_inner, 0.2));
        assert_eq!(look.equalisers, (stage.bomb_outer, 0.8));
        assert_eq!(look.rays.0, stage.bomb_outer);
        near(look.rays.1, 0.873_75);
        near(look.ring.1, 0.747_5);
        near(look.ring.0[0], 5.485);
        near(look.ring.0[1], 5.485 * 0.439);
    }

    #[test]
    fn a_quiet_bomb_rests_at_the_smallest_size_and_a_loud_one_stops_at_the_largest() {
        assert_eq!(loud(0.0).size(), 2.0);
        assert_eq!(loud(0.5).size(), 2.0);
        assert_eq!(loud(1.0).size(), 4.0);
    }

    #[test]
    fn a_hit_flashes_once_and_fades_over_fifty_updates() {
        let mut bomb = BombPose::default();
        bomb.step(0.0, 0);
        assert_eq!(bomb.flash, 0.0, "an unhit bomb does not flash");
        bomb.step(0.0, 1);
        assert!((bomb.flash - 0.98).abs() < 1.0e-6);
        for _ in 0..24 {
            bomb.step(0.0, 1);
        }
        assert!((bomb.flash - 0.5).abs() < 1.0e-4, "{}", bomb.flash);
        for _ in 0..30 {
            bomb.step(0.0, 1);
        }
        assert_eq!(bomb.flash, 0.0);
    }

    #[test]
    fn a_bomb_steps_once_a_tick_however_often_it_is_drawn() {
        let mut bombs = BombPoses::default();
        let (laid, none) = ([((7, -1), 0)], BombPins::new());
        bombs.advance(&laid, 1.0, 60, 1.0);
        bombs.advance(&laid, 0.0, 60, 1.0);
        assert_eq!(bombs.pose((7, -1), &none, 1.0).envelope, 1.0);
        // The turn runs on before the step of its own frame.
        assert_eq!(bombs.pose((7, -1), &none, 1.25).age, 0.25);
        // Two ticks in one frame are two updates.
        bombs.advance(&laid, 0.0, 62, 1.5);
        let pose = bombs.pose((7, -1), &none, 1.5);
        assert!((pose.envelope - 0.95 * 0.95).abs() < 1.0e-6);
        assert_eq!(pose.age, 0.5);
        // A rewound clock steps nothing.
        bombs.advance(&laid, 0.0, 10, 1.5);
        assert_eq!(bombs.pose((7, -1), &none, 1.5), pose);
        bombs.advance(&[], 0.0, 63, 2.0);
        assert_eq!(bombs.pose((7, -1), &none, 2.0), BombPose::default());
    }

    #[test]
    fn a_pinned_bomb_holds_the_originals_envelope_and_age() {
        let mut bombs = BombPoses::default();
        bombs.advance(&[((7, -1), 0)], 0.0, 1, 1.0);
        let pin = BombPin {
            envelope: 0.75,
            age: 9.0,
        };
        let held = bombs.pose((7, -1), &BombPins::from([((7, -1), pin)]), 1.5);
        assert_eq!((held.envelope, held.age), (0.75, 9.0));
    }

    #[test]
    fn the_body_turns_about_the_tracks_up_at_twice_the_models_size() {
        let quarter = body_matrix(Vec3::X, Vec3::Y, 4.0, std::f32::consts::FRAC_PI_8);
        assert!((quarter.x_axis.truncate() - Vec3::new(0.0, 0.0, -2.0)).length() < 1.0e-5);
        assert!((quarter.y_axis.truncate() - Vec3::new(0.0, 2.0, 0.0)).length() < 1.0e-5);
        assert_eq!(quarter.w_axis.truncate(), Vec3::X);
    }
}
