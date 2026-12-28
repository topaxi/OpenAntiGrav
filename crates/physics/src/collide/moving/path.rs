//! How a part moves: a pure function of the ticks since its start.

#[cfg(target_os = "psp")]
use alloc::vec::Vec;

use oag_core::TickRate;
use oag_core::math::{Mat3, Quat, Vec3, lerp};

/// Where a part stands: turned about its own origin, then moved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    turn: Mat3,
    at: Vec3,
}

impl Place {
    /// A part turned by `turn`, of any length but zero, with its origin at `at`.
    #[must_use]
    pub fn new(turn: Quat, at: Vec3) -> Self {
        Self {
            turn: Mat3::from_quat(unit(turn)),
            at,
        }
    }

    /// A direction of the part's own space, in the world.
    pub(super) fn turned_out(&self, direction: Vec3) -> Vec3 {
        self.turn * direction
    }

    /// A world direction in the part's own space: the turn's transpose is its inverse.
    pub(super) fn turned_in(&self, direction: Vec3) -> Vec3 {
        Vec3::new(
            self.turn.x_axis.dot(direction),
            self.turn.y_axis.dot(direction),
            self.turn.z_axis.dot(direction),
        )
    }

    /// The turn from `earlier` to here as an axis times the sine of its angle, which is the angle
    /// itself for the small turn of a tick.
    pub(super) fn turned_since(&self, earlier: &Self) -> Vec3 {
        let turn = self.turn * earlier.turn.transpose();
        Vec3::new(
            turn.y_axis.z - turn.z_axis.y,
            turn.z_axis.x - turn.x_axis.z,
            turn.x_axis.y - turn.y_axis.x,
        ) * 0.5
    }

    /// A point of the part's own space, in the world.
    #[must_use]
    pub fn to_world(&self, point: Vec3) -> Vec3 {
        self.turned_out(point) + self.at
    }

    /// A world point in the part's own space.
    #[must_use]
    pub fn to_local(&self, point: Vec3) -> Vec3 {
        self.turned_in(point - self.at)
    }
}

/// The keys of one part's motion. A property without keys keeps its resting value.
#[derive(Debug, Clone, PartialEq)]
pub struct Keys {
    /// Where the part stands without [`Self::moves`].
    pub at: Vec3,
    /// How the part is turned without [`Self::turns`].
    pub turn: Quat,
    /// Positions by second, ascending.
    pub moves: Vec<(f32, Vec3)>,
    /// Turns by second, ascending.
    pub turns: Vec<(f32, Quat)>,
    /// The animation's length, which the parts it moves share.
    pub seconds: f32,
    /// Whether it starts again at its end, rather than staying there.
    pub repeats: bool,
}

/// One part's motion.
///
/// Time is counted in whole ticks and a repeat wraps in them, so the hundredth round is the
/// first one to the bit and a long race costs no precision.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    keys: Keys,
    /// The animation's length in ticks, at least one.
    ticks: u64,
}

impl Path {
    /// The motion `keys` describe, its length rounded to whole ticks.
    #[must_use]
    pub fn new(keys: Keys) -> Self {
        let ticks = (keys.seconds * TickRate::DEFAULT.hz() as f32).round();
        Self {
            // A float cast saturates, and takes `NaN` to zero.
            ticks: (ticks as u64).max(1),
            keys,
        }
    }

    /// The animation's length in ticks.
    #[must_use]
    pub fn ticks(&self) -> u64 {
        self.ticks
    }

    /// Whether it starts again at its end.
    #[must_use]
    pub fn repeats(&self) -> bool {
        self.keys.repeats
    }

    /// The tick of the animation it is at `elapsed` ticks after its start.
    #[must_use]
    pub fn phase(&self, elapsed: u64) -> u64 {
        if self.keys.repeats {
            elapsed % self.ticks
        } else {
            elapsed.min(self.ticks)
        }
    }

    /// Where the part stands `elapsed` ticks after its start.
    #[must_use]
    pub fn place(&self, elapsed: u64) -> Place {
        let phase = self.phase(elapsed);
        // The share of the length, not the ticks' own seconds: a length that is no whole number
        // of ticks still ends on its last key.
        let seconds = phase as f32 / self.ticks as f32 * self.keys.seconds;
        Place::new(
            between(&self.keys.turns, seconds, towards).unwrap_or(self.keys.turn),
            between(&self.keys.moves, seconds, |a, b, t| a + (b - a) * t).unwrap_or(self.keys.at),
        )
    }
}

/// The value at `seconds`: held before the first key and after the last, `None` without keys.
fn between<T: Copy>(keys: &[(f32, T)], seconds: f32, blend: impl Fn(T, T, f32) -> T) -> Option<T> {
    let next = keys.partition_point(|(at, _)| *at <= seconds);
    let Some(&(from, a)) = next.checked_sub(1).and_then(|last| keys.get(last)) else {
        return keys.first().map(|(_, first)| *first);
    };
    let Some(&(to, b)) = keys.get(next) else {
        return Some(a);
    };
    Some(blend(a, b, (seconds - from) / (to - from)))
}

/// The turn `t` of the way from `a` to `b` the short way round, blended component by component
/// and brought back to length: no trigonometry, which differs between machines.
fn towards(a: Quat, b: Quat, t: f32) -> Quat {
    let side = if a.dot(b) < 0.0 { -1.0 } else { 1.0 };
    unit(Quat::from_xyzw(
        lerp(a.x, b.x * side, t),
        lerp(a.y, b.y * side, t),
        lerp(a.z, b.z * side, t),
        lerp(a.w, b.w * side, t),
    ))
}

/// `turn` at length one, or no turn for one that has no length.
fn unit(turn: Quat) -> Quat {
    let length = turn.dot(turn).sqrt();
    if length > 0.0 && length.is_finite() {
        Quat::from_xyzw(
            turn.x / length,
            turn.y / length,
            turn.z / length,
            turn.w / length,
        )
    } else {
        Quat::IDENTITY
    }
}
