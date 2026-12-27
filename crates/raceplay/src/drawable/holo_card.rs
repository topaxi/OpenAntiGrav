//! Which billboard cards are shown on a hologram (`docs/formats/rcsmaterial.md`, "The billboard
//! cards keep the hologram's own pictures").

use oag_mesh::mesh::{Model, slots};

/// Whether a draw of `model` that samples texture slot `slot` is a holographic billboard. `model`
/// is lowered (`mesh_render::encode::lower`): the draw's look is in its vertices' slot word. The
/// texture slot is no index into [`Model::looks`], which on 2048 and Omega holds each look once.
pub(super) fn shows_a_hologram(model: &Model, slot: usize) -> bool {
    model
        .draws
        .iter()
        .chain(&model.alpha_tested_draws)
        .chain(&model.transparent_draws)
        .filter(|draw| draw.texture == Some(slot))
        .filter_map(|draw| model.indices.get(draw.range.start as usize))
        .filter_map(|&first| model.vertices.get(first as usize))
        .any(|vertex| vertex.slots & slots::HOLO_BILLBOARD != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::bindless::strips;
    use oag_mesh::mesh::Look;
    use oag_mesh::mesh::material::{Material, Surface};

    /// 2048's track lists each look once, so the hologram of the sixth texture is the first look.
    #[test]
    fn a_hologram_is_found_by_its_draw_and_not_by_the_place_of_its_look() {
        const HOLOGRAM: usize = 5;
        let mut model = strips(0);
        let mut looks = Vec::new();
        let span = 4 * HOLOGRAM as u32..4 * (HOLOGRAM as u32 + 1);
        model.draws[HOLOGRAM].look =
            Look::of(&mut looks, Material::of(Surface::HoloBillboard), span);
        model.looks = looks;
        oag_mesh_render::mesh_render::encode::lower(&mut model);
        let found: Vec<usize> = (0..model.textures.len())
            .filter(|&slot| shows_a_hologram(&model, slot))
            .collect();
        assert_eq!(found, [HOLOGRAM]);
    }
}
