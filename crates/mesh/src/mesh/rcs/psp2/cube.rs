//! 2048's cube field, `zonefc07_cube_animation_1`
//! (`docs/ghidra/functions/vita-2048-eu-v104/zone-paint.md`, "The cube field's colour").

use oag_rcs::rcsmodel::psp2;

use super::zone_tags::ZONE_CUBE_ALPHA;
use crate::mesh::material::{Lighting, slot_word};

/// Whether `material` is the cube field's. Only a Zone model's submeshes take this path.
pub(super) fn is_surface(material: Option<&psp2::material::Material>) -> bool {
    material.is_some_and(|m| {
        m.name
            .to_ascii_lowercase()
            .contains("zonefc07_cube_animation")
    })
}

/// The unlit role of a cube vertex, its own program.
pub(super) fn paint(role: u32) -> ([f32; 4], f32, u32) {
    (
        [0.0, 0.0, 0.0, ZONE_CUBE_ALPHA],
        0.0,
        role | slot_word::lighting_bits(Lighting::UNLIT),
    )
}

/// A cube vertex's colour: the ramp coordinate off `VertexColour1.r` in `r`, else `colour`.
pub(super) fn coordinate(
    surface: bool,
    vertex_colour: Option<&[u8; 4]>,
    colour: [f32; 4],
) -> [f32; 4] {
    match vertex_colour {
        Some(&[r, ..]) if surface => [f32::from(r) / 255.0, 0.0, 0.0, ZONE_CUBE_ALPHA],
        _ => colour,
    }
}
