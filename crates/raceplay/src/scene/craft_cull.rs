//! A craft the camera cannot see is not drawn.
//!
//! The hulls were drawn with no frustum at all, so a grid of twelve cost twelve
//! hulls' vertices and draw calls however many were on screen: HD's craft are a
//! large share of a frame's triangles, and on a field that has spread out most of
//! them are behind the camera or off to a side. The test is the circuit's own, the
//! frustum's sphere test, with a margin; it leaves out only a hull no pixel of
//! which is in the picture, and nothing else about the draw changes.

use super::*;

/// How much wider than the model's own bounding sphere a hull is allowed to
/// reach before it counts as out of view.
///
/// The sphere is fitted to the hull at rest. The airbrake flaps swing about their
/// hinges, a node animation can move a part, and the camera's jitter moves the
/// frustum by a pixel; the margin keeps all of those inside the bound. **Chosen,
/// not measured**: a safety factor, tight enough that it still culls a craft
/// that is a hull's length outside the picture.
const MARGIN: f32 = 1.5;

/// The cameras a frame's shared work is drawn for: the view doing it and, in a 3D frame, the
/// second eye, which reads what the first drew. A craft either camera sees gets its maps.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Onlookers {
    /// `None` sees everything.
    first: Option<Frustum>,
    second: Option<Frustum>,
}

impl Onlookers {
    /// Whether `seen` holds for one of the cameras.
    pub(super) fn any(&self, seen: impl Fn(Option<&Frustum>) -> bool) -> bool {
        seen(self.first.as_ref())
            || self
                .second
                .as_ref()
                .is_some_and(|frustum| seen(Some(frustum)))
    }
}

impl Scene {
    /// Who looks at the shared work of the frame whose view culls by `frustum`. A split's later
    /// views have cameras of their own, so its work is drawn for everything.
    pub(super) fn onlookers(&self, frustum: Option<&Frustum>) -> Onlookers {
        match frustum.filter(|_| self.layer.get() == viewports::Layer::Whole) {
            Some(first) => Onlookers {
                first: Some(*first),
                second: self.second_eye_frustum.get(),
            },
            None => Onlookers::default(),
        }
    }

    /// Whether the view being drawn is a 3D frame's first eye, which works for both.
    pub(super) fn is_first_eye(&self) -> bool {
        self.stereo_eye.get() == Some(oag_mesh::stereo::Side::Left)
    }

    /// Whether the view being drawn is a 3D frame's second eye.
    pub(super) fn is_second_eye(&self) -> bool {
        self.stereo_eye.get() == Some(oag_mesh::stereo::Side::Right)
    }
}

/// Whether craft `slot`'s hull can be seen: always with no frustum or while it shows its wreck,
/// and a slot with no hull (`bound` of `None`) counts as seen.
pub(super) fn hull_seen(
    frustum: Option<&Frustum>,
    race: &Race,
    slot: usize,
    wrecked: bool,
    bound: Option<(Vec3, f32)>,
) -> bool {
    if frustum.is_none() || wrecked {
        return true;
    }
    bound.is_none_or(|(centre, radius)| {
        hull_in_view(
            frustum,
            race.view.ship_model_matrix_of(&race.core, slot),
            centre,
            radius,
        )
    })
}

/// Whether a hull placed by `matrix`, whose model-space bounding sphere is
/// `centre` and `radius`, can touch the picture. With no frustum (the
/// `frustum_culling` setting is off) every hull is in view.
pub(super) fn hull_in_view(
    frustum: Option<&Frustum>,
    matrix: Mat4,
    centre: Vec3,
    radius: f32,
) -> bool {
    let Some(frustum) = frustum else {
        return true;
    };
    if !radius.is_finite() || radius <= 0.0 {
        return true;
    }
    let scale = matrix
        .x_axis
        .truncate()
        .length()
        .max(matrix.y_axis.truncate().length())
        .max(matrix.z_axis.truncate().length());
    frustum.intersects_sphere(matrix.transform_point3(centre), radius * scale * MARGIN)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn looking_down_negative_z() -> Frustum {
        let projection = oag_core::math::camera::perspective(1.0, 16.0 / 9.0, 0.1, 1000.0);
        Frustum::from_view_projection(projection)
    }

    #[test]
    fn a_hull_in_front_is_drawn_and_one_behind_the_camera_is_not() {
        let frustum = looking_down_negative_z();
        let place = |z: f32| Mat4::from_translation(Vec3::new(0.0, 0.0, z));
        assert!(hull_in_view(Some(&frustum), place(-30.0), Vec3::ZERO, 4.0));
        assert!(!hull_in_view(Some(&frustum), place(30.0), Vec3::ZERO, 4.0));
    }

    #[test]
    fn a_hull_beside_the_view_is_culled_and_one_straddling_its_edge_is_kept() {
        let frustum = looking_down_negative_z();
        let place = |x: f32| Mat4::from_translation(Vec3::new(x, 0.0, -30.0));
        assert!(!hull_in_view(Some(&frustum), place(200.0), Vec3::ZERO, 4.0));
        // At depth 30 the half-width is 30 * tan(0.5) * 16/9, about 29.1.
        assert!(hull_in_view(Some(&frustum), place(31.0), Vec3::ZERO, 4.0));
    }

    #[test]
    fn the_matrix_scale_widens_the_bound() {
        let frustum = looking_down_negative_z();
        let at = |scale: f32| {
            Mat4::from_translation(Vec3::new(60.0, 0.0, -30.0))
                * Mat4::from_scale(Vec3::splat(scale))
        };
        assert!(!hull_in_view(Some(&frustum), at(1.0), Vec3::ZERO, 4.0));
        assert!(hull_in_view(Some(&frustum), at(10.0), Vec3::ZERO, 4.0));
    }

    #[test]
    fn with_culling_off_every_hull_is_in_view() {
        assert!(hull_in_view(
            None,
            Mat4::from_translation(Vec3::splat(1e6)),
            Vec3::ZERO,
            4.0
        ));
    }

    #[test]
    fn a_degenerate_bound_is_never_culled() {
        let frustum = looking_down_negative_z();
        let far = Mat4::from_translation(Vec3::new(0.0, 0.0, 500.0));
        assert!(hull_in_view(Some(&frustum), far, Vec3::ZERO, 0.0));
        assert!(hull_in_view(Some(&frustum), far, Vec3::ZERO, f32::NAN));
    }
}
