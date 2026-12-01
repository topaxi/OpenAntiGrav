//! HD's `nr_crowd_bustle`: the spectator sprites, shifted by a noise picture that scrolls
//! on the clock (`docs/formats/rcsmaterial.md`, "The crowd").
//!
//! ```text
//! n      = noise(uv * lodScale + rate time).g
//! sprite = avatars(uv + n noiseScale)     colour and alpha, so the cutout moves too
//! ```
//!
//! `lodScale` and `noiseScale` are the material's own parameters, `rate` a literal of its
//! vertex block.
//! The depth-only and Zone variants sample the same shifted coordinate, so the branch is on
//! for every program. The noise rides the third binding; the entry is
//! [`PROGRAM_CROWD_BUSTLE`]: offset `lodScale`, scale `rate`, the program's second lane
//! `noiseScale`.
//! Its `rate` stays zero, which the Zone exemption and the water family read bands of.
//!
//! The original's noise unit decodes sRGB (`SET_TEXTURE_ADDRESS` `0x60710101`, gamma
//! nibble 7, read live on the crowd's draws), so `n` is the decoded green.

use std::sync::Arc;

use oag_rcs::rcsmaterial::fragment::{Instruction, Program, Source};
use oag_rcs::rcsmaterial::vertex;
use oag_rcs::{rcsmaterial, rcsmodel};

use crate::mesh::{Emissive, ModelTexture, PROGRAM_CROWD_BUSTLE, TextureSlots, slots};

use super::emissive::EMISSIVE_LIMIT;
use super::skin::decode_texture;
use super::{Report, Textures};

/// The shader admitted.
const FAMILY: &str = "nr_crowd_bustle";
/// The scrolling noise (no preimage).
const NOISE: u32 = 0x0379_ee32;
/// The spectator sprites (no preimage).
const SPRITE: u32 = 0x11cb_4f74;
/// `~crc32("lodScale")`, the vertex block's noise coordinate scale.
const LOD_SCALE: u32 = 0x18a7_19bf;
/// `~crc32("noiseScale")`, the fragment block's shift strength.
const NOISE_SCALE: u32 = 0xf139_ff6d;
/// `~crc32("time")`.
const TIME: u32 = 0x906b_67ba;
/// `~crc32("DiffuseUvs")`, the attribute both coordinates start from.
const UV: u32 = 0xb67d_c4be;
/// The `y` write mask: the noise is read from green.
const MASK_Y: u8 = 2;

/// Whether `insn` reads register `of` among its operands.
fn reads(insn: &Instruction, of: &Instruction) -> bool {
    insn.operands().any(|s| {
        s == Source::Register {
            index: of.dst,
            half: of.dst_half,
        }
    })
}

/// Whether the fragment program is the crowd's: the noise's green times the strength
/// parameter, added into the coordinate the sprite is sampled at.
fn is_crowd_shape(declared: &rcsmaterial::Declared, program: &Program) -> bool {
    let unit = |hash: u32| {
        declared
            .samplers
            .iter()
            .find(|s| s.0 == hash)
            .and_then(|s| u8::try_from(s.1).ok())
    };
    let (Some(noise), Some(sprite)) = (unit(NOISE), unit(SPRITE)) else {
        return false;
    };
    let all = &program.instructions;
    let Some((tap_at, tap)) = all
        .iter()
        .enumerate()
        .find(|(_, i)| i.is_texture() && i.unit == noise && i.mask == MASK_Y)
    else {
        return false;
    };
    let Some((mul_at, mul)) = all.iter().enumerate().skip(tap_at + 1).find(|(_, i)| {
        i.name() == Some("MUL")
            && reads(i, tap)
            && i.const_slot
                .is_some_and(|slot| program.patches(NOISE_SCALE).any(|s| s == slot))
    }) else {
        return false;
    };
    all.iter()
        .enumerate()
        .skip(mul_at + 1)
        .filter(|(_, i)| i.name() == Some("ADD") && reads(i, mul))
        .any(|(add_at, add)| {
            all.iter()
                .skip(add_at + 1)
                .any(|i| i.is_texture() && i.unit == sprite && reads(i, add))
        })
}

/// The vertex block's clock rate, where it scales `uv` by `lodScale` and adds `rate * time`.
fn vertex_rate(blob: &[u8], variant: rcsmaterial::Variant) -> Option<f32> {
    let declared = rcsmaterial::Declared::parse(blob, variant.vertex.offset)?;
    let register = |hash: u32| {
        let (_, register, _) = declared
            .parameter_patches
            .iter()
            .find(|(h, ..)| *h == hash)?;
        u32::from(*register).checked_sub(256)
    };
    vertex::Program::of(blob, variant.vertex)?.scrolled_product(
        register(TIME)?,
        register(LOD_SCALE)?,
        UV,
    )
}

/// The vertex block's rate, where both blocks are the crowd's.
fn rate_of(blob: &[u8], variant: rcsmaterial::Variant) -> Option<f32> {
    let declared = rcsmaterial::Declared::parse(blob, variant.fragment.offset)?;
    let program = Program::parse(blob, variant.fragment.offset)?;
    is_crowd_shape(&declared, &program).then_some(())?;
    vertex_rate(blob, variant)
}

/// Writes each admitted crowd slot's glow-table entry and returns its noise, which rides
/// the third binding.
pub(super) fn crowd_bustle(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    textures: Textures<'_>,
    packed: &mut [u32],
    table: &mut Vec<Emissive>,
    report: &mut Report,
) -> TextureSlots {
    let mut noises: TextureSlots = vec![None; model.materials.len()];
    let mut decoded: std::collections::HashMap<String, Option<Arc<ModelTexture>>> =
        Default::default();
    for (slot, material) in model.materials.iter().enumerate() {
        if super::emissive::family(material) != FAMILY {
            continue;
        }
        let parameter = |hash: u32| {
            material
                .parameters
                .iter()
                .find(|p| p.hash == hash)
                .map(|p| p.value[0])
        };
        let rate = variants.get(slot).copied().flatten().and_then(|variant| {
            let blob = textures(&format!("/{}", material.name))?;
            rate_of(&blob, variant)
        });
        let noise = material
            .samplers
            .iter()
            .find(|(h, p)| *h == NOISE && p.is_some())
            .and_then(|(_, p)| p.clone())
            .and_then(|path| {
                decoded
                    .entry(path.clone())
                    .or_insert_with(|| {
                        textures(&format!("/{path}"))
                            .and_then(|bytes| decode_texture(&path, &bytes))
                            .map(Arc::new)
                    })
                    .clone()
            });
        // Any other family's glow index is kept.
        let free = |word: &u32| slots::material_index(*word) == 0 || *word & slots::ADD_SECOND != 0;
        let read = (rate, parameter(LOD_SCALE), parameter(NOISE_SCALE), noise);
        let ((Some(rate), Some(scale), Some(strength), Some(noise)), Some(word)) =
            (read, packed.get_mut(slot).filter(|w| free(w)))
        else {
            super::census::claim(slot, "crowd_bustle", super::census::Outcome::NotDrawn);
            report.crowd_bustle_unread += 1;
            continue;
        };
        let entry = Emissive {
            tint: [0.0; 3],
            offset: scale,
            scale: rate,
            rate: 0.0,
            program: [PROGRAM_CROWD_BUSTLE, strength],
        };
        let index = table.iter().position(|e| *e == entry).or_else(|| {
            (table.len() + 1 < EMISSIVE_LIMIT).then(|| {
                table.push(entry);
                table.len() - 1
            })
        });
        let Some(index) = index else {
            super::census::claim(slot, "crowd_bustle", super::census::Outcome::NotDrawn);
            report.crowd_bustle_unread += 1;
            continue;
        };
        noises[slot] = Some(noise);
        *word &= slots::ROLE_MASK & !slots::ADD_SECOND;
        *word |= u32::try_from(index + 1).unwrap_or(0) << slots::MATERIAL_SHIFT;
        super::census::claim(slot, "crowd_bustle", super::census::Outcome::Drawn);
        report.crowd_bustle_bound += 1;
    }
    noises
}
