//! The two eyes of the 3DS's picture: the desktop's law over Pulse's race pair, at full
//! `3D Power` on the default screen width (`docs/rendering/stereo.md`, "02.51's eye law").

use std::sync::LazyLock;

use oag_mesh::stereo::{EyePair, Strength, pair};

use crate::camera::{ASPECT, FAR, FOV_Y, NEAR, sees_in};
use crate::math::{Mat4, Vec3};

pub(crate) fn race_pair() -> EyePair {
    static PAIR: LazyLock<EyePair> = LazyLock::new(|| {
        let law = oag_pulse::TITLE
            .looks
            .stereo
            .expect("Pulse has a 3D eye law");
        pair(law.race, Strength::default())
    });
    *PAIR
}

/// The matrix of one eye, as rows, into the PICA200's clip space: depth -1 near and 0 far,
/// and the screen turned a quarter. `side` is +1 for the left eye and -1 for the right, and
/// `strength` is the 3D slider.
pub fn eye_rows(view: Mat4, side: f32, strength: f32) -> [[f32; 4]; 4] {
    eye_rows_at(view, side, strength, FOV_Y)
}

/// [`eye_rows`] with a vertical field of view of the caller's.
pub fn eye_rows_at(view: Mat4, side: f32, strength: f32, fov_y: f32) -> [[f32; 4]; 4] {
    let t = (fov_y * 0.5).tan();
    let EyePair { a, b } = race_pair();
    let (a, b) = (side * a * strength, side * b * strength);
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

/// What [`eye_rows_at`] with this `side` adds over its mono rows, as `(per_w, plain)` for
/// the shader's `eye`: the turned clip y gains `per_w * w + plain`.
pub fn eye_shift(side: f32, strength: f32, fov_y: f32) -> (f32, f32) {
    let t = (fov_y * 0.5).tan();
    let EyePair { a, b } = race_pair();
    let (a, b) = (side * a * strength, side * b * strength);
    (b, -a / (t * ASPECT))
}

/// The view depth at which both eyes see a point where the mono camera does.
pub fn screen_depth(fov_y: f32) -> f32 {
    let (per_w, plain) = eye_shift(1.0, 1.0, fov_y);
    -plain / per_w
}

/// Whether a sphere may show in either eye of `view`.
pub fn sees(view: &Mat4, centre: [f32; 3], radius: f32) -> bool {
    sees_at(view, centre, radius, FOV_Y)
}

/// [`sees`] with a vertical field of view of the caller's.
pub fn sees_at(view: &Mat4, centre: [f32; 3], radius: f32, fov_y: f32) -> bool {
    let tan_y = (fov_y * 0.5).tan();
    sees_in(
        view,
        tan_y * ASPECT * (1.0 + race_pair().b),
        tan_y,
        centre,
        radius,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red if the shared law stops answering the pair the 3DS was drawn with.
    #[test]
    fn the_race_pair_is_the_law_over_pulses() {
        let EyePair { a, b } = race_pair();
        assert!((a - 0.1536).abs() < 1e-6, "{a}");
        assert!((b - (65.0 / 900.0) * 0.5625).abs() < 1e-7, "{b}");
    }
}
