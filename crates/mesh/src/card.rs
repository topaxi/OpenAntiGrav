//! How a billboard slot's card is framed: the matrix its model's own camera draws with.

use oag_core::math::Mat4;

/// The matrix a card draws with, from its model's camera.
///
/// `None` when the camera is orthographic or its field of view is a curve of
/// more than one key: nothing here interpolates one, and a card that cannot be
/// framed is drawn nothing rather than framed by a guess.
#[must_use]
pub fn view_projection(camera: &oag_vex::camera::Camera, near: f32, far: f32) -> Option<Mat4> {
    let aspect = camera.aspect();
    if !(aspect.is_finite() && aspect > 0.0) {
        return None;
    }
    let tan_half = (camera.fov_degrees()?.to_radians() / 2.0).tan();
    // The original's matrix has an x scale of `1 / tan(fov / 2)` and a y scale
    // `aspect` times that; `perspective` takes the vertical field of view.
    let fov_y = 2.0 * (tan_half / aspect).atan();
    let view = Mat4::from_cols_array(&camera.to_world).inverse();
    Some(oag_core::math::camera::perspective(fov_y, aspect, near, far) * view)
}
