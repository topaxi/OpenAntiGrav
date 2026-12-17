//! The look-back view: what the player sees while holding the look-back button.
//!
//! Its numbers are **data, not code**, from `<BackwardCamera fov height length
//! pitch/>` in the team's own handling document, like [`super::internal`]'s.
//! [`BackwardParams`] has no `Default` for the same reason.
//!
//! # What is recovered
//!
//! Read at instruction level out of `Ship_UpdateBackwardCamera` (Pulse PSP
//! `0x0883f7b8`, Pure PSP `0x08924e1c`, the same instructions in both), the one
//! writer of the `player backward tripod`. See
//! `docs/ghidra/functions/psp-pulse-usa/look-back.md`.
//!
//! - **The eye is rigid**: `position - forward * length`, then the Quake's
//!   smoothed wave height added to its **world** `y` (not along the ship's up, as
//!   the cockpit adds it), then [`EYE_RISE`] along the ship's up.
//! - **`<BackwardCamera height>` is never read.** The rise is the code literal
//!   [`EYE_RISE`]; the authored `height` is parsed and dropped, as the rig's
//!   `headtilt` is.
//! - **The aim is [`super::internal::AIM_DISTANCE`] behind the eye**, raised by
//!   `pitch` along the ship's up: the cockpit rig's construction turned round.
//! - **The up vector is the drawn hull's**, so the view rolls with the barrel roll
//!   and the steering lean the hull is drawn with
//!   ([`oag_race::roll::display_rotation`]).
//! - **The field is `<BackwardCamera fov>`** plus the same speed widen the other
//!   rigs take; the caller adds that.
//!
//! HD, Omega and 2048 use this law too, **inherited, chosen, not measured**. Their own
//! rig has no such rise and lifts along the craft's up (`look-back.md`, "Other titles").

use oag_core::math::{Mat4, Vec3, camera};

use oag_race::chase_rig::Target;

use super::internal::AIM_DISTANCE;

/// How far the eye rises along the ship's up, in world units: the code literal
/// `0x40a00000` at `0x0883f8ac` (Pulse) and `0x08924f04` (Pure), standing where
/// an authored `height` would be.
pub const EYE_RISE: f32 = 5.0;

/// The three `<BackwardCamera>` values the rig reads.
///
/// Deliberately not `Default`: see the module documentation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackwardParams {
    /// Field of view, vertical degrees at the authored 480x272 aspect, the unit
    /// every other rig's `fov` is in.
    pub fov: f32,
    /// How far behind the ship's centre the eye sits, along its forward axis.
    pub length: f32,
    /// How far the aim point rises above the eye over a run of
    /// [`AIM_DISTANCE`].
    pub pitch: f32,
}

/// Where the eye sits: `length` behind the ship, lifted by `lift` in world `y`
/// and by [`EYE_RISE`] along the ship's up.
#[must_use]
pub fn eye(target: Target, params: &BackwardParams, lift: f32) -> Vec3 {
    target.position - target.forward * params.length + Vec3::Y * lift + target.up * EYE_RISE
}

/// The point the camera aims at: [`AIM_DISTANCE`] behind the eye, raised by
/// `pitch`.
#[must_use]
pub fn look_at_point(target: Target, params: &BackwardParams, lift: f32) -> Vec3 {
    eye(target, params, lift) - target.forward * AIM_DISTANCE + target.up * params.pitch
}

/// The view matrix for the look-back view.
///
/// `roll_phase` and `steer_lean` turn the up vector as the drawn hull is turned
/// (the rig hands the tripod the hull display node's up row); the eye and the aim
/// point stay on the unrolled body axes, as in the original.
#[must_use]
pub fn view(
    target: Target,
    params: &BackwardParams,
    roll_phase: f32,
    steer_lean: f32,
    lift: f32,
) -> Mat4 {
    let up = oag_race::roll::display_rotation(target.forward, roll_phase, steer_lean) * target.up;
    camera::look_at(
        eye(target, params, lift),
        look_at_point(target, params, lift),
        up,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target() -> Target {
        Target {
            position: Vec3::ZERO,
            forward: Vec3::X,
            up: Vec3::Y,
        }
    }

    fn params() -> BackwardParams {
        BackwardParams {
            fov: 65.0,
            length: 3.0,
            pitch: 1.0,
        }
    }

    #[test]
    fn the_eye_sits_behind_the_ship_and_five_units_up() {
        let eye = eye(target(), &params(), 0.0);
        assert_eq!(eye, Vec3::new(-3.0, EYE_RISE, 0.0));
    }

    #[test]
    fn the_aim_is_ten_units_further_back_and_raised_by_pitch() {
        let aim = look_at_point(target(), &params(), 0.0);
        assert_eq!(aim, Vec3::new(-3.0 - AIM_DISTANCE, EYE_RISE + 1.0, 0.0));
    }

    #[test]
    fn the_wave_lift_rides_world_y_not_the_ships_up() {
        let tipped = Target {
            position: Vec3::ZERO,
            forward: Vec3::X,
            up: Vec3::Z,
        };
        let flat = eye(tipped, &params(), 0.0);
        let lifted = eye(tipped, &params(), 2.0);
        assert_eq!(lifted - flat, Vec3::new(0.0, 2.0, 0.0));
    }

    #[test]
    fn the_view_looks_backwards() {
        let view = view(target(), &params(), 0.0, 0.0, 0.0);
        // A right-handed view looks down its own -Z: the ship's -forward maps there.
        let dir = view.transform_vector3(-Vec3::X);
        assert!(dir.z < -0.99, "{dir:?}");
    }

    #[test]
    fn a_steering_lean_rolls_the_view_and_moves_neither_point() {
        let level = view(target(), &params(), 0.0, 0.0, 0.0);
        let leaning = view(target(), &params(), 0.0, 1.0, 0.0);
        assert_ne!(level, leaning);
        let eye_of = |m: Mat4| m.inverse().w_axis.truncate();
        assert!((eye_of(level) - eye_of(leaning)).length() < 1e-5);
    }
}
