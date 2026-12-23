//! A camera along the circuit's path, the two eyes, and what a view cannot see.

//!
//! Also compiled by the packer and the PSP viewer: each gives the `crate::math` it uses.

#[allow(unused_imports)] // a no-op where `std` has these methods itself
use crate::math::F32Ext;
use crate::math::{Mat4, Vec, Vec3, camera::look_at, vec};
use oag_console_pack::PathPoint;

/// The vertical field of view and the depth range. **Chosen**, for the picture only.
pub const FOV_Y: f32 = 1.05;
const NEAR: f32 = 1.0;
const FAR: f32 = 4000.0;
/// The top screen's width over its height.
const ASPECT: f32 = 400.0 / 240.0;

/// Pulse's authored race eye pair and the law that turns it into an offset and a shift, at
/// full `3D Power` on the default screen width: `A = a`, `B = (65 / 900) * b`. A copy of
/// `oag_raceplay::stereo::pair` (`docs/rendering/stereo.md`, "02.51's eye law").
const EYE_A: f32 = 0.1536;
const EYE_B: f32 = (65.0 / 900.0) * 0.5625;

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

/// The matrix of one eye, as rows, into the PICA200's clip space: depth -1 near and 0 far,
/// and the screen turned a quarter. `side` is +1 for the left eye and -1 for the right, and
/// `strength` is the 3D slider.
pub fn eye_rows(view: Mat4, side: f32, strength: f32) -> [[f32; 4]; 4] {
    eye_rows_at(view, side, strength, FOV_Y)
}

/// [`eye_rows`] with a vertical field of view of the caller's.
pub fn eye_rows_at(view: Mat4, side: f32, strength: f32, fov_y: f32) -> [[f32; 4]; 4] {
    eye_rows_tuned(view, side, strength, fov_y, Tune::SHIPPED)
}

/// What a test build's d-pad changes about the eye law. The two are independent: `strength`
/// is the separation of a point at infinity, `distance` only where the screen plane lies.
#[derive(Debug, Clone, Copy)]
pub struct Tune {
    pub strength: f32,
    /// The zero-parallax distance, as a multiple of the authored law's.
    pub distance: f32,
}

impl Tune {
    pub const SHIPPED: Self = Self {
        strength: 1.0,
        distance: 1.0,
    };

    /// The view depth that shows with no parallax, in world units.
    pub fn zero_plane(self, fov_y: f32) -> f32 {
        self.distance * EYE_A / (EYE_B * (fov_y * 0.5).tan() * ASPECT)
    }

    /// How far to the side an eye can stand from the centre, in world units.
    pub fn offset(self) -> f32 {
        EYE_A * self.strength * self.distance
    }
}

/// [`eye_rows_at`] under a [`Tune`].
pub fn eye_rows_tuned(
    view: Mat4,
    side: f32,
    strength: f32,
    fov_y: f32,
    tune: Tune,
) -> [[f32; 4]; 4] {
    let t = (fov_y * 0.5).tan();
    let b = side * EYE_B * strength * tune.strength;
    let a = side * EYE_A * strength * tune.strength * tune.distance;
    let view = Mat4::from_translation(Vec3::new(a, 0.0, 0.0)) * view;
    // The turned clip space's y is the screen's -x, so the eye law's shift of -e*B in clip x
    // is +e*B here.
    let projection = [
        [0.0, 1.0 / t, 0.0, 0.0],
        [-1.0 / (t * ASPECT), 0.0, -b, 0.0],
        [0.0, 0.0, NEAR / (NEAR - FAR), NEAR * FAR / (NEAR - FAR)],
        [0.0, 0.0, -1.0, 0.0],
    ];
    let columns = view.to_cols_array_2d();
    let mut rows = [[0.0; 4]; 4];
    for (row, out) in rows.iter_mut().enumerate() {
        for (column, value) in out.iter_mut().enumerate() {
            *value = (0..4)
                .map(|k| projection[row][k] * columns[column][k])
                .sum();
        }
    }
    rows
}

/// Whether a sphere may show in either eye of `view`.
pub fn sees(view: &Mat4, centre: [f32; 3], radius: f32) -> bool {
    sees_at(view, centre, radius, FOV_Y)
}

/// [`sees`] with a vertical field of view of the caller's.
pub fn sees_at(view: &Mat4, centre: [f32; 3], radius: f32, fov_y: f32) -> bool {
    let tan_y = (fov_y * 0.5).tan();
    sees_in(view, tan_y * ASPECT * (1.0 + EYE_B), tan_y, centre, radius)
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
