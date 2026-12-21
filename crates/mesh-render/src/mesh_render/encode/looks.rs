//! A draw's look written into its vertices: the role bits, light inputs and glow its
//! [`Material`] sets, which `mesh.wesl` and `shade.wesl` read off every vertex.

use oag_mesh::mesh::Model;
use oag_mesh::mesh::material::{Material, slot_word};

/// The slot-word bits `look` sets beside a loader's own texture-routing bits.
#[must_use]
pub fn look_bits(look: &Material) -> u32 {
    slot_word::roles(look) | slot_word::lighting_roles(look)
}

/// Writes every draw's [`Model::looks`] entry into the vertices it indexes and clears the draw's
/// `look`, so a second call writes nothing. A vertex two looks index takes the first.
pub fn lower(model: &mut Model) {
    let Model {
        vertices,
        indices,
        draws,
        alpha_tested_draws,
        transparent_draws,
        looks,
        ..
    } = model;
    let mut written: Vec<bool> = Vec::new();
    let lists = [draws, alpha_tested_draws, transparent_draws];
    for draw in lists.into_iter().flat_map(|list| list.iter_mut()) {
        let look = std::mem::take(&mut draw.look);
        let Some(look) = look.checked_sub(1).and_then(|k| looks.get(usize::from(k))) else {
            continue;
        };
        if written.is_empty() {
            written.resize(vertices.len(), false);
        }
        let (bits, glow) = (look_bits(look), slot_word::glow_value(look));
        let range = draw.range.start as usize..draw.range.end as usize;
        for &index in indices.get(range).unwrap_or_default() {
            let index = index as usize;
            let (Some(vertex), Some(done)) = (vertices.get_mut(index), written.get_mut(index))
            else {
                continue;
            };
            if !*done {
                *done = true;
                vertex.slots |= bits;
                vertex.glow = glow;
            }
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
    .any(|list| list.iter().any(|d| d.look != 0))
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
                look,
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
    fn a_look_is_written_into_its_draw_and_only_once() {
        let mut model = two_draws([1, 2]);
        lower(&mut model);
        assert_eq!(model.vertices[0].slots & slots::ICE, slots::ICE);
        assert_eq!(model.vertices[1].glow, 0.5);
        assert_eq!(model.vertices[2].slots & slots::EMISSIVE, slots::EMISSIVE);
        assert_eq!(model.vertices[2].slots & slots::ICE, 0);
        assert!(model.draws.iter().all(|d| d.look == 0));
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
