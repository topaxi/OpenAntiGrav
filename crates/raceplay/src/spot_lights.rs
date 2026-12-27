//! The uniform block of a circuit's spot lights (`oag_mesh_render::mesh_render::spot_table`),
//! laid out once at race load: the lights do not move.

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
