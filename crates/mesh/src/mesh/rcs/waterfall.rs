//! HD's `cf_waterfall`: two pictures falling in `v` at different rates, unlit
//! (`docs/formats/rcsmaterial.md`, "The waterfall").
//!
//! ```text
//! colour = foam(u, v + time)
//! alpha  = foam.a(u, v + time) * spray.a(u, v + time * rate)
//! ```
//!
//! The foam's rate is the vertex block's own `ADD`, the spray's the material's parameter. The
//! entry is `Program::WaterVeil`: foam as the albedo, spray on the third binding.

use std::sync::Arc;

use oag_rcs::rcsmaterial::fragment::{Instruction, Program, Source};
use oag_rcs::{rcsmaterial, rcsmodel};

use crate::mesh::material::{Material, Surface};
use crate::mesh::{TextureSlots, slots};

use super::emissive::EMISSIVE_LIMIT;
use super::{Report, Textures};

/// The shader admitted.
const FAMILY: &str = "cf_waterfall";
/// The spray, unit 0.
const SPRAY: u32 = 0xf29b_bc7c;
/// The foam, unit 1.
const FOAM: u32 = 0x089f_a691;
/// The spray's fall rate, per second.
const SPRAY_RATE: u32 = 0x2481_ef75;
/// The only parameter the lit fragment block declares.
const FOG: u32 = 0x3dc3_1258;

/// Whether the lit fragment block taps the two pictures once each and ends by multiplying the
/// spray's alpha into the foam's.
fn multiplies_the_two_alphas(declared: &rcsmaterial::Declared, program: &Program) -> bool {
    let unit = |hash: u32| declared.samplers.iter().find(|s| s.0 == hash).map(|s| s.1);
    let (Some(spray), Some(foam)) = (unit(SPRAY), unit(FOAM)) else {
        return false;
    };
    if declared.samplers.len() != 2 || declared.parameters.iter().any(|&h| h != FOG) {
        return false;
    }
    let taps: Vec<&Instruction> = program
        .instructions
        .iter()
        .filter(|i| i.is_texture())
        .collect();
    let fetch = |unit: u32| {
        taps.iter()
            .find(|i| u32::from(i.unit) == unit)
            .map(|i| Source::Register {
                index: i.dst,
                half: i.dst_half,
            })
    };
    let (Some(spray), Some(foam)) = (fetch(spray), fetch(foam)) else {
        return false;
    };
    taps.len() == 2
        && program
            .instructions
            .iter()
            .any(|i| i.name() == Some("MUL") && i.sources[0] == foam && i.sources[1] == spray)
}

/// The two fall rates, `(foam, spray)`.
fn rates(
    blob: &[u8],
    variant: rcsmaterial::Variant,
    material: &rcsmodel::Material,
) -> Option<(f32, f32)> {
    let fragment = rcsmaterial::Declared::parse(blob, variant.fragment.offset)?;
    let program = Program::parse(blob, variant.fragment.offset)?;
    multiplies_the_two_alphas(&fragment, &program).then_some(())?;
    let vertex = rcsmaterial::Declared::parse(blob, variant.vertex.offset)?;
    if !vertex.parameters.contains(&SPRAY_RATE) {
        return None;
    }
    let foam = super::vertex_scroll::added_clock(blob, variant)?;
    let spray = material.parameters.iter().find(|p| p.hash == SPRAY_RATE)?;
    // The added coordinate is `v`.
    (foam.from == 1).then_some((foam.rate, spray.value[0]))
}

/// Binds the foam and the spray on every admitted slot and points it at its entry. `thirds` is
/// what earlier families bound there: a slot holding one is left alone and counted unread.
pub(super) fn waterfall(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    textures: Textures<'_>,
    thirds: &TextureSlots,
    (packed, skins): (&mut [u32], &mut TextureSlots),
    table: &mut Vec<Material>,
    report: &mut Report,
) -> TextureSlots {
    let mut bound: TextureSlots = vec![None; model.materials.len()];
    for (slot, material) in model.materials.iter().enumerate() {
        if super::emissive::family(material) != FAMILY {
            continue;
        }
        let entry = variants.get(slot).copied().flatten().and_then(|variant| {
            let blob = textures(&format!("/{}", material.name))?;
            let (foam_rate, spray_rate) = rates(&blob, variant, material)?;
            Some(Material::of(Surface::WaterVeil {
                foam_rate,
                spray_rate,
            }))
        });
        let foam = super::cap_scroll::picture_of(material, textures, FOAM);
        let spray = super::cap_scroll::picture_of(material, textures, SPRAY);
        let word = packed.get_mut(slot).filter(|w| {
            (slots::material_index(**w) == 0 || **w & slots::ADD_SECOND != 0)
                && thirds.get(slot).is_none_or(Option::is_none)
        });
        let index = entry.filter(|_| word.is_some()).and_then(|entry| {
            table.iter().position(|e| *e == entry).or_else(|| {
                (table.len() + 1 < EMISSIVE_LIMIT).then(|| {
                    table.push(entry);
                    table.len() - 1
                })
            })
        });
        let (Some(word), Some(foam), Some(spray), Some(index)) = (word, foam, spray, index) else {
            super::census::claim(slot, "waterfall", super::census::Outcome::NotDrawn);
            report.water_veils_unread += 1;
            continue;
        };
        skins[slot] = Some(Arc::new(foam));
        bound[slot] = Some(Arc::new(spray));
        *word &= slots::ROLE_MASK
            & !(slots::ADD_SECOND | slots::ALBEDO_FROM_SECOND | slots::ALPHA_FROM_SECOND);
        *word |= u32::try_from(index + 1).unwrap_or(0) << slots::MATERIAL_SHIFT;
        super::census::claim(slot, "waterfall", super::census::Outcome::Drawn);
        report.water_veils_bound += 1;
    }
    bound
}
