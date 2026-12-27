//! HD's chevron pulse: `cf_chevron_pulse`'s emask and its swept outline.
//!
//! The lit block (`15_anulpha_pass/materials/cf_chevron_pulse.rcsmaterial`, fragment block #7
//! `@0xf6d0`, `scripts/ps3-microcode.py fp-file`) samples five units, all but the atlas at the
//! diffuse coordinate `f[TC4].xy`: the albedo (unit 0), its normal map (1), the emask (2,
//! sampler `0x1202d8df`), the lightmap atlas (3, `f[TC4].zw`) and the wave (4, `0x85c9fd48`):
//!
//! ```text
//! @0x15  TEX H6, f[TC4] unit2                          e = emask
//! @0x16  MUL H7.xyz, H6.wwww, [Colour 0x02ab9f07]
//! @0x1e  MOV R2.y, [offset 0xa6f5352f]
//! @0x27  MAD R0.xy, f[TC4].xy, [k 0x220cf0e6], R2.yy   uv * k + offset
//! @0x2f  TEX H0.xyz, R0 unit4                          w = wave
//! @0x37  MUL H7.xyz, H7, H0                            e.a * Colour * w
//! @0x43  ADD H6.xyz, H4.wwww, H6                       albedo.a + e.rgb
//! @0x44  MAD H5.xyz, H2, H6, H7                        light * that + outline
//! @0x49  MAD H2.xyz, H2, H4, H5                        + specular * albedo.rgb
//! @0x4a  MAD /2 H0.xyz, fog, H2, fogColour
//! ```
//!
//! `offset` is not a constant: the material's own Edge Animation curve drives it (one channel,
//! component 0, `offset = fract(t / 3)` on Anulpha Pass), so it rides an
//! [`AnimTrack::Param`] whose row the glow-table entry names, and `mesh.wesl` lays the wave's
//! coordinate in the vertex stage, where the animation table is bound. The emask rides the
//! fifth binding and the wave the sixth, so the normal map keeps the third
//! (`super::hull_normal`). The clock is the frame context's
//! (`docs/ghidra/functions/ps3-hdfury-eu/gantry-clock.md`, "The circuit's material curves").
//!
//! **The centre lane, `cf_centre_plasma_pulse`**, is the same pulse with other inputs (fragment
//! block #7 `@0xf1e0`): the mask is the normal map's alpha (unit 1, `0xe4eeaa66`), there is no
//! `Colour`, and the surface lights its own colour, not its alpha:
//!
//! ```text
//! @0x00  TEX R2, f[TC4] unit1                          n = normal map, n.a the mask
//! @0x11  MAD R2.xy, f[TC4].xy, [k], [offset].xx        uv * k + offset
//! @0x39  MUL H0.xyz, H0, H2                            albedo.rgb * light
//! @0x3d  TEX H2.xyz, R2 unit3                          w = wave
//! @0x3e  MAD H2.xyz, R2.wwww, H2, H0                   n.a * w + that
//! ```

use crate::mesh::material::{ChevronCombine, Material, Surface};
use std::sync::Arc;

use oag_rcs::{rcsmaterial, rcsmodel};

use crate::mesh::{ANIM_TRACK_LIMIT, AnimTrack, TextureSlots, slots};

use super::curve_track::ParamCurveTrack;
use super::emissive::EMISSIVE_LIMIT;
use super::mag_wave::{EMISSIVE_SAMPLER, WAVE_SAMPLER};
use super::skin::decode_texture;
use super::{Report, Textures};

/// `Colour`: what the emask's alpha and the wave are multiplied by.
pub(super) const COLOUR: u32 = 0x02ab_9f07;
/// `k`: what the wave's coordinate is scaled by.
pub(super) const SCALE: u32 = 0x220c_f0e6;
/// `~crc32("offset")`: what is added to it, driven by the material's curve.
pub(super) const OFFSET: u32 = 0xa6f5_352f;
/// `~crc32("time")`: the magstrip family declares it and this one does not.
const TIME: u32 = 0x906b_67ba;
/// The centre lane's normal map, whose alpha is the pulse's mask.
const NORMAL_EMISS_MASK: u32 = 0xe4ee_aa66;

/// Which pulse a resolved program is, by what it declares: a mask and the wave with `offset`
/// in place of the magstrips' clock.
fn pulse_of(declared: &rcsmaterial::Declared) -> Option<ChevronCombine> {
    let sampler = |h: u32| declared.samplers.iter().any(|&(s, _)| s == h);
    let parameter = |h: u32| declared.parameters.contains(&h);
    if !sampler(WAVE_SAMPLER) || !parameter(SCALE) || !parameter(OFFSET) || parameter(TIME) {
        return None;
    }
    if sampler(EMISSIVE_SAMPLER) && parameter(COLOUR) {
        Some(ChevronCombine::Hd)
    } else if sampler(NORMAL_EMISS_MASK) {
        Some(ChevronCombine::Centre)
    } else {
        None
    }
}

/// Binds each chevron material's emask and wave and gives it a glow-table entry of mode
/// `Program::Chevron` carrying `Colour`, `k` and its offset track's row. Returns the fifth
/// and sixth binding lists (emask, wave).
#[allow(clippy::too_many_arguments)]
pub(super) fn chevron_pulse(
    model: &rcsmodel::Model,
    model_blob: &[u8],
    variants: &[Option<rcsmaterial::Variant>],
    textures: Textures<'_>,
    packed: &mut [u32],
    table: &mut Vec<Material>,
    tracks: &mut Vec<AnimTrack>,
    report: &mut Report,
) -> (TextureSlots, TextureSlots) {
    let mut emasks: TextureSlots = vec![None; model.materials.len()];
    let mut waves: TextureSlots = vec![None; model.materials.len()];
    let mut decoded: std::collections::HashMap<String, Option<Arc<crate::mesh::ModelTexture>>> =
        Default::default();
    let mut rows: std::collections::HashMap<String, usize> = Default::default();
    let mut blob: Option<Arc<[u8]>> = None;
    for (slot, material) in model.materials.iter().enumerate() {
        let Some(variant) = variants.get(slot).copied().flatten() else {
            continue;
        };
        let Some(material_blob) = textures(&format!("/{}", material.name)) else {
            continue;
        };
        let Some(declared) = rcsmaterial::Declared::parse(&material_blob, variant.fragment.offset)
        else {
            continue;
        };
        let Some(combine) = pulse_of(&declared) else {
            continue;
        };
        let centre = combine == ChevronCombine::Centre;
        let Some(word) = packed.get_mut(slot) else {
            continue;
        };
        // The chevron lights the albedo's alpha, which `skin` says with `LIT_ALPHA`, and the
        // centre lane its colour; a slot read otherwise, or one whose glow index is taken,
        // keeps its reading.
        if (*word & slots::LIT_ALPHA == 0) != centre || slots::material_index(*word) != 0 {
            super::census::claim(slot, "chevron_pulse", super::census::Outcome::NotDrawn);
            report.chevron_pulse_unread += 1;
            continue;
        }
        let path_of = |hash: u32| {
            material
                .samplers
                .iter()
                .find(|(h, p)| *h == hash && p.is_some())
                .and_then(|(_, p)| p.clone())
        };
        let mut load = |path: String| {
            decoded
                .entry(path.clone())
                .or_insert_with(|| {
                    textures(&format!("/{path}"))
                        .and_then(|bytes| decode_texture(&path, &bytes))
                        .map(Arc::new)
                })
                .clone()
        };
        let value_of = |hash: u32| material.parameters.iter().find(|p| p.hash == hash);
        let (Some(emask), Some(wave), Some(colour), Some(scale)) = (
            path_of(if centre {
                NORMAL_EMISS_MASK
            } else {
                EMISSIVE_SAMPLER
            })
            .and_then(&mut load),
            path_of(WAVE_SAMPLER).and_then(&mut load),
            if centre {
                Some([1.0; 3])
            } else {
                value_of(COLOUR).map(|c| [c.value[0], c.value[1], c.value[2]])
            },
            value_of(SCALE),
        ) else {
            super::census::claim(slot, "chevron_pulse", super::census::Outcome::NotDrawn);
            report.chevron_pulse_unread += 1;
            continue;
        };
        let row = match rows.get(&material.name) {
            Some(&row) => row,
            None if tracks.len() + 1 < ANIM_TRACK_LIMIT => {
                let blob = blob.get_or_insert_with(|| Arc::from(model_blob)).clone();
                tracks.push(AnimTrack::Param(ParamCurveTrack::of(
                    material, blob, OFFSET,
                )));
                rows.insert(material.name.clone(), tracks.len());
                tracks.len()
            }
            None => {
                super::census::claim(slot, "chevron_pulse", super::census::Outcome::NotDrawn);
                report.chevron_pulse_unread += 1;
                continue;
            }
        };
        #[allow(clippy::cast_precision_loss)]
        let curve_row = row as f32;
        let layer = Material::of(Surface::Chevron {
            colour,
            row: curve_row,
            scale: scale.value[0],
            combine,
        });
        let index = table.iter().position(|seen| *seen == layer).or_else(|| {
            (table.len() + 1 < EMISSIVE_LIMIT).then(|| {
                table.push(layer);
                table.len() - 1
            })
        });
        let Some(index) = index else {
            super::census::claim(slot, "chevron_pulse", super::census::Outcome::NotDrawn);
            report.chevron_pulse_unread += 1;
            continue;
        };
        emasks[slot] = Some(emask);
        waves[slot] = Some(wave);
        *word |= u32::try_from(index + 1).unwrap_or(0) << slots::MATERIAL_SHIFT;
        super::census::claim(slot, "chevron_pulse", super::census::Outcome::Drawn);
        report.chevron_pulse_bound += 1;
    }
    (emasks, waves)
}
