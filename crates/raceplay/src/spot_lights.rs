//! The uniform block of a circuit's spot lights (`oag_mesh_render::mesh_render::spot_table`),
//! laid out once at race load: the lights do not move. Which of them light anything is a
//! per-view question (`docs/rendering/hd-spot-lights.md`, "Which lights a draw takes").

use oag_core::math::Vec3;
use oag_core::math::frustum::Frustum;
use oag_mesh::mesh::SpotSet;
use oag_mesh_render::mesh_render::spot_table::{self, SpotEntry};

/// The block's words for `set`, or `None` for a circuit that has no spot light.
#[must_use]
pub fn words(set: Option<&SpotSet>) -> Option<Vec<u32>> {
    let set = set?;
    let lights: Vec<SpotEntry> = set
        .lights
        .iter()
        .map(|light| SpotEntry {
            position: light.position,
            outer: light.outer,
            inverse_range: light.inverse_range,
            colour: std::array::from_fn(|i| light.colour[i] * set.colour_scale[i]),
            specular_scale: set.specular_scale,
            proj: light.proj,
        })
        .collect();
    Some(spot_table::words(&lights, &set.cookie))
}

/// The sphere the original tests against the view frustum for each light: centred on the light,
/// of radius `outer / cos(cone angle / 2)`.
#[must_use]
pub fn cull_spheres(set: Option<&SpotSet>) -> Vec<(Vec3, f32)> {
    set.into_iter()
        .flat_map(|set| set.lights.iter().take(spot_table::MAX_SPOTS))
        .map(|light| {
            let radius = light.outer / (light.cone_angle * 0.5).cos();
            (Vec3::from_array(light.position), radius)
        })
        .collect()
}

/// Bit `i` set where `frustum` holds sphere `i`.
#[must_use]
pub fn visible(spheres: &[(Vec3, f32)], frustum: &Frustum) -> u32 {
    spheres
        .iter()
        .enumerate()
        .filter(|(_, (centre, radius))| frustum.intersects_sphere(*centre, *radius))
        .fold(0, |mask, (i, _)| mask | 1 << i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_core::math::Mat4;

    #[test]
    fn a_light_whose_sphere_misses_the_frustum_loses_its_bit() {
        // The identity view-projection holds x, y in [-1, 1] and z in [0, 1].
        let frustum = Frustum::from_view_projection(Mat4::IDENTITY);
        let spheres = [
            (Vec3::new(0.0, 0.0, 0.5), 0.1),
            (Vec3::new(5.0, 0.0, 0.5), 1.0),
            (Vec3::new(1.5, 0.0, 0.5), 1.0),
        ];
        assert_eq!(visible(&spheres, &frustum), 0b101);
    }
}
