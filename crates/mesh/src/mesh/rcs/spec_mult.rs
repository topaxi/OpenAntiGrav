//! HD's `lambert_spec_mult`, `lambert_spec_reflect_mult` and `lambert_spec_reflect_mult_emissive`
//! (`docs/formats/rcsmaterial.md`, "Tech De Ra's `lambert_spec` family").
//!
//! ```text
//! D   = tex(Texture1, uv) ColourMult
//! rgb = fog(light D + spec D.a SpecMult + sky D.a ReflectMult + tex(emissive, uv) EmissiveMult) / 2
//! ```
//!
//! `spec` is the sun's half-vector power gated by `sat(8 N.L)` and the lightmap's alpha, `sky`
//! the circuit's sky map (`mesh::sky_paraboloid`) at the reflected view. The material lists its
//! emissive map first, so the picture is bound here by its own sampler. `ColourMult` is
//! [`super::picture_tint`]'s.
//!
//! `outersurround01` weighs the same lobe by `D.a` times its own colour, `0x9fc347ff`, which is
//! zero on the adverts it also dresses (`docs/formats/rcsmaterial.md`, "The lobe masks the
//! authored exponents need").

use std::sync::Arc;

use oag_rcs::{rcsmaterial, rcsmodel};

use crate::mesh::material::{Material, Surface};
use crate::mesh::{TextureSlots, slots};

use super::cap_scroll::picture_of;
use super::emissive::EMISSIVE_LIMIT;
use super::{Report, Textures};

/// The families whose lit programs were read.
const FAMILIES: [&str; 4] = [
    "lambert_spec_mult",
    "lambert_spec_reflect_mult",
    "lambert_spec_reflect_mult_emissive",
    SURROUND,
];
const SURROUND: &str = "outersurround01";
/// `outersurround01`'s specular colour.
const SURROUND_SPEC: u32 = 0x9fc3_47ff;
/// `Texture1`.
const PICTURE: u32 = 0x3bdc_0403;
const EMISSIVE: u32 = 0xfa79_b1cd;
/// `~crc32` of `SpecMult`, `ReflectMult` and `EmissiveMult`.
const SPEC_MULT: u32 = 0x8ed3_2c39;
const REFLECT_MULT: u32 = 0xd581_4b74;
const EMISSIVE_MULT: u32 = 0x464a_c094;

/// Writes each admitted slot's entry and binds its picture, and returns the third bindings: the
/// emissive maps. A slot whose values are the generic path's own (specular white, no reflection,
/// no emissive) keeps it.
pub(super) fn spec_mult(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    textures: Textures<'_>,
    thirds: &TextureSlots,
    (packed, skins): (&mut [u32], &mut TextureSlots),
    table: &mut Vec<Material>,
    report: &mut Report,
) -> TextureSlots {
    let mut third: TextureSlots = vec![None; model.materials.len()];
    for (slot, material) in model.materials.iter().enumerate() {
        if !FAMILIES.contains(&super::emissive::family(material)) {
            continue;
        }
        let surface = variants
            .get(slot)
            .copied()
            .flatten()
            .and_then(|variant| read(material, variant, textures));
        if surface.is_some_and(is_generic) {
            continue;
        }
        let glows = matches!(surface, Some(Surface::SpecMult { emissive, .. }) if emissive != 0.0);
        let pictures = if glows {
            picture_of(material, textures, PICTURE)
                .zip(picture_of(material, textures, EMISSIVE))
                .map(|(picture, emissive)| Some((Arc::new(picture), Arc::new(emissive))))
        } else {
            Some(None)
        };
        let word = packed.get_mut(slot).filter(|w| {
            slots::material_index(**w) == 0 && thirds.get(slot).is_none_or(Option::is_none)
        });
        let index = surface
            .filter(|_| word.is_some() && pictures.is_some())
            .and_then(|surface| {
                let entry = Material::of(surface);
                table.iter().position(|e| *e == entry).or_else(|| {
                    (table.len() + 1 < EMISSIVE_LIMIT).then(|| {
                        table.push(entry);
                        table.len() - 1
                    })
                })
            });
        let (Some(word), Some(index), Some(pictures)) = (word, index, pictures) else {
            super::census::claim(slot, "spec_mult", super::census::Outcome::NotDrawn);
            report.spec_mult_unread += 1;
            continue;
        };
        if let Some((picture, emissive)) = pictures {
            // The tint diagnostic keeps its flat colour.
            if !super::isolate::tinting() {
                skins[slot] = Some(picture);
            }
            third[slot] = Some(emissive);
        }
        *word |= u32::try_from(index + 1).unwrap_or(0) << slots::MATERIAL_SHIFT;
        super::census::claim(slot, "spec_mult", super::census::Outcome::Drawn);
        report.spec_mult_bound += 1;
    }
    third
}

/// Whether the generic path already draws `surface`.
fn is_generic(surface: Surface) -> bool {
    matches!(
        surface,
        Surface::SpecMult { specular, reflect, emissive }
            if specular == [1.0; 3] && reflect == 0.0 && emissive == 0.0
    )
}

/// The surface a slot's lit program and parameters state, `None` where they are not the shape
/// read. The two weights are one lane each: every shipped value is grey.
fn read(
    material: &rcsmodel::Material,
    variant: rcsmaterial::Variant,
    textures: Textures<'_>,
) -> Option<Surface> {
    let blob = textures(&format!("/{}", material.name))?;
    let fragment = rcsmaterial::Declared::parse(&blob, variant.fragment.offset)?;
    let value = |hash: u32| {
        material
            .parameters
            .iter()
            .find(|p| p.hash == hash)
            .map(|p| [p.value[0], p.value[1], p.value[2]])
    };
    let weight = |hash: u32| {
        if !fragment.parameters.contains(&hash) {
            return Some(0.0);
        }
        let [r, g, b] = value(hash)?;
        (r == g && g == b).then_some(r)
    };
    let spec = if super::emissive::family(material) == SURROUND {
        SURROUND_SPEC
    } else {
        SPEC_MULT
    };
    if !fragment.parameters.contains(&spec) {
        return None;
    }
    Some(Surface::SpecMult {
        specular: value(spec)?,
        reflect: weight(REFLECT_MULT)?,
        emissive: weight(EMISSIVE_MULT)?,
    })
}
