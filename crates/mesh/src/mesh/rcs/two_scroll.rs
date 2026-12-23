//! HD's unlit surfaces made of two pictures, each scrolled at its own rate
//! (`docs/formats/rcsmaterial.md`, "The waterfall" and "The second hologram").
//!
//! ```text
//! cf_waterfall             colour = foam(u, v + t)          alpha = foam.a * spray.a(u, v + t R)
//! dc_hologramwithstatic2   colour = D(u + t S, v) + G(u, v + t T)
//! ```
//!
//! The foam's rate is the vertex block's own `ADD`; `R`, `S` and `T` are the material's
//! parameters. The entry is `Program::TwoScroll`: the first picture as the albedo, the second on
//! the third binding.

use std::sync::Arc;

use oag_rcs::rcsmaterial::fragment::{Instruction, Program, Source};
use oag_rcs::{rcsmaterial, rcsmodel};

use crate::mesh::material::{Material, Surface};
use crate::mesh::{TextureSlots, slots};

use super::emissive::EMISSIVE_LIMIT;
use super::{Report, Textures};

const WATERFALL: &str = "cf_waterfall";
const HOLOGRAM: &str = "dc_hologramwithstatic2";
/// The waterfall's spray, unit 0.
const SPRAY: u32 = 0xf29b_bc7c;
/// The waterfall's foam, unit 1.
const FOAM: u32 = 0x089f_a691;
/// The hologram's picture, unit 0.
const PICTURE: u32 = 0x3bdc_0403;
/// The hologram's gradient, unit 1.
const GRADIENT: u32 = 0xdba0_a35a;
/// The spray's fall rate, per second.
const SPRAY_RATE: u32 = 0x2481_ef75;
/// The hologram's two rates, `Speed` (the picture, in `u`) and the gradient's (in `v`).
const PICTURE_RATE: u32 = 0x3118_2e0d;
const GRADIENT_RATE: u32 = 0xb657_3513;
/// `~crc32("time")`.
const TIME: u32 = 0x906b_67ba;
/// The only parameter either lit fragment block declares.
const FOG: u32 = 0x3dc3_1258;

/// Whether the lit fragment block taps `a` and `b` once each, declaring only the fog, and
/// combines the two taps with `opcode` (`a`'s register first).
fn combines_the_taps(
    declared: &rcsmaterial::Declared,
    program: &Program,
    (a, b): (u32, u32),
    opcode: &str,
) -> bool {
    let unit = |hash: u32| declared.samplers.iter().find(|s| s.0 == hash).map(|s| s.1);
    let (Some(a), Some(b)) = (unit(a), unit(b)) else {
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
    let (Some(a), Some(b)) = (fetch(a), fetch(b)) else {
        return false;
    };
    taps.len() == 2
        && program
            .instructions
            .iter()
            .any(|i| i.name() == Some(opcode) && i.sources[0] == a && i.sources[1] == b)
}

/// The two pictures' sampler hashes and the entry, or `None` for a program or value unread.
fn read(
    family: &str,
    blob: &[u8],
    variant: rcsmaterial::Variant,
    material: &rcsmodel::Material,
) -> Option<((u32, u32), Surface)> {
    let fragment = rcsmaterial::Declared::parse(blob, variant.fragment.offset)?;
    let program = Program::parse(blob, variant.fragment.offset)?;
    let vertex = rcsmaterial::Declared::parse(blob, variant.vertex.offset)?;
    let value = |hash: u32| {
        material
            .parameters
            .iter()
            .find(|p| p.hash == hash)
            .map(|p| p.value[0])
    };
    let declares = |hashes: &[u32]| hashes.iter().all(|h| vertex.parameters.contains(h));
    if family == WATERFALL {
        combines_the_taps(&fragment, &program, (FOAM, SPRAY), "MUL").then_some(())?;
        declares(&[TIME, SPRAY_RATE]).then_some(())?;
        let foam = super::vertex_scroll::added_clock(blob, variant)?;
        // The added coordinate is `v`.
        (foam.from == 1).then_some(())?;
        Some((
            (FOAM, SPRAY),
            Surface::TwoScroll {
                first: [0.0, foam.rate],
                second: [0.0, value(SPRAY_RATE)?],
                sum: false,
            },
        ))
    } else {
        combines_the_taps(&fragment, &program, (PICTURE, GRADIENT), "ADD").then_some(())?;
        declares(&[TIME, PICTURE_RATE, GRADIENT_RATE]).then_some(())?;
        Some((
            (PICTURE, GRADIENT),
            Surface::TwoScroll {
                first: [value(PICTURE_RATE)?, 0.0],
                second: [0.0, value(GRADIENT_RATE)?],
                sum: true,
            },
        ))
    }
}

/// Binds both pictures on every admitted slot and points it at its entry. `thirds` is what
/// earlier families bound there: a slot holding one is left alone and counted unread.
pub(super) fn two_scroll(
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
        let family = super::emissive::family(material);
        let (claim, waterfall) = match family {
            WATERFALL => ("waterfall", true),
            HOLOGRAM => ("hologram_static2", false),
            _ => continue,
        };
        let admitted = variants.get(slot).copied().flatten().and_then(|variant| {
            let blob = textures(&format!("/{}", material.name))?;
            let ((a, b), surface) = read(family, &blob, variant, material)?;
            let first = super::cap_scroll::picture_of(material, textures, a)?;
            let second = super::cap_scroll::picture_of(material, textures, b)?;
            Some((first, second, Material::of(surface)))
        });
        let word = packed.get_mut(slot).filter(|w| {
            (slots::material_index(**w) == 0 || **w & slots::ADD_SECOND != 0)
                && thirds.get(slot).is_none_or(Option::is_none)
        });
        let index = admitted
            .as_ref()
            .filter(|_| word.is_some())
            .and_then(|(.., entry)| {
                table.iter().position(|e| e == entry).or_else(|| {
                    (table.len() + 1 < EMISSIVE_LIMIT).then(|| {
                        table.push(*entry);
                        table.len() - 1
                    })
                })
            });
        let (Some(word), Some((first, second, _)), Some(index)) = (word, admitted, index) else {
            super::census::claim(slot, claim, super::census::Outcome::NotDrawn);
            if waterfall {
                report.water_veils_unread += 1;
            } else {
                report.static_holograms2_unread += 1;
            }
            continue;
        };
        skins[slot] = Some(Arc::new(first));
        bound[slot] = Some(Arc::new(second));
        *word &= slots::ROLE_MASK
            & !(slots::ADD_SECOND | slots::ALBEDO_FROM_SECOND | slots::ALPHA_FROM_SECOND);
        *word |= u32::try_from(index + 1).unwrap_or(0) << slots::MATERIAL_SHIFT;
        super::census::claim(slot, claim, super::census::Outcome::Drawn);
        if waterfall {
            report.water_veils_bound += 1;
        } else {
            report.static_holograms2_bound += 1;
        }
    }
    bound
}
