//! HD's curved trackside banners: two lit programs that draw team art through a second picture.
//!
//! Both put the art on the second half of the vertex's `float4` coordinate (`v[8].zw`) and the
//! other picture on the first half (`v[8].xy`), and neither is drawn right by the generic
//! reading, which takes the first sampler as the surface's picture.
//!
//! # `nr_greyscale2colour` (Sol 2)
//!
//! Fragment block #3 `@0x1420` with vertex block #3 (`docs/formats/rcsmaterial.md`, "The curved
//! banners"):
//!
//! ```text
//! art   = tex0(v8.zw)                      unit 0, 0x11cb4f74
//! cells = tex1(v8.xy)                      unit 1, 0x01b8d21d
//! a     = mix(art, cells * (art.r + art.g + art.b) * 0.333, dot(N, V))
//! out   = light * a + spec * (1 - cells)
//! ```
//!
//! # `nr_lcd_strips_alpha` (Ubermall)
//!
//! Fragment block #3 `@0x1450`, vertex block #3:
//!
//! ```text
//! n1    = tex0(v8.xx).x                    unit 0, 0x9965651b, the noise
//! n2    = tex0((n1 - dot(N, V)).xx).x
//! art   = tex1(v8.zw)                      unit 1, 0xdcaf37ac
//! d     = abs(n2 - art)
//! g     = (art.a + dot(N, V)) * (art - d) + d      the MAD reads |-H1|: abs, then negate
//! out   = g * (light * art + 1),           alpha = 0x2f1fc695 (0.75)
//! ```
//!
//! Each material binds its art as the picture at `v8.zw` and the other as the second binding at
//! `v8.xy`; the `Program` mode of its glow-table entry has `shade.wesl` combine them.

use std::sync::Arc;

use oag_rcs::{rcsmaterial, rcsmodel};

use crate::mesh::material::{Material, Surface};
use crate::mesh::{ModelTexture, TextureSlots, slots};

use super::emissive::EMISSIVE_LIMIT;
use super::skin::decode_texture;
use super::{Report, Textures};

/// The art of `nr_greyscale2colour`, unit 0.
const GREY_ART: u32 = 0x11cb_4f74;
/// Its pattern, unit 1.
const GREY_CELLS: u32 = 0x01b8_d21d;
/// The noise of `nr_lcd_strips_alpha`, unit 0.
const LCD_NOISE: u32 = 0x9965_651b;
/// Its art, unit 1.
const LCD_ART: u32 = 0xdcaf_37ac;
/// The LCD's authored output alpha.
const LCD_ALPHA: u32 = 0x2f1f_c695;
/// The `float4` coordinate's two halves as the vertex declaration names them for
/// `nr_greyscale2colour` (no preimage).
const GREY_UV0: u32 = 0xe476_fcba;
const GREY_UV1: u32 = 0xa276_2127;
/// The same halves for `nr_lcd_strips_alpha`, whose declaration calls them `Uv1` and `Uv2`.
const LCD_UV0: u32 = 0x4272_14fc;
const LCD_UV1: u32 = 0xdb7b_4546;

/// Which of the two a material is, with the samplers that hold its art and its other picture.
struct Kind {
    art: u32,
    other: u32,
    surface: Surface,
}

fn classify(family: &str, material: &rcsmodel::Material) -> Option<Kind> {
    match family {
        "nr_greyscale2colour" => Some(Kind {
            art: GREY_ART,
            other: GREY_CELLS,
            surface: Surface::GreyscaleColour { vita: None },
        }),
        "nr_lcd_strips_alpha" => {
            let alpha = material
                .parameters
                .iter()
                .find(|p| p.hash == LCD_ALPHA)?
                .value[0];
            Some(Kind {
                art: LCD_ART,
                other: LCD_NOISE,
                surface: Surface::LcdStrips { alpha },
            })
        }
        _ => None,
    }
}

/// Binds each banner slot's art as the picture and its other texture as the second binding, and
/// writes its glow-table entry.
pub(super) fn banner_art(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    textures: Textures<'_>,
    packed: &mut [u32],
    (skins, seconds): (&mut TextureSlots, &mut TextureSlots),
    table: &mut Vec<Material>,
    report: &mut Report,
) {
    let mut decoded: std::collections::HashMap<String, Option<Arc<ModelTexture>>> =
        Default::default();
    for (slot, material) in model.materials.iter().enumerate() {
        if variants.get(slot).copied().flatten().is_none() {
            continue;
        }
        let family = super::emissive::family(material);
        if family != "nr_greyscale2colour" && family != "nr_lcd_strips_alpha" {
            continue;
        }
        let unread = |report: &mut Report| {
            super::census::claim(slot, "banner_art", super::census::Outcome::NotDrawn);
            report.banner_art_unread += 1;
        };
        let Some(kind) = classify(family, material) else {
            unread(report);
            continue;
        };
        let Some(word) = packed.get_mut(slot) else {
            continue;
        };
        if slots::material_index(*word) != 0 && *word & slots::ADD_SECOND == 0 {
            unread(report);
            continue;
        }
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
        let (Some(art), Some(other)) = (picture(kind.art), picture(kind.other)) else {
            unread(report);
            continue;
        };
        let entry = Material::of(kind.surface);
        let index = table.iter().position(|e| *e == entry).or_else(|| {
            (table.len() + 1 < EMISSIVE_LIMIT).then(|| {
                table.push(entry);
                table.len() - 1
            })
        });
        let Some(index) = index else {
            unread(report);
            continue;
        };
        skins[slot] = Some(art);
        seconds[slot] = Some(other);
        *word &= slots::ROLE_MASK
            & !(slots::ADD_SECOND
                | slots::SECOND_IS_LIGHTMAP
                | slots::ALBEDO_FROM_SECOND
                | slots::ALPHA_FROM_SECOND);
        *word |= u32::try_from(index + 1).unwrap_or(0) << slots::MATERIAL_SHIFT;
        super::census::claim(slot, "banner_art", super::census::Outcome::Drawn);
        report.banner_art_bound += 1;
    }
}

/// One attribute's per-vertex pairs.
type Pairs = Option<Vec<[f32; 2]>>;

/// The pairs a banner's vertex carries: the art's on the surface coordinate, the other
/// picture's on the second. Any other surface keeps what it had.
pub(super) fn route(
    (roles, table): (u32, &[Material]),
    (mesh, model_blob, submesh, stride): (&rcsmodel::Mesh, &[u8], &rcsmodel::SubMesh, usize),
    (texcoords, lightmap): (Pairs, Pairs),
) -> (Pairs, Pairs) {
    let entry = slots::material_index(roles)
        .checked_sub(1)
        .and_then(|i| table.get(i as usize));
    let (first, second) = match entry.map(|m| m.surface) {
        Some(Surface::GreyscaleColour { .. }) => (GREY_UV0, GREY_UV1),
        Some(Surface::LcdStrips { .. }) => (LCD_UV0, LCD_UV1),
        _ => return (texcoords, lightmap),
    };
    let pair = |hash| {
        mesh.texcoords_by_hash(model_blob, submesh, stride, hash)
            .ok()
    };
    match (pair(second), pair(first)) {
        (Some(art), Some(other)) => (Some(art), Some(other)),
        _ => (texcoords, lightmap),
    }
}
