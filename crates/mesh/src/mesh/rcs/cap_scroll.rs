//! HD's `cf_laserrail_cap`: a glow scrolling through the cap's second UV set
//! (`docs/formats/rcsmaterial.md`, "The laser-rail caps"), and its two-pair signs, which run the
//! same surface the other way round ("The signs"): `Texture1` scrolls on the **first** pair,
//! times `VertexColour1`, over the lit `Texture2` on the second. `animhexlights` ("The hex
//! lights") rides it too: `D(uv1) (tint light + glow E(uv2.x + speed time, uv2.y))`, and
//! `animlights` ("The light strips") is `D(uv1) G(uv2.x + speed time, uv2.y)`, unlit: 2048's
//! own law for it, played as its `AddKind::GradientCell` entry.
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

use crate::mesh::material::{AddKind, GlowWeight, Material, Surface};
use std::sync::Arc;

use oag_rcs::rcsmaterial::fragment::{Instruction, Program, Source};
use oag_rcs::rcsmaterial::{self, vertex};
use oag_rcs::rcsmodel;

use crate::mesh::{TextureSlots, slots};

use super::emissive::EMISSIVE_LIMIT;
use super::skin::decode_texture;
use super::{Report, Textures};

/// The shader admitted.
/// The laser-rail cap, and a lamp file that compiles its programs
/// (`docs/rendering/shader-census.md`, "One program under two file names").
const FAMILIES: [&str; 2] = ["cf_laserrail_cap", "jd_landinglights"];
/// Amphiseum's hex boards.
const HEX: &str = "animhexlights";
/// Their glow, unit 1.
const HEX_GLOW: u32 = 0xdba0_a35a;
/// Their lit diffuse's tint, glow tint and scroll speed.
const HEX_TINT: u32 = 0xef18_f362;
const HEX_GLOW_TINT: u32 = 0x7611_a2d8;
const HEX_SPEED: u32 = 0x3118_2e0d;
/// Amphiseum's light strips, whose gradient is unit 1 too.
const LIGHTS: &str = "animlights";
/// The only parameter their lit fragment block declares.
const FOG: u32 = 0x3dc3_1258;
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
        let sign = SIGNS.contains(&family);
        if family == HEX {
            let variant = variants.get(slot).copied().flatten();
            match hex_lights(
                (slot, material, variant),
                textures,
                (packed, skins, &mut bound, thirds),
                table,
            ) {
                Some(()) => {
                    super::census::claim(slot, "cap_scroll", super::census::Outcome::Drawn);
                    report.hex_lights_bound += 1;
                }
                None => {
                    super::census::claim(slot, "cap_scroll", super::census::Outcome::NotDrawn);
                    report.hex_lights_unread += 1;
                }
            }
            continue;
        }
        if family == LIGHTS {
            let variant = variants.get(slot).copied().flatten();
            match gradient_lights(
                (slot, material, variant),
                textures,
                (packed, skins, &mut bound, thirds),
                table,
            ) {
                Some(()) => {
                    super::census::claim(slot, "cap_scroll", super::census::Outcome::Drawn);
                    report.gradient_lights_bound += 1;
                }
                None => {
                    super::census::claim(slot, "cap_scroll", super::census::Outcome::NotDrawn);
                    report.gradient_lights_unread += 1;
                }
            }
            continue;
        }
        if !FAMILIES.contains(&family) && !sign {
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

/// Binds an `animhexlights` slot: its diffuse as the albedo, its glow third and its two entries.
/// `None` for a program, value or picture that did not read, or a slot another family holds.
fn hex_lights(
    (slot, material, variant): (usize, &rcsmodel::Material, Option<rcsmaterial::Variant>),
    textures: Textures<'_>,
    (packed, skins, bound, thirds): (
        &mut [u32],
        &mut TextureSlots,
        &mut TextureSlots,
        &TextureSlots,
    ),
    table: &mut Vec<Material>,
) -> Option<()> {
    let variant = variant?;
    let blob = textures(&format!("/{}", material.name))?;
    // The clock and the speed are read by the vertex block, the two tints by the fragment's.
    let vertex = rcsmaterial::Declared::parse(&blob, variant.vertex.offset)?;
    let fragment = rcsmaterial::Declared::parse(&blob, variant.fragment.offset)?;
    let samplers: Vec<u32> = fragment.samplers.iter().map(|s| s.0).collect();
    if ![TIME, HEX_SPEED]
        .iter()
        .all(|h| vertex.parameters.contains(h))
        || ![HEX_TINT, HEX_GLOW_TINT]
            .iter()
            .all(|h| fragment.parameters.contains(h))
        || ![DIFFUSE, HEX_GLOW].iter().all(|h| samplers.contains(h))
    {
        return None;
    }
    let value = |hash: u32| material.parameters.iter().find(|p| p.hash == hash);
    let (tint, glow, speed) = (value(HEX_TINT)?, value(HEX_GLOW_TINT)?, value(HEX_SPEED)?);
    let diffuse = picture_of(material, textures, DIFFUSE)?;
    let lights = picture_of(material, textures, HEX_GLOW)?;
    let word = packed.get_mut(slot).filter(|w| {
        (slots::material_index(**w) == 0 || **w & slots::ADD_SECOND != 0)
            && thirds.get(slot).is_none_or(Option::is_none)
    })?;
    let entries = [
        Material::of(Surface::HexLights {
            tint: [tint.value[0], tint.value[1], tint.value[2]],
            speed: speed.value[0],
        }),
        Material::of(Surface::HexGlow {
            tint: [glow.value[0], glow.value[1], glow.value[2]],
        }),
    ];
    let index = table
        .windows(2)
        .position(|pair| pair == entries)
        .or_else(|| {
            (table.len() + 2 < EMISSIVE_LIMIT).then(|| {
                table.extend(entries);
                table.len() - 2
            })
        })?;
    skins[slot] = Some(Arc::new(diffuse));
    bound[slot] = Some(Arc::new(lights));
    *word &= slots::ROLE_MASK
        & !(slots::ADD_SECOND | slots::ALBEDO_FROM_SECOND | slots::ALPHA_FROM_SECOND);
    *word |= u32::try_from(index + 1).unwrap_or(0) << slots::MATERIAL_SHIFT;
    Some(())
}

/// Whether the lit fragment block is the product of its two taps and the fog, nothing else.
fn multiplies_the_two_taps(declared: &rcsmaterial::Declared, program: &Program) -> bool {
    let unit = |hash: u32| declared.samplers.iter().find(|s| s.0 == hash).map(|s| s.1);
    let (Some(diffuse), Some(gradient)) = (unit(DIFFUSE), unit(HEX_GLOW)) else {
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
    let fetch = |unit: u32| taps.iter().find(|i| u32::from(i.unit) == unit).copied();
    let (Some(diffuse), Some(gradient)) = (fetch(diffuse), fetch(gradient)) else {
        return false;
    };
    let (diffuse, gradient) = (written(diffuse), written(gradient));
    taps.len() == 2
        && program
            .instructions
            .iter()
            .any(|i| i.name() == Some("MAD") && i.sources[0] == gradient && i.sources[1] == diffuse)
}

/// Binds an `animlights` slot: its picture as the albedo, its gradient third and one entry.
/// `None` for a program, value or picture that did not read, or a slot another family holds.
fn gradient_lights(
    (slot, material, variant): (usize, &rcsmodel::Material, Option<rcsmaterial::Variant>),
    textures: Textures<'_>,
    (packed, skins, bound, thirds): (
        &mut [u32],
        &mut TextureSlots,
        &mut TextureSlots,
        &TextureSlots,
    ),
    table: &mut Vec<Material>,
) -> Option<()> {
    let variant = variant?;
    let blob = textures(&format!("/{}", material.name))?;
    let vertex = rcsmaterial::Declared::parse(&blob, variant.vertex.offset)?;
    if ![TIME, HEX_SPEED]
        .iter()
        .all(|h| vertex.parameters.contains(h))
    {
        return None;
    }
    let fragment = rcsmaterial::Declared::parse(&blob, variant.fragment.offset)?;
    let program = Program::parse(&blob, variant.fragment.offset)?;
    multiplies_the_two_taps(&fragment, &program).then_some(())?;
    let speed = material.parameters.iter().find(|p| p.hash == HEX_SPEED)?;
    let diffuse = picture_of(material, textures, DIFFUSE)?;
    let gradient = picture_of(material, textures, HEX_GLOW)?;
    let word = packed.get_mut(slot).filter(|w| {
        (slots::material_index(**w) == 0 || **w & slots::ADD_SECOND != 0)
            && thirds.get(slot).is_none_or(Option::is_none)
    })?;
    let entry = Material::of(Surface::EmissiveAdd {
        kind: AddKind::GradientCell,
        tint: [1.0; 3],
        scroll: speed.value[0],
    });
    let index = table.iter().position(|e| *e == entry).or_else(|| {
        (table.len() + 1 < EMISSIVE_LIMIT).then(|| {
            table.push(entry);
            table.len() - 1
        })
    })?;
    skins[slot] = Some(Arc::new(diffuse));
    bound[slot] = Some(Arc::new(gradient));
    *word &= slots::ROLE_MASK
        & !(slots::ADD_SECOND | slots::ALBEDO_FROM_SECOND | slots::ALPHA_FROM_SECOND);
    *word |= u32::try_from(index + 1).unwrap_or(0) << slots::MATERIAL_SHIFT;
    Some(())
}

/// The decoded picture a material binds to sampler `hash`.
pub(super) fn picture_of(
    material: &rcsmodel::Material,
    textures: Textures<'_>,
    hash: u32,
) -> Option<crate::mesh::ModelTexture> {
    let path = material
        .samplers
        .iter()
        .find(|(h, _)| *h == hash)?
        .1
        .clone()?;
    textures(&format!("/{path}")).and_then(|bytes| decode_texture(&path, &bytes))
}

pub(super) fn is_sign_family(material: &rcsmodel::Material) -> bool {
    SIGNS.contains(&super::emissive::family(material))
}

/// A two-pair sign samples its lit picture at the second pair (`Uv2`) and the moving one at the
/// first (`Uv1`), the other way round from every other surface. Both geometry passes call this.
pub(super) fn route<T>(roles: u32, table: &[Material], first: T, second: T) -> (T, T) {
    if is_sign(roles, table) {
        (second, first)
    } else {
        (first, second)
    }
}

/// Whether a chunk's entry is a sign's.
fn is_sign(roles: u32, table: &[Material]) -> bool {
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
        .is_some_and(|e| {
            matches!(
                e.surface,
                Surface::CapScroll { .. }
                    | Surface::HexLights { .. }
                    | Surface::EmissiveAdd {
                        kind: AddKind::GradientCell,
                        ..
                    }
            )
        })
}
