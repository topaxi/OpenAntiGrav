//! HD's Tech De Ra gantry holograms: the lettering (`cf_constantcolourglow_ramp_02`), the
//! halo behind it (`_03`) and the hanging strip (`hologram_strip`).
//!
//! All three scroll a scanline picture and a smoke picture through one overlay combine off
//! the coordinate `(x, y)` the mesh declares under [`ANIMATED_UV`]
//! (`docs/formats/rcsmaterial.md`, "The Tech De Ra gantry holograms"):
//!
//! ```text
//! n1    = smoke(x p, y p).y
//! s     = scanlines(x, y b - t m)
//! n2    = smoke(x p + t a, y p + t a + n1)
//! o     = overlay(s, n2)
//! glow  : rgb = C,  alpha = (o.x + B) mask          (strip: mask from `Uv1`)
//! ramp  : rgb = probe(R) g C3 + g C1 + o C2,        g = gradient(N.V)
//! ```
//!
//! The strip's glass over the letters (`hologram_strip_spec`) is a fourth program: its
//! alpha is the constant `0xef18f362` (0.031) and its colour, a facing ramp's and a sun
//! lobe's, is at most that fraction of the pixel, so it is drawn black at that alpha
//! (chosen, not measured).
//!
//! `p`, `b`, `m`, `a`, `B` and the colours are the material record's own parameters. Each
//! entry carries one or three colour rows after it.

use std::sync::Arc;

use oag_rcs::{rcsmaterial, rcsmodel};

use crate::mesh::material::{GantryKind, Material, Surface};
use crate::mesh::{ModelTexture, TextureSlots, slots};

use super::emissive::EMISSIVE_LIMIT;
use super::skin::decode_texture;
use super::{Report, Textures};

const SCANLINES: u32 = 0x28df_c658;
const SMOKE: u32 = 0x1c96_b9d6;
const GRADIENT: u32 = 0x76fc_220b;
const MASK: u32 = 0xeede_e991;
/// The engine's sky probe (`paraboloidReflectionTex`), declared and never bound by a material.
const PROBE: u32 = 0x9edd_3243;

/// `C`, or the ramp's `C1`.
const COLOUR: u32 = 0x6d01_78af;
/// The glow's alpha addend `B`, or the ramp's `C2`.
const SECOND_COLOUR: u32 = 0xbbe4_2ccd;
/// The ramp's `C3`, on the probe's reflection.
const SHEEN: u32 = 0xd581_4b74;
/// `b`.
const STRETCH: u32 = 0x8f3d_0b43;
/// `m`.
const DRIFT: u32 = 0x68d5_12e9;
/// `p`.
const TILE: u32 = 0x5963_a112;
/// `a`.
const SCROLL: u32 = 0xe0dc_ab49;
/// The glass film's sampler, its alpha and its other parameters.
const FACING_RAMP: u32 = 0x9bfd_890c;
const FILM_ALPHA: u32 = 0xef18_f362;
const FILM_PARAMETERS: [u32; 11] = [
    0x02df_31e5,
    0x067b_5657,
    0x2dba_643d,
    FOG,
    0x70b0_9325,
    0x7611_a2d8,
    0x81db_67ea,
    0x8943_367f,
    0x981f_c3f4,
    FILM_ALPHA,
    0xfa79_b1cd,
];

const TIME: u32 = 0x906b_67ba;
const FOG: u32 = 0x3dc3_1258;
/// `iblScalePower`, the engine's tint on the probe.
const PROBE_TINT: u32 = 0x7480_de6d;

/// The coordinate the vertex programs animate.
const ANIMATED_UV: u32 = 0xc360_2a42;
/// `Uv1`, the strip mask's coordinate.
const MASK_UV: u32 = 0x4272_14fc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Ramp,
    Halo,
    Strip,
    Film,
}

fn shape(declared: &rcsmaterial::Declared) -> Option<Shape> {
    let mut samplers: Vec<u32> = declared.samplers.iter().map(|s| s.0).collect();
    samplers.sort_unstable();
    let is = |want: &[u32]| {
        let mut want = want.to_vec();
        want.sort_unstable();
        samplers == want
    };
    let only = |allowed: &[u32]| declared.parameters.iter().all(|h| allowed.contains(h));
    let glow = [
        FOG,
        COLOUR,
        SECOND_COLOUR,
        SCROLL,
        TIME,
        TILE,
        DRIFT,
        STRETCH,
    ];
    if is(&[SCANLINES, SMOKE, GRADIENT, PROBE])
        && declared.parameters.contains(&PROBE_TINT)
        && only(&[FOG, COLOUR, PROBE_TINT, TIME, SECOND_COLOUR, SHEEN, SCROLL])
    {
        Some(Shape::Ramp)
    } else if is(&[SCANLINES, SMOKE]) && declared.parameters.contains(&SCROLL) && only(&glow) {
        Some(Shape::Halo)
    } else if is(&[SCANLINES, SMOKE, MASK]) && declared.parameters.contains(&SCROLL) && only(&glow)
    {
        Some(Shape::Strip)
    } else if is(&[FACING_RAMP])
        && declared.parameters.len() == FILM_PARAMETERS.len()
        && only(&FILM_PARAMETERS)
    {
        Some(Shape::Film)
    } else {
        None
    }
}

/// The table entries one material writes, or `None` where a parameter is missing.
fn entries(shape: Shape, parameters: &[rcsmodel::material::Parameter]) -> Option<Vec<Material>> {
    let value = |hash| parameters.iter().find(|p| p.hash == hash).map(|p| p.value);
    let rgb = |hash| value(hash).map(|[r, g, b, _]| [r, g, b]);
    if shape == Shape::Film {
        let head = Surface::Gantry {
            rates: [0.0; 3],
            scroll: 0.0,
            kind: GantryKind::Film {
                alpha: value(FILM_ALPHA)?[0],
            },
        };
        let black = Surface::GantryColour { tint: [0.0; 3] };
        return Some([head, black].map(Material::of).to_vec());
    }
    let kind = match shape {
        Shape::Ramp => GantryKind::Ramp,
        Shape::Halo | Shape::Strip | Shape::Film => GantryKind::Glow {
            bias: value(SECOND_COLOUR)?[0],
            masked: shape == Shape::Strip,
        },
    };
    let head = Surface::Gantry {
        rates: [value(STRETCH)?[0], value(DRIFT)?[0], value(TILE)?[0]],
        scroll: value(SCROLL)?[0],
        kind,
    };
    let mut colours = vec![rgb(COLOUR)?];
    if shape == Shape::Ramp {
        colours.extend([rgb(SECOND_COLOUR)?, rgb(SHEEN)?]);
    }
    Some(
        std::iter::once(head)
            .chain(
                colours
                    .into_iter()
                    .map(|tint| Surface::GantryColour { tint }),
            )
            .map(Material::of)
            .collect(),
    )
}

/// Binds each gantry hologram's pictures and writes its glow-table entries: the gradient or
/// the mask as the albedo, the scanlines second, the smoke third (returned).
pub(super) fn gantry_hologram(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    textures: Textures<'_>,
    (packed, slot_looks): (&mut [u32], &mut [Material]),
    (skins, seconds): (&mut TextureSlots, &mut TextureSlots),
    table: &mut Vec<Material>,
    report: &mut Report,
) -> TextureSlots {
    let mut thirds: TextureSlots = vec![None; model.materials.len()];
    let mut decoded: std::collections::HashMap<String, Option<Arc<ModelTexture>>> =
        Default::default();
    for (slot, material) in model.materials.iter().enumerate() {
        let Some(variant) = variants.get(slot).copied().flatten() else {
            continue;
        };
        let sampled = |hash| material.samplers.iter().any(|s| s.0 == hash);
        if !(sampled(SCANLINES) && sampled(SMOKE) || sampled(FACING_RAMP)) {
            continue;
        }
        let Some(blob) = textures(&format!("/{}", material.name)) else {
            continue;
        };
        let Some(shape) = rcsmaterial::Declared::parse(&blob, variant.fragment.offset)
            .as_ref()
            .and_then(shape)
        else {
            continue;
        };
        let mut picture = |hash: u32| {
            let path = material
                .samplers
                .iter()
                .find(|(h, p)| *h == hash && p.is_some())
                .and_then(|(_, p)| p.clone())?;
            decoded
                .entry(path.clone())
                .or_insert_with(|| {
                    textures(&format!("/{path}"))
                        .and_then(|bytes| decode_texture(&path, &bytes))
                        .map(Arc::new)
                })
                .clone()
        };
        // The film reads none of the three; it carries its one picture on all of them.
        let scan = match shape {
            Shape::Film => picture(FACING_RAMP),
            _ => picture(SCANLINES),
        };
        let albedo = match shape {
            Shape::Ramp => picture(GRADIENT),
            Shape::Strip => picture(MASK),
            Shape::Halo | Shape::Film => scan.clone(),
        };
        let smoke = match shape {
            Shape::Film => scan.clone(),
            _ => picture(SMOKE),
        };
        let (Some(albedo), Some(scan), Some(smoke), Some(new)) =
            (albedo, scan, smoke, entries(shape, &material.parameters))
        else {
            super::census::claim(slot, "gantry_hologram", super::census::Outcome::NotDrawn);
            report.gantry_hologram_unread += 1;
            continue;
        };
        let index = table
            .windows(new.len())
            .position(|seen| seen == new)
            .or_else(|| {
                (table.len() + new.len() < EMISSIVE_LIMIT).then(|| {
                    table.extend(new.iter().copied());
                    table.len() - new.len()
                })
            });
        let (Some(index), Some(word)) = (index, packed.get_mut(slot)) else {
            super::census::claim(slot, "gantry_hologram", super::census::Outcome::NotDrawn);
            report.gantry_hologram_unread += 1;
            continue;
        };
        skins[slot] = Some(albedo);
        seconds[slot] = Some(scan);
        thirds[slot] = Some(smoke);
        *word &= slots::ROLE_MASK
            & !(slots::ADD_SECOND
                | slots::SECOND_IS_LIGHTMAP
                | slots::ALBEDO_FROM_SECOND
                | slots::ALPHA_FROM_SECOND);
        *word |= u32::try_from(index + 1).unwrap_or(0) << slots::MATERIAL_SHIFT;
        if let Some(look) = slot_looks.get_mut(slot) {
            look.surface = new[0].surface;
        }
        super::census::claim(slot, "gantry_hologram", super::census::Outcome::Drawn);
        report.gantry_hologram_bound += 1;
    }
    thirds
}

type Pairs = Option<Vec<[f32; 2]>>;

/// A gantry hologram's `lightmap_texcoord` (the mask's coordinate) and `texcoord2` (the
/// animated one); every other surface passes through unchanged.
pub(super) fn route(
    look: Option<Material>,
    (mesh, model_blob, submesh, stride): (&rcsmodel::Mesh, &[u8], &rcsmodel::SubMesh, usize),
    (lightmap, second): (Pairs, Pairs),
) -> (Pairs, Pairs) {
    if !look.is_some_and(|look| matches!(look.surface, Surface::Gantry { .. })) {
        return (lightmap, second);
    }
    let pair = |hash| {
        mesh.texcoords_by_hash(model_blob, submesh, stride, hash)
            .ok()
    };
    match pair(ANIMATED_UV) {
        Some(animated) => (
            pair(MASK_UV).or_else(|| Some(animated.clone())),
            Some(animated),
        ),
        None => (lightmap, second),
    }
}
