//! 2048's equaliser surface, `zonefc09_EQ_Gradient`: what the loader writes on its vertices so
//! `shade.wesl` can paint it from the stage's `EQ.*` colours and the music
//! (`docs/ghidra/functions/vita-2048-eu-v104/zone-equaliser.md`).

use oag_rcs::rcsmodel::psp2;

use super::zone_tags::ZONE_EQ_ALPHA;
use crate::mesh::material::{Lighting, slot_word};

/// Whether `material` is the equaliser's: the shader that reads `ZoneEQ_Colour_A`.. and the
/// two `ZoneVisPalette` samplers.
pub(super) fn is_surface(material: Option<&psp2::material::Material>) -> bool {
    material.is_some_and(|m| m.name.to_ascii_lowercase().contains("zonefc09_eq_gradient"))
}

/// The vertex colour and role of an equaliser vertex: the shader's own light, so none of the
/// generic ambient or sun.
pub(super) fn paint(role: u32) -> ([f32; 4], f32, u32) {
    (
        [1.0, 1.0, 1.0, ZONE_EQ_ALPHA],
        0.0,
        role | slot_word::lighting_bits(Lighting::UNLIT),
    )
}

/// The vertex's two coordinate pairs: `Uv1_Uv2`'s halves as authored, addressed as the
/// texture's own memory rows (no flip). The pair picks the bar's column and the height in it.
pub(super) fn coordinates(
    surface: bool,
    submesh: &psp2::SubMesh,
    vertex: usize,
    fallback: ([f32; 2], [f32; 2]),
) -> ([f32; 2], [f32; 2]) {
    match submesh.packed_texcoords.get(vertex) {
        Some(&[u, v, u2, v2]) if surface => ([u, v], [u2, v2]),
        _ => fallback,
    }
}
