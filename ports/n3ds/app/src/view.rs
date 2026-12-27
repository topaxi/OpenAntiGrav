//! The three views SELECT cycles and the drawn hull's place, as `oag_raceplay` computes them.

use oag_core::math::{Mat4, Vec3};
use oag_display::display::CameraView;
use oag_physics::ShipState;
use oag_race::chase_rig::{ChaseParams, Target};
use oag_tables::handling::{ExternalCamera, Stats};
use oag_title::look_back::LookBackRig;

use crate::{backward, chase, internal};
use n3ds_drive::lens::Lens;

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

/// The views of the team's handling file, and the one the race is flown with.
#[derive(Clone, Copy)]
pub struct Views {
    view: CameraView,
    close: ChaseParams,
    far: ChaseParams,
    cockpit: internal::InternalParams,
    rear: backward::BackwardParams,
}

impl Views {
    pub fn new(stats: &Stats, rig: LookBackRig) -> Self {
        let cockpit = stats.internal_camera;
        let rear = stats.backward_camera;
        Self {
            view: CameraView::default(),
            close: params_of(stats.external_camera_close),
            far: params_of(stats.external_camera_far),
            cockpit: internal::InternalParams {
                fov: cockpit.fov,
                headtilt: cockpit.headtilt,
                height: cockpit.height,
                length: cockpit.length,
                pitch: cockpit.pitch,
            },
            rear: backward::BackwardParams {
                fov: rear.fov,
                length: rear.length,
                pitch: rear.pitch,
                rise: rig.rise.value,
                speed_widen: rig.speed_widen.value,
                hides_hull_fx: rig.hides_hull_fx.value,
                hides_absorb: rig.hides_absorb.value,
            },
        }
    }

    /// The chase block the chase eye follows: the close view's, else the far one, as
    /// `oag_raceplay`'s `chase_block_for`.
    pub fn chase(&self) -> &ChaseParams {
        match self.view {
            CameraView::Close => &self.close,
            CameraView::Internal | CameraView::Far => &self.far,
        }
    }

    pub fn picked(&self) -> CameraView {
        self.view
    }

    pub fn pick(&mut self, view: CameraView) {
        self.view = view;
    }

    /// Whether the person's own hull is drawn.
    pub fn draws_own_ship(&self, look_back: bool) -> bool {
        !look_back && self.view.draws_own_ship()
    }

    /// The view matrix, the vertical field of view in radians (the authored one, widened
    /// with speed, then as `lens` has it, fitted to this narrower screen) and where the eye is.
    pub fn of(
        &self,
        ship: &ShipState,
        camera: &chase::Chase,
        look_back: bool,
        lens: &Lens,
    ) -> (Mat4, f32, Vec3) {
        let target = target_of(ship);
        let speed = ship.body.linear_velocity.dot(ship.body.forward());
        let inside = self.view == CameraView::Internal;
        let (authored, widen) = if look_back {
            (self.rear.fov, self.rear.speed_widen)
        } else if inside {
            (self.cockpit.fov, true)
        } else {
            (self.chase().fov, true)
        };
        let gain = if widen { SPEED_FOV_GAIN_DEG } else { 0.0 };
        let degrees = (authored + gain * speed).clamp(1.0, 179.0);
        let widened = lens.widen(degrees.to_radians());
        let half = (widened * 0.5).tan() * AUTHORED_ASPECT / (400.0 / 240.0);
        let fov = 2.0 * half.atan();
        if look_back {
            let view = backward::view(
                target,
                &self.rear,
                ship.roll_phase,
                ship.steer_lean,
                Vec3::ZERO,
            );
            return (view, fov, backward::eye(target, &self.rear, Vec3::ZERO));
        }
        if inside {
            let view = internal::view(
                target,
                &self.cockpit,
                ship.roll_phase,
                ship.camera_lean,
                0.0,
            );
            return (view, fov, internal::eye(target, &self.cockpit, 0.0));
        }
        // Only the far rig differs between the two chase cameras.
        let flown = if self.view == CameraView::Far {
            lens.chase_camera()
        } else {
            oag_display::display::ChaseCamera::OpenAntiGrav
        };
        let eye = camera.eye_with(target, self.chase(), flown);
        (camera.view_with(target, self.chase(), flown), fov, eye)
    }
}

/// Where a hull is drawn.
pub fn model(ship: &ShipState) -> Mat4 {
    let roll = oag_race::roll::display_rotation(Vec3::NEG_Z, ship.roll_phase, ship.steer_lean);
    Mat4::from_rotation_translation(ship.body.orientation * roll, ship.body.position)
        * Mat4::from_rotation_y(MODEL_YAW)
        * Mat4::from_scale(Vec3::splat(MODEL_SCALE))
}
