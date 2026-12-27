//! 2048's `tech_de_ra_rock_floor`: one picture times the material's `Colour_Mult` and the vertex's
//! `VertexColour1`, under whatever light the submesh takes.
//!
//! HD's floor term for term (`mesh::rcs::rock_blend`), so it draws on HD's row
//! (`docs/formats/2048-material-params.md`, "Tech De Ra's own programs"). The vertex's red and
//! green ride the second coordinate pair and its blue the first, which an unlightmapped
//! submesh has free. Omega's copy is another compile and is not read here.

use oag_rcs::rcsmaterial::name_hash;
use oag_rcs::rcsmodel::psp2;

use crate::mesh::material::{Material as Described, Surface};
use crate::mesh::rcs::census::{self, Outcome};
use crate::mesh::slots;

const FILE: &str = "tech_de_ra_rock_floor";

/// Per material, the vertex bits that select its glow-table entry; `0` for any other.
#[derive(Default)]
pub(super) struct Plan {
    roles: Vec<u32>,
}

impl Plan {
    pub fn role(&self, material: Option<usize>) -> u32 {
        material
            .and_then(|m| self.roles.get(m))
            .copied()
            .unwrap_or(0)
    }

    /// A floor vertex's `(lightmap, texcoord2)` pairs: `VertexColour1`'s blue, then its red and
    /// green.
    pub fn pairs(
        &self,
        material: Option<usize>,
        vertex_colour1: Option<&[u8; 4]>,
    ) -> Option<([f32; 2], [f32; 2])> {
        if self.role(material) == 0 {
            return None;
        }
        let [r, g, b, _] = vertex_colour1?.map(|c| f32::from(c) / 255.0);
        Some(([b, 0.0], [r, g]))
    }
}

/// Admits each floor whose every submesh carries `VertexColour1` and no lightmap; one that fails
/// that, or authors no `Colour_Mult`, is claimed not drawn and left to the generic reading.
pub(super) fn plan(decoded: &psp2::Model, ps4: bool, emissive: &mut Vec<Described>) -> Plan {
    let mut out = Plan::default();
    if ps4 {
        return out;
    }
    out.roles = vec![0; decoded.materials.len()];
    for (index, material) in decoded.materials.iter().enumerate() {
        if !super::vita_slots::file_is(&material.name, FILE) {
            continue;
        }
        let coloured = decoded
            .submeshes
            .iter()
            .filter(|s| s.material == Some(index))
            .all(|s| {
                s.vita_vertex_colour1.len() == s.positions.len() && s.lightmap_texcoords.is_empty()
            });
        let slot = material
            .param(name_hash("Colour_Mult"))
            .filter(|v| coloured && v.len() >= 3)
            .and_then(|v| {
                let floor = Surface::RockBlend {
                    tint: [v[0], v[1], v[2]],
                    spec_power: 0.0,
                    floor: true,
                };
                super::emissive_add::slot_of(emissive, Described::of(floor))
            });
        let outcome = match slot {
            Some(slot) => {
                out.roles[index] = slot << slots::MATERIAL_SHIFT;
                Outcome::Drawn
            }
            None => Outcome::NotDrawn,
        };
        census::claim(index, "rock_floor", outcome);
    }
    out
}
