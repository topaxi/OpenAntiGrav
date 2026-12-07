//! The two cameras: an isometric view that follows the field, and a chase camera behind
//! the player's craft that rolls with it through the loop. Both are ours: the site has no
//! title's camera to read.

use oag_core::math::camera::{look_at, orthographic, perspective};
use oag_core::math::{Mat4, Vec3};

use crate::Pose;
use crate::wire;

/// The isometric view's direction: from above, 45 degrees round, 35 down.
const ISO_YAW: f32 = std::f32::consts::FRAC_PI_4;
const ISO_PITCH: f32 = 0.62;
/// The least half-height the isometric view shows, in world units.
const ISO_MIN_HALF: f32 = 700.0;
/// How much of the field's spread the view adds to its half-height.
const ISO_SPREAD: f32 = 0.75;
/// How far behind and above the craft the chase eye sits, and how far ahead it looks.
const CHASE_BACK: f32 = 34.0;
const CHASE_UP: f32 = 10.0;
const CHASE_AHEAD: f32 = 40.0;
const CHASE_FOV: f32 = 1.2;

/// A camera that eases toward its target each frame.
#[derive(Debug, Clone, Copy)]
pub struct Camera {
    centre: Vec3,
    half: f32,
    eye: Vec3,
    look: Vec3,
    up: Vec3,
    forward: Vec3,
    primed: bool,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            centre: Vec3::ZERO,
            half: 1200.0,
            eye: Vec3::ZERO,
            look: Vec3::NEG_Z,
            up: Vec3::Y,
            forward: Vec3::NEG_Z,
            primed: false,
        }
    }
}

impl Camera {
    /// The isometric view over `poses`. `ease` is the share of the way to the target
    /// moved this frame (1 snaps).
    #[must_use]
    pub fn attract(&mut self, poses: &[Pose], aspect: f32, ease: f32) -> Mat4 {
        let (centre, reach) = wire::spread(poses);
        let half = ISO_MIN_HALF.max(reach * ISO_SPREAD);
        let ease = if self.primed { ease } else { 1.0 };
        self.centre = self.centre.lerp(centre, ease);
        self.half += (half - self.half) * ease;
        self.primed = true;
        let dir = Vec3::new(
            ISO_PITCH.cos() * ISO_YAW.sin(),
            ISO_PITCH.sin(),
            ISO_PITCH.cos() * ISO_YAW.cos(),
        );
        let eye = self.centre + dir * 4000.0;
        let view = look_at(eye, self.centre, Vec3::Y);
        let h = self.half;
        let proj = orthographic(-h * aspect, h * aspect, -h, h, 10.0, 9000.0);
        self.eye = eye;
        self.look = self.centre;
        self.up = Vec3::Y;
        proj * view
    }

    /// The chase view behind `pose`: rigid in distance, eased in direction, so speed does
    /// not pull the camera back.
    #[must_use]
    pub fn chase(&mut self, pose: &Pose, aspect: f32, ease: f32) -> Mat4 {
        let ease = if self.primed { ease } else { 1.0 };
        self.forward = self
            .forward
            .lerp(pose.forward, ease)
            .normalize_or(pose.forward);
        self.up = self.up.lerp(pose.up, ease).normalize_or(pose.up);
        self.primed = true;
        self.eye = pose.position - self.forward * CHASE_BACK + self.up * CHASE_UP;
        self.look = pose.position + self.forward * CHASE_AHEAD;
        let view = look_at(self.eye, self.look, self.up);
        let proj = perspective(CHASE_FOV, aspect, 1.0, 6000.0);
        proj * view
    }

    /// Where the eye is, for the line pass's distance fade.
    #[must_use]
    pub fn eye(&self) -> Vec3 {
        self.eye
    }

    /// Forgets where it was, so the next frame snaps (a cut between the two views).
    pub fn cut(&mut self) {
        self.primed = false;
    }
}
