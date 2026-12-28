//! The original's pull-in: an external eye that would end up outside the track comes closer to
//! the craft (`Camera_UpdatePlayerView`, `0x0883c0cc`, and
//! `docs/ghidra/functions/psp-pulse-usa/camera.md`, "The pull-in").
//!
//! It runs on the eye the chase rig publishes and moves it along the line from the craft, so
//! the view keeps the rig's direction. What the line meets is the caller's to ask: this holds
//! the geometry and the one number that lives between frames.

use oag_core::math::{Mat4, Vec3};

/// How far past the eye the sweep looks, less where the eye is within a unit of that.
const PAST_THE_EYE: f32 = 3.0;

/// How much of the way to its distance the eye goes each frame of the original's 60 Hz.
const EASE: f32 = 0.5;

/// The distance the cockpit view leaves, from which the next external view eases out.
const LEFT_BY_THE_COCKPIT: f32 = 2.5;

/// Below this distance the eye is raised in the world.
const RAISED_BELOW: f32 = 7.5;

/// How much it is raised for each unit it is short.
const RAISE: f32 = 0.5;

/// The line a chase eye is swept along, from the craft to a little past the eye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sweep {
    /// The craft.
    pub from: Vec3,
    /// Where the sweep ends, past the eye.
    pub to: Vec3,
    direction: Vec3,
    length: f32,
    past: f32,
}

impl Sweep {
    /// The sweep of a rig that put its `eye` behind `craft`.
    #[must_use]
    pub fn new(craft: Vec3, eye: Vec3) -> Self {
        let ray = eye - craft;
        let length = ray.length();
        let direction = ray.normalize_or_zero();
        let past = (length - 1.0).min(PAST_THE_EYE);
        Self {
            from: craft,
            to: eye + direction * past,
            direction,
            length,
            past,
        }
    }

    /// How far out the eye may sit: short of what was `met` (a point and its normal) by up to
    /// the part past the eye, the more the flatter the line meets it.
    fn allowed(&self, met: Option<(Vec3, Vec3)>) -> f32 {
        let Some((point, normal)) = met else {
            return self.length;
        };
        let flat = 1.0 - normal.dot(self.direction).abs();
        ((point - self.from).length() - self.past * flat).min(self.length)
    }
}

/// How far from the craft the eye is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PullIn {
    distance: f32,
}

impl PullIn {
    /// An eye already at the end of its rig, as a race start and a respawn seat it.
    #[must_use]
    pub fn settled(craft: Vec3, eye: Vec3) -> Self {
        Self {
            distance: (eye - craft).length(),
        }
    }

    /// An eye coming out of the cockpit, which leaves the distance close to the craft.
    #[must_use]
    pub fn from_cockpit() -> Self {
        Self {
            distance: LEFT_BY_THE_COCKPIT,
        }
    }

    /// One frame: half the way to the distance `sweep` allows with what it `met`.
    pub fn advance(&mut self, sweep: &Sweep, met: Option<(Vec3, Vec3)>) {
        self.distance += (sweep.allowed(met) - self.distance) * EASE;
    }

    /// Where the rig's `eye` ends up.
    #[must_use]
    pub fn eye(&self, craft: Vec3, eye: Vec3) -> Vec3 {
        let pulled = craft + (eye - craft).normalize_or_zero() * self.distance;
        pulled + Vec3::Y * ((RAISED_BELOW - self.distance).max(0.0) * RAISE)
    }

    /// The rig's `view`, its eye moved and its direction kept.
    #[must_use]
    pub fn view(&self, craft: Vec3, view: Mat4) -> Mat4 {
        let eye = view.inverse().w_axis.truncate();
        view * Mat4::from_translation(eye - self.eye(craft, eye))
    }
}

#[cfg(test)]
mod tests;
