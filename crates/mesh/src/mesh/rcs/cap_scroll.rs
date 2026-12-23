//! HD's `cf_laserrail_cap`: a glow scrolling through the cap's second UV set
//! (`docs/formats/rcsmaterial.md`, "The laser-rail caps"), and its two-pair signs, which run the
//! same surface the other way round ("The signs"): `Texture1` scrolls on the **first** pair,
//! times `VertexColour1`, over the lit `Texture2` on the second.
//!
//! ```text
//! colour = D(uv1) * light + D.a * E(uv2.x, uv2.y + rate time)
//! ```
//!
//! `rate` comes off the vertex block, never typed here. The entry is `Program::CapScroll`:
//! scale `rate`, `E` on the third binding, the second UV set in the chunk's second pair. Its
//! `rate` lane stays zero, which the Zone exemption and the water family read bands of.
//!
//! Not [`super::lightmapped_emissive`]'s `Program::LightmappedScroll`: that one scrolls a
//! coordinate built from the first UV set and admits lightmapped slots only, while the caps
//! scroll `Uv2` and ship ambient, lightmapped and vertex-lit programs.

use crate::mesh::material::{GlowWeight, Material, Surface};
use std::sync::Arc;

use oag_rcs::rcsmaterial::fragment::{Instruction, Program, Source};
use oag_rcs::rcsmaterial::{self, vertex};
use oag_rcs::rcsmodel;

use crate::mesh::{TextureSlots, slots};

use super::emissive::EMISSIVE_LIMIT;
use super::skin::decode_texture;
use super::{Report, Textures};

/// The shader admitted.
const FAMILY: &str = "cf_laserrail_cap";
/// The two-pair signs.
const SIGNS: [&str; 2] = ["cf_chenghou_sign_2uv", "sign_emissive_glow2uv"];
/// The diffuse, whose alpha gates the glow; a sign's moving picture (`Texture1`).
const DIFFUSE: u32 = 0x3bdc_0403;
/// The scrolling glow; a sign's lit picture (`Texture2`).
const GLOW: u32 = 0xa2d5_55b9;
/// `~crc32("time")`.
const TIME: u32 = 0x906b_67ba;
/// The packed attribute `(Uv1.xy, Uv2.zw)`.
const PACKED_UV: u32 = 0x1aef_e524;
/// The lane of [`PACKED_UV`] that is `Uv2.y`.
const UV2_V: usize = 3;
/// Every lane reading `.w`.
const WWWW: [u8; 4] = [3; 4];

/// The register an instruction writes, as a later instruction reads it.
fn written(insn: &Instruction) -> Source {
    Source::Register {
        index: insn.dst,
        half: insn.dst_half,
    }
}

/// Whether the fragment program ends in `D.aaaa * E + lit`, `D` and `E` the two samplers'
/// own fetches and `lit` accumulated into `D`'s register.
fn adds_the_glow_through_the_alpha(declared: &rcsmaterial::Declared, program: &Program) -> bool {
    let unit = |hash: u32| declared.samplers.iter().find(|s| s.0 == hash).map(|s| s.1);
    let (Some(diffuse), Some(glow)) = (unit(DIFFUSE), unit(GLOW)) else {
        return false;
    };
    let fetch = |unit: u32| {
        program
            .instructions
            .iter()
            .find(|i| i.is_texture() && u32::from(i.unit) == unit)
    };
    let (Some(diffuse), Some(glow)) = (fetch(diffuse), fetch(glow)) else {
        return false;
    };
    let (diffuse, glow) = (written(diffuse), written(glow));
    program.instructions.iter().any(|i| {
        i.name() == Some("MAD")
            && i.sources[0] == diffuse
            && i.swizzles[0] == WWWW
            && i.sources[1] == glow
            && i.sources[2] == diffuse
    })
}

/// The scroll rate the vertex block writes into `Uv2.y`.
fn scroll_rate(blob: &[u8], variant: rcsmaterial::Variant) -> Option<f32> {
    let declared = rcsmaterial::Declared::parse(blob, variant.vertex.offset)?;
    let (_, register, _) = declared
        .parameter_patches
        .iter()
        .find(|(h, ..)| *h == TIME)?;
    let program = vertex::Program::of(blob, variant.vertex)?;
    let scroll = program.clock_rate(u32::from(*register).checked_sub(256)?, PACKED_UV)?;
    (scroll.from == UV2_V).then_some(scroll.rate)
}

fn law(blob: &[u8], variant: rcsmaterial::Variant) -> Option<f32> {
    let declared = rcsmaterial::Declared::parse(blob, variant.fragment.offset)?;
    let program = Program::parse(blob, variant.fragment.offset)?;
    adds_the_glow_through_the_alpha(&declared, &program).then_some(())?;
    scroll_rate(blob, variant)
}

/// Binds the glow on every admitted slot's third binding and points the slot at its entry.
/// `thirds` is what earlier families bound there: a slot holding one is left alone and counted
/// unread.
pub(super) fn cap_scroll(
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
        let sign = SIGNS.iter().any(|s| *s == family);
        if family != FAMILY && !sign {
            continue;
        }
        let rate = variants.get(slot).copied().flatten().and_then(|variant| {
            let blob = textures(&format!("/{}", material.name))?;
            if sign {
                sign_law(&blob, variant)
            } else {
                law(&blob, variant)
            }
        });
        let mut decode = |hash: u32| {
            material
                .samplers
                .iter()
                .find(|(h, p)| *h == hash && p.is_some())
                .and_then(|(_, p)| p.clone())
                .and_then(|path| {
                    textures(&format!("/{path}")).and_then(|bytes| decode_texture(&path, &bytes))
                })
        };
        // A sign's moving picture is the third binding, its lit one the albedo.
        let picture = decode(if sign { DIFFUSE } else { GLOW });
        let base = if sign { decode(GLOW) } else { None };
        // The generic emissive reading adds `E` at the first UV set on the unlightmapped
        // slots (`ADD_SECOND`); this replaces it. Any other family's glow index is kept.
        let free = |word: &u32| {
            (slots::material_index(*word) == 0 || *word & slots::ADD_SECOND != 0)
                && thirds.get(slot).is_none_or(Option::is_none)
        };
        let word = packed.get_mut(slot).filter(|w| free(w));
        let entry = rate.map(|rate| {
            Material::of(Surface::CapScroll {
                rate: [0.0, rate],
                weight: if sign {
                    GlowWeight::VertexColour
                } else {
                    GlowWeight::DiffuseAlpha
                },
                tint: [1.0; 3],
            })
        });
        let index = entry.filter(|_| word.is_some()).and_then(|entry| {
            table.iter().position(|e| *e == entry).or_else(|| {
                (table.len() + 1 < EMISSIVE_LIMIT).then(|| {
                    table.push(entry);
                    table.len() - 1
                })
            })
        });
        let (Some(word), Some(picture), Some(index)) = (word, picture, index) else {
            super::census::claim(slot, "cap_scroll", super::census::Outcome::NotDrawn);
            if sign {
                report.pair_signs_unread += 1;
            } else {
                report.cap_scroll_unread += 1;
            }
            continue;
        };
        if sign {
            let Some(base) = base else {
                super::census::claim(slot, "cap_scroll", super::census::Outcome::NotDrawn);
                report.pair_signs_unread += 1;
                continue;
            };
            skins[slot] = Some(Arc::new(base));
            *word &= !(slots::ALBEDO_FROM_SECOND | slots::ALPHA_FROM_SECOND);
        }
        bound[slot] = Some(Arc::new(picture));
        *word &= slots::ROLE_MASK & !slots::ADD_SECOND;
        *word |= u32::try_from(index + 1).unwrap_or(0) << slots::MATERIAL_SHIFT;
        super::census::claim(slot, "cap_scroll", super::census::Outcome::Drawn);
        if sign {
            report.pair_signs += 1;
        } else {
            report.cap_scroll_bound += 1;
        }
    }
    bound
}

/// Whether a chunk's entry is a sign's: its pairs trade places, the lit picture on the second.
pub(super) fn is_sign(roles: u32, table: &[Material]) -> bool {
    slots::material_index(roles)
        .checked_sub(1)
        .and_then(|i| table.get(i as usize))
        .is_some_and(|e| {
            matches!(
                e.surface,
                Surface::CapScroll {
                    weight: GlowWeight::VertexColour,
                    ..
                }
            )
        })
}

/// A two-pair sign's rate, off its fragment block: the `v` of the tap, `v + time * A`.
fn sign_law(blob: &[u8], variant: rcsmaterial::Variant) -> Option<f32> {
    let declared = rcsmaterial::Declared::parse(blob, variant.fragment.offset)?;
    let samplers: Vec<u32> = declared.samplers.iter().map(|s| s.0).collect();
    if !samplers.contains(&DIFFUSE) || !samplers.contains(&GLOW) {
        return None;
    }
    Program::parse(blob, variant.fragment.offset)?.clock_scroll_v_rate(TIME)
}

/// The second UV set of a chunk whose entry is `Program::CapScroll`.
pub(super) fn is_cap(roles: u32, table: &[Material]) -> bool {
    slots::material_index(roles)
        .checked_sub(1)
        .and_then(|i| table.get(i as usize))
        .is_some_and(|e| matches!(e.surface, Surface::CapScroll { .. }))
}
