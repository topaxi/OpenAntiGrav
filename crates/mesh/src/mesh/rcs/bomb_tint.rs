//! HD's Detonator bomb: the body, the equalisers, their lamps, the light rays and the glow edges, each its own
//! unlit program over a colour and values the engine writes per bomb.
//!
//! Read off the five materials' microcode, the fogged blocks the race runs
//! (`docs/ghidra/functions/ps3-hdfury-eu/detonator-mine-material.md`, "The bomb's programs"), `C`
//! the colour, `B` the brightness, `b = 0.92 sat(N.V)`:
//!
//! ```text
//! p          = 4 sat(1 - B) + 1
//! Y          = 0.9 C + 300 Envmap spectrum(4 N0.V)
//! body       = overlay(vivid(b, 0.2 C)^p, Y) B
//! equalisers = overlay((1 - |0.2 C - b|)^p, Y)
//! lamps      = C / (1 - B)
//! rays       = B C streak(uv)
//! glow edges = B (C - V C) a shockwave((n u, v'), k = 0.25 V)      three taps, one per channel
//! ```
//!
//! The two materials with a normal map read it in the frame the vertex program builds from the
//! object matrix, scale included: the bitangent is a cross product of two scaled axes, so a bomb
//! drawn at size `s` leans on it `s` times as hard as on the other two. The shader takes that from
//! the length of the axes it is handed.
//!
//! All five share `Program::BombTint`, told apart by its second lane ([`BombPart`]). The entry
//! holds the authored values until the caller rewrites it per bomb.
//!
//! Matched by what the program patches, never by the model's name. The lamps and the
//! rays patch only `Colour` and `Brightness`, which other families do too, so they are taken only
//! in a model that also carries the equalisers; the lamps are the ones that sample nothing.

use std::sync::Arc;

use crate::mesh::material::{BombPart, Material, Surface};
use oag_rcs::rcsmaterial::{self, fragment::Program};
use oag_rcs::rcsmodel;

use crate::mesh::{ModelTexture, TangentFrame, TextureSlots, slots};

use super::Report;
use super::emissive::EMISSIVE_LIMIT;
use super::skin::decode_texture;

/// `~crc32("Brightness")`.
const BRIGHTNESS: u32 = 0x69d4_2acc;
/// `~crc32("V_Offset")`.
const V_OFFSET: u32 = 0x336d_2dcc;
/// The normal map of the body and the equalisers, unit 0.
const NORMAL_SAMPLER: u32 = 0xc78c_9866;
/// The body's environment picture, unit 1.
const BODY_ENVIRONMENT_SAMPLER: u32 = 0x2d5f_c6a6;
/// The equalisers' environment picture, unit 1.
const EQUALISER_ENVIRONMENT_SAMPLER: u32 = 0x6e46_5921;
/// The rays' streak on unit 0 and the glow edges' shockwave on unit 1.
const PICTURE_SAMPLER: u32 = 0x3bdc_0403;
/// The glow edges' noise, unit 0.
const NOISE_SAMPLER: u32 = 0xa2d5_55b9;

/// Each part's colour and the value beside it: `BombColour` and `BombBrightness`, `BombEQColour`
/// and `BombEQBrightness`, `RainbowColour` and `V_Offset`, `Colour` and `Brightness`. The glow
/// edges come before the rays, whose `Brightness` they patch as well.
const PARTS: [(BombPart, u32, u32); 4] = [
    (BombPart::Body, 0x1eb1_279c, 0x6cf4_4555),
    (BombPart::Equalisers, 0x659b_bb32, 0x9df5_0e6b),
    (BombPart::GlowEdges, 0xd01a_b395, V_OFFSET),
    (BombPart::Rays, 0x02ab_9f07, BRIGHTNESS),
];

/// Which part's program `program` is, and the hashes of its colour and value.
fn part_of(program: &Program) -> Option<(BombPart, u32, u32)> {
    let (part, colour, value) = PARTS.into_iter().find(|&(_, colour, value)| {
        program.patches(colour).next().is_some() && program.patches(value).next().is_some()
    })?;
    let part = if part == BombPart::Rays && program.declared.samplers.is_empty() {
        BombPart::Lamps
    } else {
        part
    };
    Some((part, colour, value))
}

/// The bindings, slot tables and tangent frames [`bomb_tint`] writes.
pub(super) struct Bindings<'a> {
    pub(super) packed: &'a mut [u32],
    pub(super) skins: &'a mut TextureSlots,
    pub(super) seconds: &'a mut TextureSlots,
    pub(super) table: &'a mut Vec<Material>,
    pub(super) tangent: &'a mut [TangentFrame],
}

/// Gives each bomb material its own entry of `Program::BombTint`, holding the authored values, and
/// its index in `packed`; binds the environment picture or the shockwave second and the streak or
/// the noise first, returns the normal maps to bind third, and marks the tangent frames.
pub(super) fn bomb_tint(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    textures: super::Textures<'_>,
    out: Bindings<'_>,
    report: &mut Report,
) -> TextureSlots {
    let mut maps: TextureSlots = vec![None; model.materials.len()];
    let found: Vec<_> = model
        .materials
        .iter()
        .enumerate()
        .filter_map(|(slot, material)| {
            let variant = variants.get(slot).copied().flatten()?;
            let blob = textures(&format!("/{}", material.name))?;
            let program = Program::parse(&blob, variant.fragment.offset)?;
            let part = part_of(&program)?;
            let signed = rcsmaterial::vertex::Program::of(&blob, variant.vertex)
                .is_some_and(|p| p.bitangent_is_signed(rcsmodel::vertex_decl::TANGENT_HASH));
            Some((slot, material, part, signed))
        })
        .collect();
    let equalised = found
        .iter()
        .any(|(_, _, (part, ..), _)| *part == BombPart::Equalisers);
    for (slot, material, (part, colour, value), signed) in found {
        if matches!(part, BombPart::Rays | BombPart::Lamps) && !equalised {
            continue;
        }
        let authored = |hash: u32| material.parameters.iter().find(|p| p.hash == hash);
        let mut picture = |hash: u32| -> Option<Arc<ModelTexture>> {
            let path = material
                .samplers
                .iter()
                .find(|(h, p)| *h == hash && p.is_some())
                .and_then(|(_, p)| p.clone())?;
            textures(&format!("/{path}"))
                .and_then(|bytes| decode_texture(&path, &bytes))
                .map(Arc::new)
        };
        // The draw names its material's row of pictures through the first binding, which three of
        // the programs never sample.
        let blank = || {
            let texel = vec![255; 4];
            Some(Arc::new(ModelTexture::rgba8(
                "bomb row".into(),
                1,
                1,
                texel,
                None,
            )))
        };
        let (first, second, map) = match part {
            BombPart::Body | BombPart::Equalisers => (
                blank(),
                picture(if part == BombPart::Body {
                    BODY_ENVIRONMENT_SAMPLER
                } else {
                    EQUALISER_ENVIRONMENT_SAMPLER
                }),
                picture(NORMAL_SAMPLER),
            ),
            BombPart::Lamps => (blank(), None, None),
            BombPart::Rays => (picture(PICTURE_SAMPLER), None, None),
            BombPart::GlowEdges => (picture(NOISE_SAMPLER), picture(PICTURE_SAMPLER), None),
        };
        let complete = first.is_some()
            && (second.is_some() || matches!(part, BombPart::Rays | BombPart::Lamps))
            && (map.is_some() || !part.reads_normal_map());
        let (true, Some(colour), Some(value), Some(word)) = (
            complete && out.table.len() + 1 < EMISSIVE_LIMIT,
            authored(colour),
            authored(value),
            out.packed.get_mut(slot),
        ) else {
            continue;
        };
        out.table.push(Material::of(Surface::BombTint {
            colour: [colour.value[0], colour.value[1], colour.value[2]],
            value: value.value[0],
            part,
        }));
        let Ok(index) = u32::try_from(out.table.len()) else {
            continue;
        };
        out.skins[slot] = first;
        out.seconds[slot] = second;
        maps[slot] = map;
        if part.reads_normal_map()
            && let Some(frame) = out.tangent.get_mut(slot)
        {
            *frame = if signed {
                TangentFrame::Signed
            } else {
                TangentFrame::Raw
            };
        }
        *word &= slots::ROLE_MASK
            & !(slots::ADD_SECOND
                | slots::SECOND_IS_LIGHTMAP
                | slots::ALBEDO_FROM_SECOND
                | slots::ALPHA_FROM_SECOND);
        *word |= index << slots::MATERIAL_SHIFT;
        super::census::claim(slot, "bomb_tint", super::census::Outcome::Drawn);
        report.bomb_tint_bound += 1;
    }
    maps
}

/// The bomb part whose entry of `table` a surface's packed word names.
pub(super) fn part(roles: u32, table: &[Material]) -> Option<BombPart> {
    let index = (slots::material_index(roles) as usize).checked_sub(1)?;
    match table.get(index)?.surface {
        Surface::BombTint { part, .. } => Some(part),
        _ => None,
    }
}

/// The glow edges' vertex light: `VertexColour1.w`, their fade, in the baked light's mask. Their
/// chunk declares no layout and ends in the four colour bytes. `None` for any other surface.
pub(super) fn fade(
    roles: u32,
    table: &[Material],
    (mesh, data, submesh): (&rcsmodel::Mesh, &[u8], &rcsmodel::SubMesh),
) -> Option<Vec<[f32; 4]>> {
    if part(roles, table) != Some(BombPart::GlowEdges) {
        return None;
    }
    let colours = mesh.inline_colours(data, submesh).ok()?;
    Some(
        colours
            .iter()
            .map(|c| [0.0, 0.0, 0.0, f32::from(c[3]) / 255.0])
            .collect(),
    )
}
