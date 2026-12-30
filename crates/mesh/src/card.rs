//! How a billboard slot's card is framed: the matrix its model's own camera draws with.

use oag_core::math::{Mat4, atan2, sin_cos, tan};

/// The matrix a card draws with, from its model's camera.
///
/// `None` when the camera is orthographic or its field of view is a curve of
/// more than one key: nothing here interpolates one, and a card that cannot be
/// framed is drawn nothing rather than framed by a guess.
///
/// The console converters write this matrix into a file, so it is worked out with our own
/// libm and is the same bits wherever the converter runs.
#[must_use]
pub fn view_projection(camera: &oag_vex::camera::Camera, near: f32, far: f32) -> Option<Mat4> {
    let aspect = camera.aspect();
    if !(aspect.is_finite() && aspect > 0.0) {
        return None;
    }
    let tan_half = tan(camera.fov_degrees()?.to_radians() / 2.0);
    // The original's matrix has an x scale of `1 / tan(fov / 2)` and a y scale
    // `aspect` times that; `perspective` takes the vertical field of view.
    let fov_y = 2.0 * atan2(tan_half / aspect, 1.0);
    let view = Mat4::from_cols_array(&camera.to_world).inverse();
    Some(perspective(fov_y, aspect, near, far) * view)
}

/// [`oag_core::math::camera::perspective`], which is glam's and takes its sine and cosine
/// from the platform.
fn perspective(fov_y: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let (sin, cos) = sin_cos(0.5 * fov_y);
    let h = cos / sin;
    let z_range_inv = 1.0 / (far - near);
    Mat4::from_cols_array(&[
        h / aspect,
        0.0,
        0.0,
        0.0,
        0.0,
        h,
        0.0,
        0.0,
        0.0,
        0.0,
        -far * z_range_inv,
        -1.0,
        0.0,
        0.0,
        -near * far * z_range_inv,
        0.0,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_matrix_is_glams_but_for_the_last_bits() {
        let ours = perspective(1.1, 480.0 / 272.0, 0.5, 500.0).to_cols_array();
        let theirs = oag_core::math::camera::perspective(1.1, 480.0 / 272.0, 0.5, 500.0);
        for (ours, theirs) in ours.iter().zip(theirs.to_cols_array()) {
            assert!(
                (ours - theirs).abs() <= 1e-6 * theirs.abs(),
                "{ours} {theirs}"
            );
        }
    }
}
