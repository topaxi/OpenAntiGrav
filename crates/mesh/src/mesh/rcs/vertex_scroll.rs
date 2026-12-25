//! HD's vertex-side texture scroll: `uv + time * rate`, off the material's own
//! authored rate parameters.
//!
//! Wipeout HD authors no keyframe block (`docs/formats/rcsmaterial.md`, "A
//! surface scrolls off an engine `time`"). Besides the fragment-side scroll of
//! an additive glow layer, a second family does it in the **vertex** program:
//! the lit block copies the texture coordinate attribute to the interpolator
//! the fragment samples with a multiply-add in between,
//!
//! ```text
//! MOV R0.w, c[207]                          ; one of the two factors
//! MAD o[TC3].x, R0.w, c[208], v[2].x        ; the other factor, then + uv
//! MAD o[TC3].y, R0.w, c[206], v[2].y
//! ```
//!
//! where, in the blocks read, one factor is the engine `time` and the other is
//! a parameter the material authors (`scripts/ps3-microcode.py vp-file`, every
//! block that declares `time`; swept in
//! `crates/render/examples/hd_anim_family_census.rs`). The fragment program
//! samples its one material texture at that interpolator and its lightmap at
//! another, so the surface scrolls and its bake does not. That is exactly
//! [`AnimTrack::Scroll`]: a rate per axis, in texture units per second.
//!
//! **Only the shapes read are admitted**, by the rate hash a block was seen to
//! use for each axis, and only on a material that names exactly one texture
//! besides the lightmap. A second material texture means a layer the vertex
//! scroll may or may not reach, which this reading did not measure, so such a
//! material draws still (`dc_hologramwithstatic2`, `cf_waterfall`).
//! `animlights` and `animhexlights` scroll the *second* UV set (`v[8]`) and
//! are not admitted.
//!
//! A second shape adds `time` straight to a coordinate, `ADD o[TC n].lane, v[k].y, time`, so the
//! rate is 1 and no parameter authors it ([`added_clock`] reads it). Several shaders share that
//! vertex shape with different fragment programs, so only `cf_startbeam_glow`, whose lit
//! fragment block is one tap of its one picture, fogged, takes a track from it
//! (`docs/formats/rcsmaterial.md`, "The start beam").

use oag_rcs::rcsmaterial::{fragment, vertex};
use oag_rcs::{rcsmaterial, rcsmodel};

use crate::mesh::{ANIM_TRACK_LIMIT, AnimTrack};

use super::{Report, Textures};

/// `~crc32("time")`.
const TIME: u32 = 0x906b_67ba;
/// The first texture coordinate's attribute hash.
const UV: u32 = 0x4272_14fc;
/// The shader admitted on the clock-added shape.
const START_BEAM: &str = "cf_startbeam_glow";
/// The one-pair sign, the same shape: `v + time * 0.2` off a literal in its vertex block
/// (`docs/formats/rcsmaterial.md`, "The signs").
const ONE_PAIR_SIGN: &str = "cf_chenghou_sign";
/// Whether the material's program is its picture times `VertexColour1` and no light: the
/// one-pair sign's `MAD R0.xyz, f[TC0], H0` (`@0x12a0`), which `colour_factor`'s `MOV`/`MUL`
/// test does not read (`docs/formats/rcsmaterial.md`, "The one-pair sign's colour").
pub(super) fn takes_vertex_colour_unlit(material: &rcsmodel::Material) -> bool {
    super::emissive::family(material) == ONE_PAIR_SIGN
}

/// The one sampler its lit program reads, once.
const BEAM_SAMPLER: u32 = 0x3bdc_0403;
/// The only parameter its lit fragment block declares.
const FOG: u32 = 0x3dc3_1258;

/// The vertex block's `ADD o[TC n].lane, v[uv].from, +/-time`, or `None`.
pub(super) fn added_clock(blob: &[u8], variant: rcsmaterial::Variant) -> Option<vertex::ClockRate> {
    let declared = rcsmaterial::Declared::parse(blob, variant.vertex.offset)?;
    let (_, register, _) = declared
        .parameter_patches
        .iter()
        .find(|(h, ..)| *h == TIME)?;
    let program = vertex::Program::of(blob, variant.vertex)?;
    program.clock_rate(u32::from(*register).checked_sub(256)?, UV)
}

/// The start beam's `(u, v)` rate: its lit fragment block is one tap of its one picture with
/// nothing but the fog parameter, and its vertex block adds `time` to `v`.
fn beam_rate(blob: &[u8], variant: rcsmaterial::Variant) -> Option<[f32; 2]> {
    let declared = rcsmaterial::Declared::parse(blob, variant.fragment.offset)?;
    let taps = fragment::Program::parse(blob, variant.fragment.offset)?
        .instructions
        .iter()
        .filter(|i| i.is_texture())
        .count();
    if declared.samplers.iter().map(|s| s.0).collect::<Vec<_>>() != [BEAM_SAMPLER]
        || declared.parameters.iter().any(|&h| h != FOG)
        || taps != 1
    {
        return None;
    }
    let clock = added_clock(blob, variant)?;
    (clock.from == 1).then_some([0.0, clock.rate])
}

/// The unnamed rate both holograms author.
const HOLOGRAM_RATE: u32 = 0x5beb_1759;

/// `dc_hologramsigns` adds `time * rate` to `u`, `dc_hologramstars` takes it from `v`: one
/// hash, two shapes, so the file name picks (`docs/rendering/shader-census.md`, "One program
/// under two file names").
fn hologram_rate(
    family: &str,
    blob: &[u8],
    variant: rcsmaterial::Variant,
    material: &rcsmodel::Material,
) -> Option<[f32; 2]> {
    let (u, v) = match family {
        "dc_hologramsigns" => (1.0, 0.0),
        "dc_hologramstars" => (0.0, -1.0),
        _ => return None,
    };
    let declared = rcsmaterial::Declared::parse(blob, variant.vertex.offset)?;
    if !declared.parameters.contains(&TIME) || !declared.parameters.contains(&HOLOGRAM_RATE) {
        return None;
    }
    let rate = material
        .parameters
        .iter()
        .find(|p| p.hash == HOLOGRAM_RATE)?
        .value[0];
    (rate.is_finite() && rate != 0.0).then_some([u * rate, v * rate])
}

/// One measured shape: the `u` and `v` rate parameter a vertex block adds
/// `time` times to the primary coordinate, either half absent.
struct Shape {
    u: Option<u32>,
    v: Option<u32>,
    /// Lower-case shader-name prefixes of the family, used where a material's
    /// own program cannot be read (see [`inherited_rate`]).
    stems: &'static [&'static str],
}

/// The shapes read, by the shader they were read on. The names are for the
/// reader; the match is on the hashes the vertex block declares.
const SHAPES: &[(&str, Shape)] = &[
    // `basic_uv_scroll`: `USpeed` and `VSpeed`.
    (
        "basic_uv_scroll",
        Shape {
            u: Some(0x1abb_e1f7),
            v: Some(0x9c2f_9359),
            stems: &["basic_uv_scroll"],
        },
    ),
    // `cf_uvanim_emssive*`: two unnamed floats, `x` and `y` in that order.
    (
        "cf_uvanim_emssive",
        Shape {
            u: Some(0x87d7_69dc),
            v: Some(0x2481_ef75),
            stems: &["cf_uvanim_emssive"],
        },
    ),
    // `hologram`: `Speed`, on `u` alone.
    (
        "hologram",
        Shape {
            u: Some(0x3118_2e0d),
            v: None,
            stems: &["hologram"],
        },
    ),
    // `emissive_bloom`, `emissive_lights` and 2048's `2048_ship_lights`: one float, `Speed_multiplier`, on `v`
    // (the ship lights' vertex program adds `time * Speed_multiplier` to the coordinate's `v`:
    // `docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md`, "The ship lights scroll").
    (
        "emissive_bloom",
        Shape {
            u: None,
            v: Some(0x6829_2521),
            stems: &["emissive_bloom", "emissive_lights", "2048_ship_lights"],
        },
    ),
    // `uv_anim_diffuse_alpha`: one unnamed float, on `u`.
    (
        "uv_anim_diffuse_alpha",
        Shape {
            u: Some(0x33d5_1367),
            v: None,
            stems: &["uv_anim_diffuse_alpha"],
        },
    ),
];

/// Replaces nothing a curve already drives: a slot with a nonzero
/// `material_anim` keeps it. Appends [`AnimTrack::Scroll`] tracks, deduplicated
/// by rate, and points each admitted slot at one.
pub(super) fn vertex_scroll(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    textures: Textures<'_>,
    material_anim: &mut [u32],
    tracks: &mut Vec<AnimTrack>,
    report: &mut Report,
) {
    let mut cache: std::collections::HashMap<String, Option<Vec<u8>>> = Default::default();
    for (slot, material) in model.materials.iter().enumerate() {
        if material_anim.get(slot).is_none_or(|&a| a != 0) {
            continue;
        }
        let Some(variant) = variants.get(slot).copied().flatten() else {
            continue;
        };
        let own_textures = material
            .samplers
            .iter()
            .filter(|&&(hash, _)| hash != rcsmaterial::LIGHTMAP_SAMPLER)
            .count();
        if own_textures != 1 {
            continue;
        }
        let blob = cache
            .entry(material.name.clone())
            .or_insert_with(|| textures(&format!("/{}", material.name)))
            .clone();
        let family = super::emissive::family(material);
        let sign = family == ONE_PAIR_SIGN;
        let beam = family == START_BEAM;
        let rate = blob.and_then(|blob| {
            if beam || sign {
                beam_rate(&blob, variant)
            } else {
                hologram_rate(family, &blob, variant, material)
                    .or_else(|| authored_rate(&blob, variant, material))
            }
        });
        let Some(rate) = rate else {
            if sign {
                super::census::claim(slot, "vertex_scroll", super::census::Outcome::NotDrawn);
                report.pair_signs_unread += 1;
            }
            if beam {
                super::census::claim(slot, "vertex_scroll", super::census::Outcome::NotDrawn);
                report.start_beams_unread += 1;
            }
            continue;
        };
        let at = tracks
            .iter()
            .position(|seen| matches!(seen, AnimTrack::Scroll(r) if *r == rate))
            .or_else(|| {
                (tracks.len() + 1 < ANIM_TRACK_LIMIT).then(|| {
                    tracks.push(AnimTrack::Scroll(rate));
                    tracks.len() - 1
                })
            });
        let Some(at) = at else { continue };
        material_anim[slot] = u32::try_from(at + 1).unwrap_or(0);
        super::census::claim(slot, "vertex_scroll", super::census::Outcome::Drawn);
        if sign {
            report.pair_signs += 1;
        } else if beam {
            report.start_beams += 1;
        } else {
            report.vertex_scrolls += 1;
        }
    }
}

/// The rate of a [`SHAPES`] block: the rate parameters the material record authors.
fn authored_rate(
    blob: &[u8],
    variant: rcsmaterial::Variant,
    material: &rcsmodel::Material,
) -> Option<[f32; 2]> {
    let declared = rcsmaterial::Declared::parse(blob, variant.vertex.offset)?;
    if !declared.parameters.contains(&TIME) {
        return None;
    }
    let shape = SHAPES.iter().map(|(_, s)| s).find(|s| {
        [s.u, s.v]
            .into_iter()
            .flatten()
            .all(|h| declared.parameters.contains(&h))
            && (s.u.is_some() || s.v.is_some())
    })?;
    let rate = |hash: Option<u32>| {
        hash.and_then(|h| material.parameters.iter().find(|p| p.hash == h))
            .map_or(0.0, |p| p.value[0])
    };
    let rate = [rate(shape.u), rate(shape.v)];
    (rate.iter().all(|r| r.is_finite()) && rate != [0.0, 0.0]).then_some(rate)
}

/// The rate a **Wipeout 2048 or Omega** material inherits from HD's vertex
/// scroll, or `None`.
///
/// **Inherited, not measured, on those two titles.** The material's shader
/// carries a name HD also ships, authors the very rate hashes HD's vertex block
/// adds `time` times to the coordinate (`oag_render`'s
/// `psp2_hd_rate_census` finds `cf_uvanim_emssive`'s `0x87d769dc`/`0x2481ef75`
/// pair on 2048 and Omega with HD's own meaning), and on 2048 the shader's
/// vertex program declares `time`. No 2048 or Omega instruction was read, so
/// the sign and the unit of `time` are HD's, carried over by name. `vertex_declares_time`
/// is `None` where the shader's programs cannot be read (Omega's are GCN):
/// the name and the hashes alone admit it there. A material that names more
/// than one texture besides its lightmap draws still, as HD's does.
pub(in crate::mesh::rcs) fn inherited_rate(
    stem: &str,
    own_textures: usize,
    vertex_declares_time: Option<bool>,
    authored: impl Fn(u32) -> Option<f32>,
) -> Option<[f32; 2]> {
    if own_textures != 1 {
        return None;
    }
    if vertex_declares_time == Some(false) {
        return None;
    }
    let stem = stem.to_ascii_lowercase();
    let shape = SHAPES.iter().map(|(_, s)| s).find(|s| {
        s.stems.iter().any(|p| stem.starts_with(p))
            && [s.u, s.v]
                .into_iter()
                .flatten()
                .all(|h| authored(h).is_some())
            && (s.u.is_some() || s.v.is_some())
    })?;
    let rate = |hash: Option<u32>| hash.and_then(&authored).unwrap_or(0.0);
    let rate = [rate(shape.u), rate(shape.v)];
    (rate.iter().all(|r| r.is_finite()) && rate != [0.0, 0.0]).then_some(rate)
}
