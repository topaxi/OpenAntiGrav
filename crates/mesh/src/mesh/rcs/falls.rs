//! HD's two lit waterfalls, `and_waterfall` (Vineta K) and `mr_waterfall` (Ubermall)
//! (`docs/formats/rcsmaterial.md`, "The two lit waterfalls").
//!
//! ```text
//! and_waterfall   A = uv + t (rU, rV)    B = uv + t (0, rB)    C = A s
//!                 rgb = tex(A) tex(B) light + tex(C).a       alpha = tex(A).a tex(B).a K
//! mr_waterfall    rgb = D(uv1 + t d) light + H(uv3 + t h).a  alpha = A(uv2 + t a).a
//! ```
//!
//! `and_waterfall` binds one picture on all three taps; its entry is `Surface::BubbleFall`.
//! `mr_waterfall` is 2048's `Surface::Waterfall` with the diffuse scrolled by an
//! `AnimTrack::Scroll` (its clock is in the fragment program).

use std::sync::Arc;

use oag_rcs::rcsmaterial::fragment::Program;
use oag_rcs::{rcsmaterial, rcsmodel};

use crate::mesh::material::{Material, Surface};
use crate::mesh::{ANIM_TRACK_LIMIT, AnimTrack, ModelTexture, TextureSlots, slots};

use super::emissive::EMISSIVE_LIMIT;
use super::{Report, Textures};

const BUBBLE_FALL: &str = "and_waterfall";
const MR_WATERFALL: &str = "mr_waterfall";
/// `~crc32("time")`.
const TIME: u32 = 0x906b_67ba;

/// `and_waterfall`'s samplers, units 0, 2 and 1.
const BUBBLE_TAPS: [u32; 3] = [0xf29b_bc7c, 0x089f_a691, 0x030f_d39b];
/// Its `u` and `v` rates, the second tap's `v` rate, the third tap's scale and the alpha gain.
const BUBBLE_U: u32 = 0x87d7_69dc;
const BUBBLE_V: u32 = 0x2481_ef75;
const BUBBLE_SECOND_V: u32 = 0x7195_0466;
const BUBBLE_SCALE: u32 = 0x191d_3100;
const BUBBLE_ALPHA: u32 = 0x1017_e83c;

/// `mr_waterfall`'s colour, alpha and highlight samplers.
const COLOUR: u32 = 0x9ee3_1012;
const ALPHA: u32 = 0x79e8_3d3a;
const HIGHLIGHT: u32 = 0xfa79_b1cd;
/// The colour's two rates, patched into the fragment program.
const COLOUR_U: u32 = 0x7d14_9b4d;
const COLOUR_V: u32 = 0xde42_1de4;
/// The alpha's and the highlight's `u` and `v` rates, in the vertex program.
const ALPHA_U: u32 = 0x1e60_d8ff;
const ALPHA_V: u32 = 0xb1c9_9535;
const HIGHLIGHT_U: u32 = 0x9422_a805;
const HIGHLIGHT_V: u32 = 0x3b8b_e5cf;

/// `mr_waterfall`'s coordinate attributes that no name is known for: the alpha's pair and the
/// highlight's (`Uv3`, packed with `Uv1`).
const ALPHA_UV: u32 = 0x3218_e073;
const HIGHLIGHT_UV: u32 = 0xac7c_75d0;

/// Whether the lit fragment block declares exactly `samplers` and taps each once, and both
/// blocks declare the parameters named.
fn declares(
    blob: &[u8],
    variant: rcsmaterial::Variant,
    samplers: &[u32],
    fragment_parameters: &[u32],
    vertex_parameters: &[u32],
) -> Option<()> {
    let fragment = rcsmaterial::Declared::parse(blob, variant.fragment.offset)?;
    let vertex = rcsmaterial::Declared::parse(blob, variant.vertex.offset)?;
    let taps = Program::parse(blob, variant.fragment.offset)?
        .instructions
        .iter()
        .filter(|i| i.is_texture())
        .count();
    let has = |declared: &[u32], wanted: &[u32]| wanted.iter().all(|h| declared.contains(h));
    (fragment.samplers.len() == samplers.len()
        && samplers
            .iter()
            .all(|h| fragment.samplers.iter().any(|s| s.0 == *h))
        && taps == samplers.len()
        && has(&fragment.parameters, fragment_parameters)
        && has(&vertex.parameters, vertex_parameters))
    .then_some(())
}

/// What one admitted slot binds.
struct Fall {
    picture: ModelTexture,
    third: Option<ModelTexture>,
    fourth: Option<ModelTexture>,
    entry: Material,
    /// The diffuse's scroll, where the entry does not carry it.
    scroll: Option<[f32; 2]>,
}

fn read(
    family: &str,
    blob: &[u8],
    variant: rcsmaterial::Variant,
    material: &rcsmodel::Material,
    textures: Textures<'_>,
) -> Option<Fall> {
    let value = |hash: u32| {
        material
            .parameters
            .iter()
            .find(|p| p.hash == hash)
            .map(|p| p.value[0])
            .filter(|v| v.is_finite())
    };
    let mut picture = |hash: u32| super::cap_scroll::picture_of(material, textures, hash);
    if family == BUBBLE_FALL {
        declares(
            blob,
            variant,
            &BUBBLE_TAPS,
            &[BUBBLE_ALPHA],
            &[TIME, BUBBLE_U, BUBBLE_V, BUBBLE_SECOND_V, BUBBLE_SCALE],
        )?;
        let path = |hash: u32| material.samplers.iter().find(|s| s.0 == hash)?.1.as_ref();
        let first = path(BUBBLE_TAPS[0])?;
        BUBBLE_TAPS
            .iter()
            .all(|&h| path(h) == Some(first))
            .then_some(())?;
        Some(Fall {
            picture: picture(BUBBLE_TAPS[0])?,
            third: None,
            fourth: None,
            entry: Material::of(Surface::BubbleFall {
                rate: [value(BUBBLE_U)?, value(BUBBLE_V)?],
                second_rate: value(BUBBLE_SECOND_V)?,
                scale: value(BUBBLE_SCALE)?,
                gain: value(BUBBLE_ALPHA)?,
            }),
            scroll: None,
        })
    } else {
        declares(
            blob,
            variant,
            &[COLOUR, ALPHA, HIGHLIGHT],
            &[TIME, COLOUR_U, COLOUR_V],
            &[TIME, ALPHA_U, ALPHA_V, HIGHLIGHT_U, HIGHLIGHT_V],
        )?;
        Some(Fall {
            picture: picture(COLOUR)?,
            third: Some(picture(HIGHLIGHT)?),
            fourth: Some(picture(ALPHA)?),
            entry: Material::of(Surface::Waterfall {
                emissive: [value(HIGHLIGHT_U)?, value(HIGHLIGHT_V)?],
                alpha: [value(ALPHA_U)?, value(ALPHA_V)?],
            }),
            scroll: Some([value(COLOUR_U)?, value(COLOUR_V)?]),
        })
    }
}

/// The third and fourth bindings the falls fill.
#[derive(Default)]
pub(super) struct Bound {
    pub third: TextureSlots,
    pub fourth: TextureSlots,
}

/// The loader's state the falls read and add to.
pub(super) struct Slots<'a> {
    pub thirds: &'a TextureSlots,
    pub fourths: &'a TextureSlots,
    pub packed: &'a mut [u32],
    pub skins: &'a mut TextureSlots,
    pub table: &'a mut Vec<Material>,
    pub material_anim: &'a mut [u32],
    pub tracks: &'a mut Vec<AnimTrack>,
}

/// Binds every admitted slot's pictures and points it at its entry. A slot an earlier family
/// claimed (an entry, a third or a fourth picture, an anim track) is left alone and counted
/// unread.
pub(super) fn falls(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    textures: Textures<'_>,
    slots_of: Slots<'_>,
    report: &mut Report,
) -> Bound {
    let Slots {
        thirds,
        fourths,
        packed,
        skins,
        table,
        material_anim,
        tracks,
    } = slots_of;
    let mut bound = Bound {
        third: vec![None; model.materials.len()],
        fourth: vec![None; model.materials.len()],
    };
    for (slot, material) in model.materials.iter().enumerate() {
        let family = super::emissive::family(material);
        if family != BUBBLE_FALL && family != MR_WATERFALL {
            continue;
        }
        let claim = "fall";
        let admitted = variants.get(slot).copied().flatten().and_then(|variant| {
            let blob = textures(&format!("/{}", material.name))?;
            read(family, &blob, variant, material, textures)
        });
        let free = packed.get(slot).is_some_and(|w| {
            (slots::material_index(*w) == 0 || *w & slots::ADD_SECOND != 0)
                && thirds.get(slot).is_none_or(Option::is_none)
                && fourths.get(slot).is_none_or(Option::is_none)
                && material_anim.get(slot).is_some_and(|&a| a == 0)
        });
        let placed = admitted.filter(|_| free).and_then(|fall| {
            let track = match fall.scroll {
                Some(rate) if rate != [0.0, 0.0] => Some(
                    tracks
                        .iter()
                        .position(|seen| matches!(seen, AnimTrack::Scroll(r) if *r == rate))
                        .or_else(|| {
                            (tracks.len() + 1 < ANIM_TRACK_LIMIT).then(|| {
                                tracks.push(AnimTrack::Scroll(rate));
                                tracks.len() - 1
                            })
                        })?,
                ),
                _ => None,
            };
            let index = table.iter().position(|e| *e == fall.entry).or_else(|| {
                (table.len() + 1 < EMISSIVE_LIMIT).then(|| {
                    table.push(fall.entry);
                    table.len() - 1
                })
            })?;
            Some((fall, index, track))
        });
        let Some((fall, index, track)) = placed else {
            super::census::claim(slot, claim, super::census::Outcome::NotDrawn);
            report.falls_unread += 1;
            continue;
        };
        skins[slot] = Some(Arc::new(fall.picture));
        bound.third[slot] = fall.third.map(Arc::new);
        bound.fourth[slot] = fall.fourth.map(Arc::new);
        if let Some(track) = track {
            material_anim[slot] = u32::try_from(track + 1).unwrap_or(0);
        }
        let word = &mut packed[slot];
        *word &= slots::ROLE_MASK
            & !(slots::ADD_SECOND | slots::ALBEDO_FROM_SECOND | slots::ALPHA_FROM_SECOND);
        *word |= u32::try_from(index + 1).unwrap_or(0) << slots::MATERIAL_SHIFT;
        super::census::claim(slot, claim, super::census::Outcome::Drawn);
        report.falls_bound += 1;
    }
    bound
}

type Pairs = Option<Vec<[f32; 2]>>;

/// The `lightmap_texcoord` and `texcoord2` pairs of a submesh, with `mr_waterfall`'s alpha and
/// highlight pairs laid over them. Every other surface passes through unchanged.
pub(super) fn route(
    roles: u32,
    table: &[Material],
    (mesh, model_blob, submesh, stride): (&rcsmodel::Mesh, &[u8], &rcsmodel::SubMesh, usize),
    (lightmap, second): (Pairs, Pairs),
) -> (Pairs, Pairs) {
    let is_fall = slots::material_index(roles)
        .checked_sub(1)
        .and_then(|i| table.get(i as usize))
        .is_some_and(|m| matches!(m.surface, Surface::Waterfall { .. }));
    if !is_fall {
        return (lightmap, second);
    }
    let pair = |hash| {
        mesh.texcoords_by_hash(model_blob, submesh, stride, hash)
            .ok()
    };
    (pair(ALPHA_UV).or(lightmap), pair(HIGHLIGHT_UV).or(second))
}
