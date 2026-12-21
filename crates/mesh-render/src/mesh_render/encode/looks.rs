//! A draw's look written into its vertices: the role bits, light inputs and glow its
//! [`Material`] sets, which `mesh.wesl` and `shade.wesl` read off every vertex.

use super::slot_word;
use oag_mesh::mesh::material::Material;
use oag_mesh::mesh::{Look, Model};

/// The slot-word bits `look` sets beside a loader's own texture-routing bits.
#[must_use]
pub fn look_bits(look: &Material) -> u32 {
    slot_word::roles(look) | slot_word::lighting_roles(look)
}

/// Writes every draw's [`Model::looks`] entry into the vertices it emitted and clears the draw's
/// look, so a second call writes nothing; a per-slot model's looks go into its `material_slots`
/// words too.
pub fn lower(model: &mut Model) {
    let Model {
        vertices,
        draws,
        alpha_tested_draws,
        transparent_draws,
        looks,
        material_slots,
        stray_looks,
        indices: model_indices,
        ..
    } = model;
    for (word, look) in material_slots.iter_mut().zip(looks.iter()) {
        *word |= look_bits(look);
    }
    let lists = [draws, alpha_tested_draws, transparent_draws];
    let drawn = lists
        .into_iter()
        .flat_map(|list| list.iter_mut())
        .map(|draw| {
            // A pass that rebuilt the vertices or indices after the loader named the span
            // leaves it on other vertices: such a pass lowers first.
            debug_assert!(
                draw.look.index == 0
                    || usize::from(draw.look.index) <= looks.len()
                        && model_indices[draw.range.start as usize..draw.range.end as usize]
                            .iter()
                            .all(|i| draw.look.vertices.contains(i)),
                "a stale look: {:?} over indices {:?}",
                draw.look,
                draw.range
            );
            std::mem::take(&mut draw.look)
        });
    let taken: Vec<Look> = drawn.chain(std::mem::take(stray_looks)).collect();
    for Look {
        index,
        vertices: span,
    } in taken
    {
        let Some(look) = index.checked_sub(1).and_then(|k| looks.get(usize::from(k))) else {
            continue;
        };
        let (bits, glow) = (look_bits(look), slot_word::glow_value(look));
        let span = span.start as usize..span.end as usize;
        for vertex in vertices.get_mut(span).unwrap_or_default() {
            vertex.slots |= bits;
            vertex.glow = glow;
        }
    }
}

/// `model` with its looks written, cloned only when a draw names one.
#[must_use]
pub fn lowered(model: &Model) -> std::borrow::Cow<'_, Model> {
    if [
        &model.draws,
        &model.alpha_tested_draws,
        &model.transparent_draws,
    ]
    .iter()
    .any(|list| list.iter().any(|d| d.look.index != 0))
        || !model.stray_looks.is_empty()
    {
        let mut owned = model.clone();
        lower(&mut owned);
        std::borrow::Cow::Owned(owned)
    } else {
        std::borrow::Cow::Borrowed(model)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_mesh::mesh::material::{Glow, Lighting, Surface};
    use oag_mesh::mesh::{Bounds, DrawCall, slots};

    fn two_draws(looks: [u16; 2]) -> Model {
        let mut model = Model::none("two draws");
        model.vertices = vec![bytemuck::Zeroable::zeroed(); 4];
        model.indices = vec![0, 1, 2, 3];
        model.looks = vec![
            Material::of(Surface::Ice).glowing(Glow::Constant(0.5)),
            Material::of(Surface::Lit).lit_by(Lighting::UNLIT),
        ];
        for (start, look) in [0u32, 2].into_iter().zip(looks) {
            model.draws.push(DrawCall {
                look: Look {
                    index: look,
                    vertices: start..start + 2,
                },
                range: start..start + 2,
                texture: None,
                bounds: Bounds {
                    centre: [0.0; 3],
                    radius: 1.0,
                },
                moving: false,
                culled: false,
                blend: None,
                blend_state: None,
                depth_point: None,
                layer: 0,
                alpha_test_ref: None,
                writes_depth: false,
                node: None,
                chunk: None,
            });
        }
        model
    }

    #[test]
    fn a_look_is_written_into_the_vertices_its_draw_emitted_and_only_once() {
        let mut model = two_draws([1, 2]);
        lower(&mut model);
        assert_eq!(model.vertices[0].slots & slots::ICE, slots::ICE);
        assert_eq!(model.vertices[1].glow, 0.5);
        assert_eq!(model.vertices[2].slots & slots::EMISSIVE, slots::EMISSIVE);
        assert_eq!(model.vertices[2].slots & slots::ICE, 0);
        assert!(model.draws.iter().all(|d| d.look.index == 0));
        let once = model.vertices.clone();
        lower(&mut model);
        assert_eq!(model.vertices.len(), once.len());
        assert!(
            model
                .vertices
                .iter()
                .zip(&once)
                .all(|(a, b)| a.slots == b.slots && a.glow == b.glow)
        );
    }

    #[test]
    fn no_look_leaves_the_vertices_and_borrows() {
        let model = two_draws([0, 0]);
        assert!(matches!(lowered(&model), std::borrow::Cow::Borrowed(_)));
    }
}
