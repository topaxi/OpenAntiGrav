//! HD's lower surfaces made of more than one picture and seen through the glass floors
//! (`docs/formats/rcsmaterial.md`, "What shows through the glass floors").
//!
//! ```text
//! clouds            colour = C(uv1 + (t rate, 0)) (light + spec k)    alpha = M(uv2).r
//! wes_grassvariant  colour = G(uv) (S(uv scale) + tint) light
//! animating_traffic colour = A(uv1 + (t rate, 0)) k light + spec P + E e    alpha = A.a
//! ```
//!
//! `C` the cloud picture, `M` its mask, decoded, on the chunk's second coordinate set, `k` the
//! material's specular colour times `C`; `G` the grass, `S` the smoke map. The cloud plate keeps
//! the bindings [`super::skin`] gave it; the grass takes `G` as its albedo and `S` third. The
//! traffic's `A` stays the albedo, its headlights `E` go third and its specular map `P` fourth,
//! all three at the scrolled coordinate; `spec` takes the material's own exponent.

use std::sync::Arc;

use oag_rcs::{rcsmaterial, rcsmodel};

use crate::mesh::material::{Material, Surface};
use crate::mesh::{TextureSlots, slots};

use super::cap_scroll::picture_of;
use super::emissive::EMISSIVE_LIMIT;
use super::{Report, Textures};

const CLOUDS: &str = "clouds";
const GRASS: &str = "wes_grassvariant";
const TRAFFIC: &str = "animating_traffic";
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
/// The traffic's picture, unit 0, and its specular map and headlights, units 1 and 2.
const CARS: u32 = 0xfd66_9142;
const CAR_SPECULAR: u32 = 0x576c_4bf3;
const CAR_LIGHTS: u32 = 0x3bdc_0403;
/// What the headlights are multiplied by, the specular exponent (the cloud's specular colour
/// hash) and the picture's intensity. The scroll rate is [`CLOUD_RATE`].
const CAR_LIGHT_COLOUR: u32 = 0x7611_a2d8;
const CAR_INTENSITY: u32 = 0x1ead_5c60;
/// `~crc32("time")`.
const TIME: u32 = 0x906b_67ba;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Clouds,
    Grass,
    Traffic,
}

/// Writes each admitted slot's entry, and returns the third and fourth bindings: the grass's
/// smoke map, or the traffic's headlights and specular map.
pub(super) fn layered_ground(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    textures: Textures<'_>,
    thirds: &TextureSlots,
    (packed, skins): (&mut [u32], &mut TextureSlots),
    table: &mut Vec<Material>,
    report: &mut Report,
) -> (TextureSlots, TextureSlots) {
    let mut third: TextureSlots = vec![None; model.materials.len()];
    let mut fourth: TextureSlots = vec![None; model.materials.len()];
    for (slot, material) in model.materials.iter().enumerate() {
        let kind = match super::emissive::family(material) {
            CLOUDS => Kind::Clouds,
            GRASS => Kind::Grass,
            TRAFFIC => Kind::Traffic,
            _ => continue,
        };
        let surface = variants
            .get(slot)
            .copied()
            .flatten()
            .and_then(|variant| read(material, variant, kind, textures));
        // Albedo, third and fourth, where the surface takes its own.
        let mut picture = |hash| picture_of(material, textures, hash).map(Arc::new);
        let taps = match kind {
            Kind::Clouds => Some(None),
            Kind::Grass => picture(FIRST)
                .zip(picture(SMOKE))
                .map(|(grass, smoke)| Some((grass, smoke, None))),
            Kind::Traffic => picture(CARS)
                .zip(picture(CAR_LIGHTS))
                .zip(picture(CAR_SPECULAR))
                .map(|((cars, lights), gloss)| Some((cars, lights, Some(gloss)))),
        };
        let word = packed.get_mut(slot).filter(|w| {
            (slots::material_index(**w) == 0 || **w & slots::ADD_SECOND != 0)
                && thirds.get(slot).is_none_or(Option::is_none)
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
        let (Some(word), Some(index), Some(taps)) = (word, index, taps) else {
            super::census::claim(slot, "layered_ground", super::census::Outcome::NotDrawn);
            report.layered_ground_unread += 1;
            continue;
        };
        if let Some((albedo, second, last)) = taps {
            skins[slot] = Some(albedo);
            third[slot] = Some(second);
            fourth[slot] = last;
            *word &= slots::ROLE_MASK & !(slots::ALBEDO_FROM_SECOND | slots::ALPHA_FROM_SECOND);
        }
        *word &= slots::ROLE_MASK & !slots::ADD_SECOND;
        *word |= u32::try_from(index + 1).unwrap_or(0) << slots::MATERIAL_SHIFT;
        super::census::claim(slot, "layered_ground", super::census::Outcome::Drawn);
        report.layered_ground_bound += 1;
    }
    (third, fourth)
}

/// The surface a slot's lit program and parameters state, `None` where they are not the shape
/// read.
fn read(
    material: &rcsmodel::Material,
    variant: rcsmaterial::Variant,
    kind: Kind,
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
    if kind == Kind::Traffic {
        ([CARS, CAR_SPECULAR, CAR_LIGHTS]
            .iter()
            .all(|h| samplers.contains(h))
            // The scroll's rate and clock are the vertex block's.
            && declares(&[CAR_LIGHT_COLOUR, CLOUD_SPECULAR, CAR_INTENSITY]))
        .then_some(())?;
        let lights = value(CAR_LIGHT_COLOUR)?;
        Some(Surface::Traffic {
            lights: [lights[0], lights[1], lights[2]],
            exponent: value(CLOUD_SPECULAR)?[0],
            intensity: value(CAR_INTENSITY)?[0],
            rate: value(CLOUD_RATE)?[0],
        })
    } else if kind == Kind::Grass {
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
