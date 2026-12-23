//! The chase camera and the drawn hull's place, as `oag_raceplay` computes them.

use oag_core::math::{Mat4, Vec3};
use oag_physics::ShipState;
use oag_race::chase_rig::{ChaseParams, Target};
use oag_tables::handling::{Camera, ExternalCamera};
use oag_title::look_back::LookBackRig;

use crate::{backward, chase};

/// The two lines `oag_raceplay` widens its view by: degrees a unit of forward speed, and
/// the field of view's authored shape (`speed_widened_fov_deg`, `AUTHORED_ASPECT`).
const SPEED_FOV_GAIN_DEG: f32 = 0.075;
const AUTHORED_ASPECT: f32 = 480.0 / 272.0;
/// The drawn hull's turn and scale (`oag_raceplay`'s `drawable::model_matrix_of`).
const MODEL_YAW: f32 = std::f32::consts::PI;
const MODEL_SCALE: f32 = 0.75;

/// `oag_raceplay`'s `camera::chase_params`.
pub fn params_of(block: ExternalCamera) -> ChaseParams {
    ChaseParams {
        fov: block.fov,
        lookat_height: block.lookat_height,
        lookat_length: block.lookat_length,
        pos_height: block.pos_height,
        pos_length: -block.pos_length,
        spring_horiz: block.spring_horiz,
        spring_vert: block.spring_vert,
        craft_scale: MODEL_SCALE,
        view_sheared: false,
    }
}

pub fn target_of(ship: &ShipState) -> Target {
    Target {
        position: ship.body.position,
        forward: ship.body.forward(),
        up: ship.body.up(),
    }
}

/// The view matrix, the vertical field of view in radians (the authored one, widened with
/// speed, fitted to this narrower screen) and where the eye is.
pub fn of(
    ship: &ShipState,
    camera: &chase::Chase,
    params: &ChaseParams,
    rear: Camera,
    rig: LookBackRig,
    look_back: bool,
) -> (Mat4, f32, Vec3) {
    let target = target_of(ship);
    let speed = ship.body.linear_velocity.dot(ship.body.forward());
    let (authored, widen) = if look_back {
        (rear.fov, rig.speed_widen.value)
    } else {
        (params.fov, true)
    };
    let gain = if widen { SPEED_FOV_GAIN_DEG } else { 0.0 };
    let degrees = (authored + gain * speed).clamp(1.0, 179.0);
    let half = (degrees.to_radians() * 0.5).tan() * AUTHORED_ASPECT / (400.0 / 240.0);
    let fov = 2.0 * half.atan();
    if !look_back {
        let eye = camera.eye(target, params);
        return (camera.view(target, params), fov, eye);
    }
    let behind = backward::BackwardParams {
        fov: rear.fov,
        length: rear.length,
        pitch: rear.pitch,
        rise: rig.rise.value,
        speed_widen: rig.speed_widen.value,
        hides_hull_fx: rig.hides_hull_fx.value,
        hides_absorb: rig.hides_absorb.value,
    };
    let view = backward::view(
        target,
        &behind,
        ship.roll_phase,
        ship.steer_lean,
        Vec3::ZERO,
    );
    (view, fov, backward::eye(target, &behind, Vec3::ZERO))
}

/// Where a hull is drawn.
pub fn model(ship: &ShipState) -> Mat4 {
    let roll = oag_race::roll::display_rotation(Vec3::NEG_Z, ship.roll_phase, ship.steer_lean);
    Mat4::from_rotation_translation(ship.body.orientation * roll, ship.body.position)
        * Mat4::from_rotation_y(MODEL_YAW)
        * Mat4::from_scale(Vec3::splat(MODEL_SCALE))
}
