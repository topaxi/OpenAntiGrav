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
//!   smoothed wave height added to its **world** `y`, then
//!   [`BackwardParams::rise`] along the ship's up.
//! - **`<BackwardCamera height>` is never read.** The rise is a code literal,
//!   `5.0`; the authored `height` is parsed and dropped, as the rig's
//!   `headtilt` is.
//! - **The aim is [`super::internal::AIM_DISTANCE`] behind the eye**, raised by
//!   `pitch` along the ship's up: the cockpit rig's construction turned round.
//! - **The up vector is the drawn hull's**, so the view rolls with the barrel roll
//!   and the steering lean the hull is drawn with
//!   ([`oag_race::roll::display_rotation`]).
//! - **The field is `<BackwardCamera fov>`** plus the same speed widen the other
//!   rigs take; the caller adds that.
//!
//! HD, 2048 and Omega pose the same rig with no rise and lift it along the craft's
//! up, so both are the caller's to pass (`look-back.md`, "The rig's per-title terms"). Their up
//! vector is **inherited from Pulse**, not read.

use oag_core::math::{Mat4, Vec3, camera};

use oag_race::chase_rig::Target;

use super::internal::AIM_DISTANCE;

/// The three `<BackwardCamera>` values the rig reads, and the title's own two
/// (`oag_title::look_back::LookBackRig`).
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
    /// How far the eye rises along the ship's up, in world units.
    pub rise: f32,
    /// Whether the field widens with forward speed, as the chase rigs' does.
    pub speed_widen: bool,
    /// Whether the viewed craft's engine flame and magstrip arcs are left out of this view (the
    /// caller's draw).
    pub hides_hull_fx: bool,
    /// Whether its absorb burst is (the caller's too).
    pub hides_absorb: bool,
}

/// Where the eye sits: `length` behind the ship, moved by the Quake's `lift` and
/// raised [`BackwardParams::rise`] along the ship's up.
#[must_use]
pub fn eye(target: Target, params: &BackwardParams, lift: Vec3) -> Vec3 {
    target.position - target.forward * params.length + lift + target.up * params.rise
}

/// The point the camera aims at: [`AIM_DISTANCE`] behind the eye, raised by
/// `pitch`.
#[must_use]
pub fn look_at_point(target: Target, params: &BackwardParams, lift: Vec3) -> Vec3 {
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
    lift: Vec3,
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
            rise: 5.0,
            speed_widen: true,
            hides_hull_fx: false,
            hides_absorb: false,
        }
    }

    #[test]
    fn the_eye_sits_behind_the_ship_and_five_units_up() {
        let eye = eye(target(), &params(), Vec3::ZERO);
        assert_eq!(eye, Vec3::new(-3.0, 5.0, 0.0));
    }

    #[test]
    fn the_aim_is_ten_units_further_back_and_raised_by_pitch() {
        let aim = look_at_point(target(), &params(), Vec3::ZERO);
        assert_eq!(aim, Vec3::new(-3.0 - AIM_DISTANCE, 5.0 + 1.0, 0.0));
    }

    #[test]
    fn the_lift_is_added_as_passed_and_the_rise_along_the_ships_up() {
        let tipped = Target {
            position: Vec3::ZERO,
            forward: Vec3::X,
            up: Vec3::Z,
        };
        let flat = eye(tipped, &params(), Vec3::ZERO);
        assert_eq!(flat, Vec3::new(-3.0, 0.0, 5.0));
        let lifted = eye(tipped, &params(), Vec3::new(0.0, 2.0, 0.0));
        assert_eq!(lifted - flat, Vec3::new(0.0, 2.0, 0.0));
    }

    #[test]
    fn the_view_looks_backwards() {
        let view = view(target(), &params(), 0.0, 0.0, Vec3::ZERO);
        // A right-handed view looks down its own -Z: the ship's -forward maps there.
        let dir = view.transform_vector3(-Vec3::X);
        assert!(dir.z < -0.99, "{dir:?}");
    }

    #[test]
    fn a_steering_lean_rolls_the_view_and_moves_neither_point() {
        let level = view(target(), &params(), 0.0, 0.0, Vec3::ZERO);
        let leaning = view(target(), &params(), 0.0, 1.0, Vec3::ZERO);
        assert_ne!(level, leaning);
        let eye_of = |m: Mat4| m.inverse().w_axis.truncate();
        assert!((eye_of(level) - eye_of(leaning)).length() < 1e-5);
    }
}
