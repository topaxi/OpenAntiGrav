//! Where a craft's hull sits, as a model matrix: the body, the barrel roll and steering lean,
//! the model's own yaw and scale. A renderer of its own places its hull, and the effects that
//! hang on it, by the same matrix as the desktop's. What the desktop's view adds on top (hull
//! shake, network correction, wave ride, hull draw scale) is its own and is not here.

use oag_core::math::{Mat4, Quat, Vec3};
use oag_gameplay::Ship;

use crate::MODEL_YAW;

/// A craft's model matrix, which is the only correct way to place its mesh.
///
/// The barrel roll and the steering lean turn this about the craft's own nose,
/// one angle between them (`oag_race::roll::display_angle`): `FUN_08841f88`
/// composes its rotation with the rigid body's own matrix, about the
/// forward axis that matrix's own third row carries, so it is folded into
/// `body.orientation` here rather than applied as a separate factor -
/// `orientation * roll` is a local-space rotation about `-Z`
/// ([`oag_physics::ship::Body::forward`]'s own axis), and composing it there
/// keeps it independent of whatever `vmmul.q`'s unresolved operand order
/// would otherwise carry through a following scale. See `oag_race::roll`.
pub fn model_matrix_of(ship: &Ship) -> Mat4 {
    shaken_model_matrix_of(ship, Mat4::IDENTITY)
}

/// [`model_matrix_of`] with the drawn hull's shake (`crate::hull_shake`) composed in the hull's
/// own frame, after the lean and before the model's yaw and scale, where Wipeout HD's
/// `HullShake_Apply` multiplies it into the display node.
pub(crate) fn shaken_model_matrix_of(ship: &Ship, shake: Mat4) -> Mat4 {
    Mat4::from_rotation_translation(display_orientation(ship), ship.physics.body.position)
        * shake
        * Mat4::from_rotation_y(MODEL_YAW)
        * Mat4::from_scale(Vec3::splat(oag_fx::exhaust::CRAFT_ROW_SCALE))
}

/// The drawn hull's rotation: the body's orientation with the barrel roll and the
/// steering lean turned about its nose ([`model_matrix_of`] without the model-space
/// yaw and scale). Its local `+X` is the hull's right wingtip, `-Z` its nose.
pub(crate) fn display_orientation(ship: &Ship) -> Quat {
    let roll = oag_race::roll::display_rotation(
        Vec3::NEG_Z,
        ship.physics.roll_phase,
        ship.physics.steer_lean,
    );
    ship.physics.body.orientation * roll
}
