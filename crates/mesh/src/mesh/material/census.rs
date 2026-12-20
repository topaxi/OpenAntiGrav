//! Whether a draw's vertices carry one material: the premise of describing a surface once per
//! draw (`docs/architecture/render-interface-census.md`, "One material per draw").

use std::collections::BTreeSet;

use crate::mesh::Model;

/// A draw whose vertices carry more than one material.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixedDraw {
    /// Which list the draw is in: `"opaque"`, `"cutout"` or `"transparent"`.
    pub list: &'static str,
    /// The draw's position in that list.
    pub index: usize,
    /// How many distinct `(slot word, specular exponent, glow)` triples its vertices carry.
    pub materials: usize,
}

impl Model {
    /// Every draw whose vertices do not all share one slot word, specular exponent and glow;
    /// empty when each draw is one material.
    #[must_use]
    pub fn mixed_material_draws(&self) -> Vec<MixedDraw> {
        let lists: [(&'static str, &[crate::mesh::DrawCall]); 3] = [
            ("opaque", &self.draws),
            ("cutout", &self.alpha_tested_draws),
            ("transparent", &self.transparent_draws),
        ];
        let mut mixed = Vec::new();
        for (list, draws) in lists {
            for (index, draw) in draws.iter().enumerate() {
                let range = draw.range.start as usize..draw.range.end as usize;
                let triples: BTreeSet<(u32, u32, u32)> = self.indices[range]
                    .iter()
                    .map(|&i| {
                        let v = &self.vertices[i as usize];
                        (v.slots, v.specular_exponent.to_bits(), v.glow.to_bits())
                    })
                    .collect();
                if triples.len() > 1 {
                    mixed.push(MixedDraw {
                        list,
                        index,
                        materials: triples.len(),
                    });
                }
            }
        }
        mixed
    }
}

impl Model {
    /// A 64-bit FNV-1a digest of what the renderer reads of a built model: every vertex, the
    /// indices, each draw's range and texture, the glow-table rows and the per-material
    /// tables. Two builds with the same digest hand the GPU the same bytes.
    #[must_use]
    pub fn shader_bytes_digest(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        let mut eat = |bytes: &[u8]| {
            for &b in bytes {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        eat(bytemuck::cast_slice(&self.vertices));
        eat(bytemuck::cast_slice(&self.indices));
        for list in [
            &self.draws,
            &self.alpha_tested_draws,
            &self.transparent_draws,
        ] {
            for draw in list {
                eat(&draw.range.start.to_le_bytes());
                eat(&draw.range.end.to_le_bytes());
                eat(&draw.texture.map_or(u64::MAX, |t| t as u64).to_le_bytes());
            }
            eat(&[0xff]);
        }
        for row in &self.emissive {
            for v in row
                .tint
                .iter()
                .chain(&[row.offset, row.scale, row.rate])
                .chain(&row.program)
            {
                eat(&v.to_bits().to_le_bytes());
            }
        }
        eat(bytemuck::cast_slice(&self.material_slots));
        for v in self
            .material_specular_exponent
            .iter()
            .chain(&self.material_glow)
        {
            eat(&v.to_bits().to_le_bytes());
        }
        hash
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(slots: [u32; 2]) -> Model {
        let mut model = Model::none("two vertices");
        for word in slots {
            model.vertices.push(crate::mesh::GpuVertex {
                slots: word,
                ..bytemuck::Zeroable::zeroed()
            });
        }
        model.indices = vec![0, 1];
        model.draws.push(super::crate::mesh::DrawCall {
            range: 0..2,
            texture: None,
            bounds: crate::mesh::Bounds {
                centre: [0.0; 3],
                radius: 0.0,
            },
            moving: false,
            culled: false,
            blend: None,
            blend_state: None,
            layer: 0,
            depth_point: None,
            alpha_test_ref: None,
            writes_depth: false,
            node: None,
            chunk: None,
        });
        model
    }

    #[test]
    fn a_draw_with_two_slot_words_is_mixed() {
        assert!(model([4, 4]).mixed_material_draws().is_empty());
        let mixed = model([4, 8]).mixed_material_draws();
        assert_eq!(
            mixed,
            vec![MixedDraw {
                list: "opaque",
                index: 0,
                materials: 2
            }]
        );
    }
}
