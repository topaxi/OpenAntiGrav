//! HD's two lower surfaces that are made of two pictures and seen through the glass floors
//! (`docs/formats/rcsmaterial.md`, "What shows through the glass floors").
//!
//! ```text
//! clouds            colour = C(uv1 + (t rate, 0)) (light + spec k)    alpha = M(uv2).r
//! wes_grassvariant  colour = G(uv) (S(uv scale) + tint) light
//! ```
//!
//! `C` the cloud picture, `M` its mask, decoded, on the chunk's second coordinate set, `k` the
//! material's specular colour times `C`; `G` the grass, `S` the smoke map. The cloud plate keeps
//! the bindings [`super::skin`] gave it; the grass takes `G` as its albedo and `S` third.

use std::sync::Arc;

use oag_rcs::{rcsmaterial, rcsmodel};

use crate::mesh::material::{Material, Surface};
use crate::mesh::{TextureSlots, slots};

use super::cap_scroll::picture_of;
use super::emissive::EMISSIVE_LIMIT;
use super::{Report, Textures};

const CLOUDS: &str = "clouds";
const GRASS: &str = "wes_grassvariant";
/// Unit 0 of both: the clouds' mask, the grass.
const FIRST: u32 = 0x515e_298e;
/// The cloud picture, unit 1.
const CLOUD_PICTURE: u32 = 0xfd66_9142;
/// The smoke map, the grass program's unit 1 or 2.
const SMOKE: u32 = 0x6bc2_1771;
/// The cloud picture's scroll along `u`, texture units a second.
const CLOUD_RATE: u32 = 0x5493_10b8;
/// The cloud's specular colour.
const CLOUD_SPECULAR: u32 = 0x05fe_c07d;
/// What the grass program adds to the smoke map.
const GRASS_TINT: u32 = 0xc53c_27ce;
/// The smoke map's coordinate scale.
const SMOKE_SCALE: u32 = 0xe3cd_dfe2;
/// `~crc32("time")`.
const TIME: u32 = 0x906b_67ba;

/// Writes each admitted slot's entry, and returns the grass's smoke maps (the third binding).
pub(super) fn layered_ground(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    textures: Textures<'_>,
    thirds: &TextureSlots,
    (packed, skins): (&mut [u32], &mut TextureSlots),
    table: &mut Vec<Material>,
    report: &mut Report,
) -> TextureSlots {
    let mut bound: TextureSlots = vec![None; model.materials.len()];
    for (slot, material) in model.materials.iter().enumerate() {
        let grass = match super::emissive::family(material) {
            CLOUDS => false,
            GRASS => true,
            _ => continue,
        };
        let surface = variants
            .get(slot)
            .copied()
            .flatten()
            .and_then(|variant| read(material, variant, grass, textures));
        let taps = if grass {
            picture_of(material, textures, FIRST).zip(picture_of(material, textures, SMOKE))
        } else {
            None
        };
        let word = packed.get_mut(slot).filter(|w| {
            (slots::material_index(**w) == 0 || **w & slots::ADD_SECOND != 0)
                && thirds.get(slot).is_none_or(Option::is_none)
                && (!grass || taps.is_some())
        });
        let index = surface.filter(|_| word.is_some()).and_then(|surface| {
            let entry = Material::of(surface);
            table.iter().position(|e| *e == entry).or_else(|| {
                (table.len() + 1 < EMISSIVE_LIMIT).then(|| {
                    table.push(entry);
                    table.len() - 1
                })
            })
        });
        let (Some(word), Some(index)) = (word, index) else {
            super::census::claim(slot, "layered_ground", super::census::Outcome::NotDrawn);
            report.layered_ground_unread += 1;
            continue;
        };
        if let Some((albedo, smoke)) = taps {
            skins[slot] = Some(Arc::new(albedo));
            bound[slot] = Some(Arc::new(smoke));
            *word &= slots::ROLE_MASK & !(slots::ALBEDO_FROM_SECOND | slots::ALPHA_FROM_SECOND);
        }
        *word &= slots::ROLE_MASK & !slots::ADD_SECOND;
        *word |= u32::try_from(index + 1).unwrap_or(0) << slots::MATERIAL_SHIFT;
        super::census::claim(slot, "layered_ground", super::census::Outcome::Drawn);
        report.layered_ground_bound += 1;
    }
    bound
}

/// The surface a slot's lit program and parameters state, `None` where they are not the shape
/// read.
fn read(
    material: &rcsmodel::Material,
    variant: rcsmaterial::Variant,
    grass: bool,
    textures: Textures<'_>,
) -> Option<Surface> {
    let blob = textures(&format!("/{}", material.name))?;
    let fragment = rcsmaterial::Declared::parse(&blob, variant.fragment.offset)?;
    let samplers: Vec<u32> = fragment.samplers.iter().map(|s| s.0).collect();
    let value = |hash: u32| {
        material
            .parameters
            .iter()
            .find(|p| p.hash == hash)
            .map(|p| p.value)
    };
    let declares = |parameters: &[u32]| parameters.iter().all(|h| fragment.parameters.contains(h));
    if grass {
        (samplers.contains(&FIRST)
            && samplers.contains(&SMOKE)
            && declares(&[GRASS_TINT, SMOKE_SCALE]))
        .then_some(())?;
        let tint = value(GRASS_TINT)?;
        Some(Surface::GrassGround {
            tint: [tint[0], tint[1], tint[2]],
            scale: value(SMOKE_SCALE)?[0],
        })
    } else {
        (samplers.contains(&FIRST)
            && samplers.contains(&CLOUD_PICTURE)
            && declares(&[CLOUD_RATE, CLOUD_SPECULAR, TIME]))
        .then_some(())?;
        let specular = value(CLOUD_SPECULAR)?;
        Some(Surface::CloudPlate {
            specular: [specular[0], specular[1], specular[2]],
            rate: value(CLOUD_RATE)?[0],
        })
    }
}
