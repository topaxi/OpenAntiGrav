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
        .enumerate()
        .map(|(index, light)| SpotEntry {
            position: light.position,
            outer: light.outer,
            inverse_range: light.inverse_range,
            // The original's per-frame pass scales only the table's first record
            // (`docs/rendering/hd-spot-lights.md`, "Colour").
            colour: match index {
                0 => std::array::from_fn(|i| light.colour[i] * set.colour_scale[i]),
                _ => light.colour,
            },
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

    /// Chenghou's authored colour under its 0.8 scale: the first record is scaled and the
    /// second is not.
    #[test]
    fn only_the_first_light_takes_the_circuits_colour_scale() {
        let light = oag_rcs::rcsmodel::SpotLight {
            position: [0.0; 3],
            proj: [[0.0; 4]; 4],
            colour: [0.85, 0.83, 0.8],
            outer: 30.0,
            inverse_range: 0.2,
            cone_angle: std::f32::consts::FRAC_PI_2,
            cookie: String::new(),
            id: 0,
        };
        let set = SpotSet {
            lights: vec![light.clone(), light],
            cookie: vec![0; spot_table::COOKIE_SIZE.pow(2)],
            colour_scale: [0.8; 3],
            specular_scale: 1.0,
        };
        let words = words(Some(&set)).expect("a table");
        // Four header words, then seven vec4s a light; the colour is the second vec4.
        let red = |k: usize| f32::from_bits(words[4 + k * 28 + 4]);
        assert_eq!([red(0), red(1)], [0.85 * 0.8, 0.85]);
    }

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
