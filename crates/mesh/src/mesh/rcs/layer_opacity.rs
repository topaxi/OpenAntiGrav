//! HD's `cf_fx350`, the FX-350 advert's logo layer: its opacity is `Constant1`, which the
//! material's own Edge Animation curve plays.
//!
//! The card program (`data/materials/billboards/cf_fx350.rcsmaterial`, fragment block `@0x310`,
//! `scripts/ps3-microcode.py fp-file`):
//!
//! ```text
//! @0x02  TEX H0, uv unit0
//! @0x03  MUL H0.xyz, H0, constantAmbientColour
//! @0x06  MUL H0.w, H0, Constant1          alpha = tex.a * Constant1, SrcAlpha blended
//! ```
//!
//! The record authors `Constant1` as 0; the curve's third channel drives it, 1 until 3.3 s of
//! the 4.5 s loop and 0 from 3.7 s, so the logo is gone for the end of every loop
//! (`docs/rendering/start-gantry.md`, "The FX-350 card's logo fades out"). `constantAmbientColour`
//! is `{1, 1, 1}` on the card passes (`start-gantry.md`, "every HD card is unlit"), which the
//! card draws as it is. The entry is [`PROGRAM_LAYER_OPACITY`] and its second lane names the
//! [`AnimTrack::Param`] row.
//!
//! Only this shader name is admitted, and only a material whose curve carries the `Constant1`
//! channel: `Constant1` means other things in other programs.

use std::sync::Arc;

use oag_rcs::rcsmodel;

use crate::mesh::{ANIM_TRACK_LIMIT, AnimTrack, Emissive, PROGRAM_LAYER_OPACITY, slots};

use super::Report;
use super::curve_track::ParamCurveTrack;
use super::emissive::EMISSIVE_LIMIT;

/// The shader admitted.
const FAMILY: &str = "cf_fx350";
/// `~crc32("Constant1")`, the opacity.
const OPACITY: u32 = 0x7611_a2d8;

/// Gives each admitted `cf_fx350` slot an animation row playing its `Constant1` channel and a
/// glow-table entry naming it.
pub(super) fn layer_opacity(
    model: &rcsmodel::Model,
    model_blob: &[u8],
    packed: &mut [u32],
    table: &mut Vec<Emissive>,
    tracks: &mut Vec<AnimTrack>,
    report: &mut Report,
) {
    let mut blob: Option<Arc<[u8]>> = None;
    for (slot, material) in model.materials.iter().enumerate() {
        if super::emissive::family(material) != FAMILY {
            continue;
        }
        let driven = material.curve.as_ref().is_some_and(|curve| {
            curve
                .channels()
                .iter()
                .any(|c| c.name_hash == OPACITY && c.component == 0)
        });
        // Any other family's glow index is kept.
        let word = packed
            .get_mut(slot)
            .filter(|w| slots::material_index(**w) == 0 && **w & slots::ADD_SECOND == 0);
        let bound = word.filter(|_| driven).and_then(|word| {
            (tracks.len() + 1 < ANIM_TRACK_LIMIT && table.len() + 1 < EMISSIVE_LIMIT).then(|| {
                let blob = blob.get_or_insert_with(|| Arc::from(model_blob)).clone();
                tracks.push(AnimTrack::Param(ParamCurveTrack::of(
                    material, blob, OPACITY,
                )));
                #[allow(clippy::cast_precision_loss)]
                table.push(Emissive {
                    tint: [0.0; 3],
                    offset: 0.0,
                    scale: 1.0,
                    rate: 0.0,
                    program: [PROGRAM_LAYER_OPACITY, tracks.len() as f32],
                });
                *word |= u32::try_from(table.len()).unwrap_or(0) << slots::MATERIAL_SHIFT;
            })
        });
        if bound.is_some() {
            super::census::claim(slot, "layer_opacity", super::census::Outcome::Drawn);
            report.layer_opacity_bound += 1;
        } else {
            super::census::claim(slot, "layer_opacity", super::census::Outcome::NotDrawn);
            report.layer_opacity_unread += 1;
        }
    }
}
