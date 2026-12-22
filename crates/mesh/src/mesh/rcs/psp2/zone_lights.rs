//! The Zone hull's self-lit side cells on 2048: `dg_zonelights1.rcsmaterial`.
//!
//! The race's fragment program (`docs/ghidra/functions/vita-2048-eu-v104/zone-hull.md`, "The
//! side cells") squares each picture and adds a flash read through the second coordinate pair
//! before the light multiplies the sum, then adds the sum once more unlit:
//!
//! ```text
//! mask = dg_flasha(uv2.x + 0.4 * time, uv2.y - 0.09 * K)^2
//! blue = dg_flash3(uv2.x + 0.09 * K, uv2.y)^2
//! P    = cf_damage_lights(uv)^2 + C + mask * (blue - C)
//! out  = P * (light + 1),  alpha = Bloom
//! ```
//!
//! The blend is the lineage's `SRC_ALPHA`/`SRC_COLOUR`, so an authored `Bloom` of 3 triples the
//! cell.
//!
//! It is HD's combine ([`crate::mesh::rcs::damage_lights`]) with every picture squared on its
//! own. The blue rides the third binding ([`super::emissive_add::Plan`], which also lays the two
//! packed coordinate pairs) and the mask the fourth.
//!
//! `K` is `DamageRange`, which `Ship_SetShield` writes as the whole number of tenths of the
//! shield lost. The cells are drawn in the state of a full shield.

use std::sync::Arc;

use oag_rcs::rcsmaterial::name_hash;
use oag_rcs::rcsmodel::psp2::{self, material::Material};

use super::Report;
use super::emissive_add::{Add, Plan as AddPlan};
use crate::mesh::material::{Material as Described, Surface};
use crate::mesh::rcs::Textures;
use crate::mesh::{ModelTexture, slots};

const FILE: &str = "dg_zonelights1";
/// The scrolling mask's sampler.
const MASK: &str = "Texture1";
/// The blue's sampler.
const BLUE: &str = "Texture2";
const COLOUR: &str = "Constant2";
/// The alpha the program writes out: 3 on the disc.
const BLOOM: &str = "Bloom";
/// The mask's scroll in `u` per second, a literal of the program.
const SCROLL_RATE: f32 = 0.4;
/// `K` at a full shield.
const FULL_SHIELD_STATE: f32 = 0.0;

/// Per material, the mask it binds fourth.
#[derive(Default)]
pub(super) struct Plan {
    masks: Vec<Option<Arc<ModelTexture>>>,
    surface: Option<Surface>,
}

impl Plan {
    pub fn any(&self) -> bool {
        self.surface.is_some()
    }

    pub fn mask(&self, material: Option<usize>) -> Option<&Arc<ModelTexture>> {
        self.masks.get(material?)?.as_ref()
    }

    /// The vertex bit that selects the flash; the table entry is the add plan's.
    pub fn role(&self, material: Option<usize>) -> u32 {
        self.mask(material).map_or(0, |_| slots::MAG_WAVE)
    }

    /// The surface the draw's look takes.
    pub fn surface(&self, material: Option<usize>) -> Option<Surface> {
        self.mask(material).and(self.surface)
    }
}

/// The surface, the mask's path and the blue's, of a material that authors all three.
fn reads(material: &Material) -> Option<(Surface, &str, &str)> {
    let path = |name| material.sampler(name_hash(name)).filter(|p| !p.is_empty());
    let colour = material.param(name_hash(COLOUR))?;
    let surface = Surface::DamageLights {
        colour: [*colour.first()?, *colour.get(1)?, *colour.get(2)?],
        scroll_rate: SCROLL_RATE,
        state_scale: crate::mesh::rcs::damage_lights::STATE_STEP * FULL_SHIELD_STATE,
        alpha: Some(*material.param(name_hash(BLOOM))?.first()?),
    };
    Some((surface, path(MASK)?, path(BLUE)?))
}

/// Admits the cells of a Vita hull whose pictures decode, writing the glow-table entry into
/// `emissive` and the blue into `adds`.
pub(super) fn plan(
    decoded: &psp2::Model,
    ps4: bool,
    (adds, emissive): (&mut AddPlan, &mut Vec<Described>),
    textures: Textures<'_>,
    report: &mut Report,
) -> Plan {
    let mut out = Plan::default();
    if ps4 {
        return out;
    }
    for (index, material) in decoded.materials.iter().enumerate() {
        if !super::refraction::file_stem(material).eq_ignore_ascii_case(FILE) {
            continue;
        }
        let read = reads(material).and_then(|(surface, mask, blue)| {
            let mask = super::picture_memo::picture(mask, textures, report)?;
            let blue = super::picture_memo::picture(blue, textures, report)?;
            let entry = Described::of(surface);
            let at = emissive.iter().position(|e| *e == entry).or_else(|| {
                (emissive.len() + 1 < crate::mesh::rcs::EMISSIVE_LIMIT).then(|| {
                    emissive.push(entry);
                    emissive.len() - 1
                })
            })?;
            Some((surface, mask, blue, u32::try_from(at + 1).ok()?))
        });
        let Some((surface, mask, blue, slot)) = read else {
            crate::mesh::rcs::census::claim(
                index,
                "damage_lights",
                crate::mesh::rcs::census::Outcome::NotDrawn,
            );
            continue;
        };
        out.masks.resize(decoded.materials.len(), None);
        out.masks[index] = Some(mask);
        out.surface = Some(surface);
        adds.adds[index] = Some(Add {
            slot,
            texture: Some(blue),
            colour: None,
            alpha_gated: false,
            swapped: false,
            vertex_tint: false,
        });
        crate::mesh::rcs::census::claim(
            index,
            "damage_lights",
            crate::mesh::rcs::census::Outcome::Drawn,
        );
    }
    out
}
