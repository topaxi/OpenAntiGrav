//! HD's lower surfaces made of more than one picture and seen through the glass floors
//! (`docs/formats/rcsmaterial.md`, "What shows through the glass floors").
//!
//! ```text
//! clouds            colour = C(uv1 + (t rate, 0)) (light + spec k)    alpha = M(uv2).r
//! wes_grassvariant  colour = G(uv) (S(uv scale) + tint) light
//! animating_traffic colour = A(uv1 + (t rate, 0)) k light + spec P + E e    alpha = A.a
//! tech_de_ra_cloud_effect
//!                   colour = overlay(tint, overlay(A(uv1 + t a), B(uv1 + t b))) light    alpha = M(uv2).r
//! emissive_alpha_heathaze_*
//!                   colour = gain P(uv + w N(uv (4, 1) tile + t rate).r / 100)      no light
//! ```
//!
//! `C` the cloud picture, `M` its mask, decoded, on the chunk's second coordinate set, `k` the
//! material's specular colour times `C`; `G` the grass, `S` the smoke map. The cloud plate keeps
//! the bindings [`super::skin`] gave it; the grass takes `G` as its albedo and `S` third. The
//! traffic's `A` stays the albedo, its headlights `E` go third and its specular map `P` fourth,
//! all three at the scrolled coordinate; `spec` takes the material's own exponent. The overlay is
//! `a < 0.5 ? 2 a b : 1 - 2 (1 - a) (1 - b)` per channel; `A` is the albedo, `B` goes third and
//! `M` second (`docs/formats/rcsmaterial.md`, "Tech De Ra's clouds are an overlay").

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
const OVERLAY: &str = "tech_de_ra_cloud_effect";
const HAZES: [&str; 2] = [
    "emissive_alpha_heathaze_noalpha",
    "emissive_alpha_heathaze_test",
];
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
/// The overlay's two clouds, units 2 and 1, and its mask, unit 0.
const OVERLAY_BASE: u32 = 0xa2d5_55b9;
const OVERLAY_BLEND: u32 = 0x3bdc_0403;
const OVERLAY_MASK: u32 = 0xd5d2_652f;
/// The colour both are overlaid on, the base's and the blend's scroll along `u`, and the one along
/// `v` they share.
const OVERLAY_TINT: u32 = 0xef18_f362;
const OVERLAY_BASE_RATE: u32 = 0x7611_a2d8;
const OVERLAY_BLEND_RATE: u32 = 0x87d7_69dc;
const OVERLAY_RISE: u32 = 0x2481_ef75;
/// The haze's picture, unit 1, and its noise, unit 0.
const HAZE_PICTURE: u32 = 0xfd66_9142;
const HAZE_NOISE: u32 = 0xc397_46d2;
/// `~crc32("EmissiveMult")`, then the shift in hundredths, the noise's tiling and its scroll.
const HAZE_GAIN: u32 = 0x464a_c094;
const HAZE_WOBBLE: u32 = 0x7370_84b2;
const HAZE_TILE: u32 = 0x5b71_c54f;
const HAZE_RATE: u32 = 0x7eec_5275;
/// `~crc32("time")`.
const TIME: u32 = 0x906b_67ba;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Clouds,
    Grass,
    Traffic,
    Overlay,
    Haze,
}

/// Writes each admitted slot's entry, and returns the third and fourth bindings: the grass's
/// smoke map, the traffic's headlights and specular map, the overlay's second cloud, or the haze's
/// noise.
pub(super) fn layered_ground(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    textures: Textures<'_>,
    thirds: &TextureSlots,
    (packed, skins, seconds): (&mut [u32], &mut TextureSlots, &mut TextureSlots),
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
            OVERLAY => Kind::Overlay,
            family if HAZES.contains(&family) => Kind::Haze,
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
            Kind::Overlay => picture(OVERLAY_BASE)
                .zip(picture(OVERLAY_BLEND))
                .map(|(base, blend)| Some((base, blend, None))),
            Kind::Haze => picture(HAZE_PICTURE)
                .zip(picture(HAZE_NOISE))
                .map(|(rocks, noise)| Some((rocks, noise, None))),
        };
        let mask = (kind == Kind::Overlay)
            .then(|| picture(OVERLAY_MASK))
            .flatten();
        let taps = taps.filter(|_| kind != Kind::Overlay || mask.is_some());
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
            // The tint diagnostic keeps its flat colour.
            if !super::isolate::tinting() {
                skins[slot] = Some(albedo);
            }
            third[slot] = Some(second);
            fourth[slot] = last;
            *word &= slots::ROLE_MASK & !(slots::ALBEDO_FROM_SECOND | slots::ALPHA_FROM_SECOND);
        }
        if let Some(mask) = mask {
            seconds[slot] = Some(mask);
            *word |= slots::ALPHA_FROM_SECOND;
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
    } else if kind == Kind::Haze {
        (samplers.contains(&HAZE_PICTURE)
            && samplers.contains(&HAZE_NOISE)
            && declares(&[HAZE_GAIN, HAZE_WOBBLE, HAZE_TILE, HAZE_RATE, TIME]))
        .then_some(())?;
        let gain = value(HAZE_GAIN)?;
        Some(Surface::HeatHaze {
            gain: [gain[0], gain[1], gain[2]],
            wobble: value(HAZE_WOBBLE)?[0],
            tile: value(HAZE_TILE)?[0],
            rate: value(HAZE_RATE)?[0],
        })
    } else if kind == Kind::Overlay {
        ([OVERLAY_BASE, OVERLAY_BLEND, OVERLAY_MASK]
            .iter()
            .all(|h| samplers.contains(h))
            && declares(&[
                OVERLAY_TINT,
                OVERLAY_BASE_RATE,
                OVERLAY_BLEND_RATE,
                OVERLAY_RISE,
                TIME,
            ]))
        .then_some(())?;
        let tint = value(OVERLAY_TINT)?;
        Some(Surface::CloudOverlay {
            tint: [tint[0], tint[1], tint[2]],
            first: value(OVERLAY_BASE_RATE)?[0],
            second: value(OVERLAY_BLEND_RATE)?[0],
            rise: value(OVERLAY_RISE)?[0],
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
