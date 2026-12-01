//! HD's `cf_plasma_glow2`, the Anulpha Pass tower's ribbons: a `time`-scrolled helix broken
//! into arcs by the picture's own alpha noise (`docs/formats/rcsmaterial.md`, "The Anulpha
//! tower's ribbons").
//!
//! ```text
//! n      = tex(u, k v).a
//! colour = tex(u, v + rate time + n).rgb + sat(4 (N.V - t)) * tint
//! ```
//!
//! `k` and `rate` come off the vertex block, `t` and `tint` off the fragment block, never typed
//! here. The entry is [`PROGRAM_PLASMA_RIBBON`]: tint `tint`, offset `k`, scale `rate`, the
//! program's second lane `t`. Its `rate` stays zero, which the Zone exemption and the water
//! family read bands of.
//!
//! Only this shader name with the fragment shape above is admitted: the vertex shape (`time`
//! added straight to a coordinate) is shared by shaders whose fragment programs are unread.

use oag_rcs::rcsmaterial::fragment::{Instruction, Program, Source};
use oag_rcs::rcsmaterial::vertex;
use oag_rcs::{rcsmaterial, rcsmodel};

use crate::mesh::{Emissive, PROGRAM_PLASMA_RIBBON, slots};

use super::emissive::EMISSIVE_LIMIT;
use super::{Report, Textures};

/// The shader admitted.
const FAMILY: &str = "cf_plasma_glow2";
/// The one sampler its program reads, twice.
const SAMPLER: u32 = 0x3bdc_0403;
/// The only parameter its fragment block declares.
const FOG: u32 = 0x3dc3_1258;
/// `~crc32("time")`.
const TIME: u32 = 0x906b_67ba;
/// The first texture coordinate's attribute hash.
const UV: u32 = 0x4272_14fc;
/// The `x4` output scale code.
const SCALE_X4: u8 = 2;
/// The `w` write mask.
const MASK_W: u8 = 8;

/// What the two blocks author.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Law {
    tint: [f32; 3],
    threshold: f32,
    noise_scale: f32,
    rate: f32,
}

/// Whether `insn` reads register `of` (full or half as written) among its operands.
fn reads(insn: &Instruction, of: &Instruction) -> bool {
    insn.operands().any(|s| {
        s == Source::Register {
            index: of.dst,
            half: of.dst_half,
        }
    })
}

/// The view term's `(threshold, tint)`, where the fragment program is the ribbons' shape: the
/// first tap's alpha added into a coordinate a second tap of the same unit samples at, then
/// `sat(4 (N.V - threshold)) * tint` added on top.
fn fragment_law(declared: &rcsmaterial::Declared, program: &Program) -> Option<(f32, [f32; 3])> {
    if declared.samplers.iter().map(|s| s.0).collect::<Vec<_>>() != [SAMPLER]
        || declared.parameters.iter().any(|&h| h != FOG)
    {
        return None;
    }
    let all = &program.instructions;
    let (first_at, first) = all
        .iter()
        .enumerate()
        .find(|(_, i)| i.is_texture() && i.mask == MASK_W)?;
    let (add_at, add) = all.iter().enumerate().skip(first_at + 1).find(|(_, i)| {
        i.name() == Some("ADD") && i.mask == MASK_W && i.dst == first.dst && reads(i, first)
    })?;
    all.iter()
        .skip(add_at + 1)
        .find(|i| i.is_texture() && i.unit == first.unit && reads(i, add))?;

    // A constant the file authors, not one a parameter patches in.
    let literal = |i: &Instruction| {
        let slot = i.const_slot?;
        let patched = declared
            .parameters
            .iter()
            .any(|&h| program.patches(h).any(|s| s == slot));
        (!patched).then_some(i.constant).flatten()
    };
    let gate = all.iter().find(|i| {
        i.name() == Some("ADD") && i.scale == SCALE_X4 && i.saturate && literal(i).is_some()
    })?;
    let threshold = -literal(gate)?[0];
    let tint = all
        .iter()
        .filter(|i| i.name() == Some("MAD") && reads(i, gate))
        .find_map(literal)?;
    Some((threshold, [tint[0], tint[1], tint[2]]))
}

/// The vertex block's `(noise_scale, rate)`: `v * k` into one lane and `v + rate * time` into
/// another of the same interpolator.
fn vertex_law(blob: &[u8], variant: rcsmaterial::Variant) -> Option<(f32, f32)> {
    let declared = rcsmaterial::Declared::parse(blob, variant.vertex.offset)?;
    let (_, register, _) = declared
        .parameter_patches
        .iter()
        .find(|(h, ..)| *h == TIME)?;
    let program = vertex::Program::of(blob, variant.vertex)?;
    let scroll = program.clock_rate(u32::from(*register).checked_sub(256)?, UV)?;
    let noise = program.literal_product(UV)?;
    (scroll.from == 1 && noise.from == 1 && scroll.texcoord == noise.texcoord)
        .then_some((noise.factor, scroll.rate))
}

fn law(blob: &[u8], variant: rcsmaterial::Variant) -> Option<Law> {
    let declared = rcsmaterial::Declared::parse(blob, variant.fragment.offset)?;
    let program = Program::parse(blob, variant.fragment.offset)?;
    let (threshold, tint) = fragment_law(&declared, &program)?;
    let (noise_scale, rate) = vertex_law(blob, variant)?;
    Some(Law {
        tint,
        threshold,
        noise_scale,
        rate,
    })
}

/// Writes each admitted `cf_plasma_glow2` slot's glow-table entry.
pub(super) fn plasma_ribbon(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    textures: Textures<'_>,
    packed: &mut [u32],
    table: &mut Vec<Emissive>,
    report: &mut Report,
) {
    for (slot, material) in model.materials.iter().enumerate() {
        if super::emissive::family(material) != FAMILY {
            continue;
        }
        let read = variants.get(slot).copied().flatten().and_then(|variant| {
            let blob = textures(&format!("/{}", material.name))?;
            law(&blob, variant)
        });
        // Any other family's glow index is kept.
        let free = |word: &u32| slots::material_index(*word) == 0 || *word & slots::ADD_SECOND != 0;
        let (Some(read), Some(word)) = (read, packed.get_mut(slot).filter(|w| free(w))) else {
            super::census::claim(slot, "plasma_ribbon", super::census::Outcome::NotDrawn);
            report.plasma_ribbon_unread += 1;
            continue;
        };
        let entry = Emissive {
            tint: read.tint,
            offset: read.noise_scale,
            scale: read.rate,
            rate: 0.0,
            program: [PROGRAM_PLASMA_RIBBON, read.threshold],
        };
        let index = table.iter().position(|e| *e == entry).or_else(|| {
            (table.len() + 1 < EMISSIVE_LIMIT).then(|| {
                table.push(entry);
                table.len() - 1
            })
        });
        let Some(index) = index else {
            super::census::claim(slot, "plasma_ribbon", super::census::Outcome::NotDrawn);
            report.plasma_ribbon_unread += 1;
            continue;
        };
        *word &= slots::ROLE_MASK & !slots::ADD_SECOND;
        *word |= u32::try_from(index + 1).unwrap_or(0) << slots::MATERIAL_SHIFT;
        super::census::claim(slot, "plasma_ribbon", super::census::Outcome::Drawn);
        report.plasma_ribbon_bound += 1;
    }
}
