//! HD's Sebenco ice tunnel: `cf_icetunnel`, snow over deep ice, mixed by a painted mask.
//!
//! Fragment block #5 `@0x30e0` of `10_sebenco_climb/materials/cf_icetunnel.rcsmaterial`
//! (vertex-lit, its vertex block #5 `@0x2e30` writing both coordinate pairs; the lightmapped and
//! shadowed blocks run the same law):
//!
//! ```text
//! m   = tex(unit 0, second pair).x                                                @0x0b
//! n   = lerp(2 tex(unit 3, uv k) - 1, 2 tex(unit 2, uv) - 1, m)    k 0x591c1bc2   @0x05..@0x0c
//! s   = lerp(pale, tex(unit 1, uv).rgb, N.V)                    pale 0x4042b6e6   @0x26..@0x2a
//! d   = lerp(deep, s, m)                                        deep 0xef8869cd   @0x34, @0x46
//! rim = 0.3 sat(1 - N.V)^6 (1 - m)                                                @0x2c..@0x3a
//! out = fog(light d + rim + (N.H)^e sat(8 N.L) sun.w tex1.a 0x54d8a0ff sun) / 2   @0x4a..@0x57
//! ```
//!
//! It is [`super::snow_rock`]'s combine with the mask turned round and a constant for the rock, so
//! it draws under the same program: the snow as the albedo, the mask third, the snow's normal
//! fourth and the ice's sixth (`docs/formats/rcsmaterial.md`, "Sebenco's ice tunnel").

use crate::mesh::material::{Material, Surface};
use std::sync::Arc;

use oag_rcs::{rcsmaterial, rcsmodel};

use crate::mesh::{ModelTexture, TextureSlots, slots};

use super::emissive::EMISSIVE_LIMIT;
use super::skin::decode_texture;
use super::snow_rock::Bound;
use super::{Report, Textures};

/// The snow (`and_snow4alpha`), unit 1; its alpha weights the specular.
const SNOW: u32 = 0x2e7d_71db;
/// The mask, read at the second coordinate pair: 1 is snow.
const MASK: u32 = 0xf1d8_75a1;
/// The snow's normal map.
const SNOW_NORMAL: u32 = 0xeddf_202a;
/// The ice's normal map, at the coordinate times [`ICE_SCALE`].
const ICE_NORMAL: u32 = 0xfe9b_d1f3;
const ICE_SCALE: u32 = 0x591c_1bc2;
/// The colour the snow is shaded toward where `N.V` falls.
const PALE: u32 = 0x4042_b6e6;
/// The ice's colour.
const DEEP: u32 = 0xef88_69cd;
const EXPONENT: u32 = 0x244c_d369;
const SPECULAR: u32 = 0x54d8_a0ff;

/// Whether a resolved program is this one, by what it declares.
fn is_ice_tunnel(declared: &rcsmaterial::Declared) -> bool {
    [SNOW, MASK, SNOW_NORMAL, ICE_NORMAL]
        .iter()
        .all(|h| declared.samplers.iter().any(|(s, _)| s == h))
        && [ICE_SCALE, PALE, DEEP, EXPONENT, SPECULAR]
            .iter()
            .all(|h| declared.parameters.contains(h))
}

/// Binds each ice tunnel material's four pictures into `bound`, replaces its albedo with the
/// snow, and writes its three glow-table entries: [`Surface::IceTunnel`], the specular colour and
/// the ice's.
pub(super) fn ice_tunnel(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    textures: Textures<'_>,
    packed: &mut [u32],
    (skins, bound): (&mut TextureSlots, &mut Bound),
    table: &mut Vec<Material>,
    report: &mut Report,
) {
    let mut decoded: std::collections::HashMap<String, Option<Arc<ModelTexture>>> =
        Default::default();
    for (slot, material) in model.materials.iter().enumerate() {
        let Some(variant) = variants.get(slot).copied().flatten() else {
            continue;
        };
        let Some(blob) = textures(&format!("/{}", material.name)) else {
            continue;
        };
        let Some(declared) = rcsmaterial::Declared::parse(&blob, variant.fragment.offset) else {
            continue;
        };
        if !is_ice_tunnel(&declared) {
            continue;
        }
        let Some(word) = packed.get_mut(slot) else {
            continue;
        };
        // Any other family's index is kept; the generic additive reading is replaced.
        if slots::material_index(*word) != 0 && *word & slots::ADD_SECOND == 0 {
            super::census::claim(slot, "ice_tunnel", super::census::Outcome::NotDrawn);
            report.ice_tunnel_unread += 1;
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
        let pictures = (
            picture(SNOW),
            picture(MASK),
            picture(SNOW_NORMAL),
            picture(ICE_NORMAL),
        );
        let value = |hash: u32| {
            material
                .parameters
                .iter()
                .find(|p| p.hash == hash)
                .map(|p| p.value)
        };
        let (
            (Some(snow), Some(mask), Some(snow_normal), Some(ice_normal)),
            Some(scale),
            Some(pale),
            Some(deep),
            Some(exponent),
            Some(specular),
        ) = (
            pictures,
            value(ICE_SCALE),
            value(PALE),
            value(DEEP),
            value(EXPONENT),
            value(SPECULAR),
        )
        else {
            super::census::claim(slot, "ice_tunnel", super::census::Outcome::NotDrawn);
            report.ice_tunnel_unread += 1;
            continue;
        };
        let colour = |tint: [f32; 4]| {
            Material::of(Surface::Constants {
                tint: [tint[0], tint[1], tint[2]],
                offset: 0.0,
                scale: 0.0,
            })
        };
        let entries = [
            Material::of(Surface::IceTunnel {
                pale: [pale[0], pale[1], pale[2]],
                exponent: exponent[0],
                scale: scale[0],
            }),
            colour(specular),
            colour(deep),
        ];
        let first = table
            .windows(3)
            .position(|w| w == entries.as_slice())
            .or_else(|| {
                (table.len() + 3 < EMISSIVE_LIMIT).then(|| {
                    table.extend(entries);
                    table.len() - 3
                })
            });
        let Some(first) = first else {
            super::census::claim(slot, "ice_tunnel", super::census::Outcome::NotDrawn);
            report.ice_tunnel_unread += 1;
            continue;
        };
        skins[slot] = Some(snow);
        bound.mask[slot] = Some(mask);
        bound.snow_normal[slot] = Some(snow_normal);
        bound.rock_normal[slot] = Some(ice_normal);
        bound.tangent[slot] = true;
        *word &= slots::ROLE_MASK & !slots::ADD_SECOND;
        *word |= u32::try_from(first + 1).unwrap_or(0) << slots::MATERIAL_SHIFT;
        super::census::claim(slot, "ice_tunnel", super::census::Outcome::Drawn);
        report.ice_tunnel_bound += 1;
    }
}
