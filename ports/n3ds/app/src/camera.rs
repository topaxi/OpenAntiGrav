//! A camera along the circuit's path, and what a view cannot see.

//!
//! Also compiled by the packer and both PSP programs: each gives the `crate::math` it uses.

#[allow(unused_imports)] // a no-op where `std` has these methods itself
use crate::math::F32Ext;
use crate::math::{Mat4, Vec, Vec3, camera::look_at, vec};
use oag_console_pack::PathPoint;

/// The vertical field of view and the depth range. **Chosen**, for the picture only.
pub const FOV_Y: f32 = 1.05;
pub(crate) const NEAR: f32 = 1.0;
pub(crate) const FAR: f32 = 4000.0;
/// The top screen's width over its height.
pub(crate) const ASPECT: f32 = 400.0 / 240.0;

pub struct Path<'a> {
    points: &'a [PathPoint],
    /// Distance along the ring up to each point, and round to the first again.
    run: Vec<f32>,
}

impl<'a> Path<'a> {
    pub fn new(points: &'a [PathPoint]) -> Self {
        let mut run = vec![0.0];
        for i in 0..points.len() {
            let a = Vec3::from_array(points[i].position);
            let b = Vec3::from_array(points[(i + 1) % points.len()].position);
            run.push(run[i] + a.distance(b));
        }
        Self { points, run }
    }

    pub fn length(&self) -> f32 {
        *self.run.last().unwrap_or(&1.0)
    }

    fn at(&self, distance: f32) -> (Vec3, Vec3) {
        let distance = distance.rem_euclid(self.length());
        let i = self
            .run
            .partition_point(|&r| r <= distance)
            .saturating_sub(1);
        let i = i.min(self.points.len() - 1);
        let (a, b) = (&self.points[i], &self.points[(i + 1) % self.points.len()]);
        let t = (distance - self.run[i]) / (self.run[i + 1] - self.run[i]).max(1e-6);
        let mix = |x: [f32; 3], y: [f32; 3]| Vec3::from_array(x).lerp(Vec3::from_array(y), t);
        (
            mix(a.position, b.position),
            mix(a.up, b.up).normalize_or(Vec3::Y),
        )
    }

    /// The sections the disc's visibility sets let a camera `distance` along the ring see.
    pub fn visible(&self, distance: f32) -> u64 {
        let distance = distance.rem_euclid(self.length());
        let i = self
            .run
            .partition_point(|&r| r <= distance)
            .saturating_sub(1);
        self.points[i.min(self.points.len() - 1)].visible
    }

    /// Where the camera stands `distance` along the ring (behind and above the point), what
    /// it looks at, and its up.
    pub fn pose(&self, distance: f32) -> (Vec3, Vec3, Vec3) {
        let (position, up) = self.at(distance);
        let (ahead, ahead_up) = self.at(distance + 40.0);
        (position + up * 6.0, ahead + ahead_up * 3.0, up)
    }

    /// World to view at `distance`.
    pub fn view(&self, distance: f32) -> Mat4 {
        let (eye, target, up) = self.pose(distance);
        look_at(eye, target, up)
    }
}

/// Whether a sphere may show in a view of half-angle tangents `tan_x` and `tan_y`.
pub fn sees_in(view: &Mat4, tan_x: f32, tan_y: f32, centre: [f32; 3], radius: f32) -> bool {
    let c = view.transform_point3(Vec3::from_array(centre));
    let depth = -c.z;
    if depth + radius < NEAR || depth - radius > FAR {
        return false;
    }
    let outside =
        |value: f32, tan: f32| value.abs() - depth * tan > radius * (1.0 + tan * tan).sqrt();
    !outside(c.x, tan_x) && !outside(c.y, tan_y)
}
