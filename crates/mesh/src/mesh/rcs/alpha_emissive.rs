//! HD's emissive-in-alpha families: the picture's own alpha is a glow mask.
//!
//! Six families share one sampler and one parameter: the picture binds to
//! `alpha_emissive` (`0x6f9e6faf`) and the material authors a colour for
//! `glowtinrt` (`0x8f3d0540`)
//! (`diffuse_emissive_alpha`, `diffuse_emissive_alpha_glow` and its `_v01`,
//! `dn_diffuse_specular_emiss`, `mr_diffuse_emissive_alpha_glow_specular`,
//! `vertclr_diff_emissive_alpha_glow`). Every lit variant of every one of them
//! multiplies the picture by the light and then runs
//!
//! ```text
//! MAD H.xyz, T.wwww, {glowtinrt}, H      ; T the picture's own fetch
//! ```
//!
//! before the fog and the closing `/2`: `picture.rgb * light + picture.a *
//! colour`. It is how Metropia's neon rings, Vineta K's and Ubermall's window
//! bands and Anulpha Pass's light strips glow whatever the light on them is
//! (`docs/formats/rcsmaterial.md`, "The picture's alpha times a colour").
//! The `ZoneMode` and `ZoneTrans` variants do not declare the parameter, so
//! `shade.wesl` drops the term in a Zone race.
//!
//! The term is read off the resolved program
//! ([`Program::alpha_gated_parameter`] on the picture's unit) and admitted
//! only for that sampler and parameter: other programs gate other constants
//! by a unit-0 alpha (`diffusetextureemissivealphascalar`, `animhexlights`)
//! and are not read here.
//!
//! **The generic additive glow steps aside on these programs.**
//! `dn_diffuse_specular_emiss` also ends `MAD H1.xyz, H5, H4, H1` with `H4`
//! its `SpecularTexture` (unit 1) and `H5` the specular term, which
//! `Program::accumulates` reads as an added second texture. It is the
//! specular's own tint, so a slot [`super::emissive::emissive`] gave that
//! reading loses it here.
//!
//! **That map is bound third and weights the specular.** A program that declares
//! [`SPECULAR`] and fetches it multiplies its specular term by the map's colour (`specular * H4`),
//! at the picture's own coordinate. The entry's second lane is then
//! [`ALPHA_EMISSIVE_SPECULAR_MAP`] and the map rides the third binding, which `shade.wesl`
//! reads as `specular * S.rgb`, 2048's and Omega's wiring of the same family
//! (`psp2::alpha_emissive`). `mr_diffuse_emissive_alpha_glow_specular` declares no such
//! sampler: its units 1 and 2 are the shadow maps (`TXP`), and its specular is weighted by the
//! picture's alpha, which the generic gloss mask already does (`docs/formats/rcsmaterial.md`,
//! "The specular map of `dn_diffuse_specular_emiss`"). `OAG_SPECULAR_PICTURE_OFF=1` leaves the
//! map unbound.

use crate::mesh::material::{LobeMap, Material, Surface};
use oag_rcs::rcsmaterial::{self, fragment::Program};
use oag_rcs::rcsmodel;

use std::sync::Arc;

use crate::mesh::{ModelTexture, TangentFrame, TextureSlots, slots};

use super::emissive::EMISSIVE_LIMIT;
use super::skin::{Pick, decode_texture};
use super::{Report, Textures};

/// `alpha_emissive`: the sampler the six families bind their picture to.
pub(super) const PICTURE: u32 = 0x6f9e_6faf;
/// `glowtinrt` (the disc's spelling): the emissive colour the picture's alpha
/// is multiplied by. 2048's GXP copies of the same programs declare both names
/// in the clear.
pub(super) const COLOUR: u32 = 0x8f3d_0540;
/// `~crc32("SpecularTexture")`: the map `dn_diffuse_specular_emiss` multiplies its specular by.
pub(super) const SPECULAR: u32 = 0x20c3_e476;

/// `~crc32("D_Specular_A_Reflection")`: the map `d_s_n_r` multiplies its sun lobe by.
pub(super) const SPECULAR_REFLECTION: u32 = 0x68a7_41d2;

/// `0x152839b8`: the second sampler of `mt_diffuse_specular` and
/// `pb_diffusealfa4opacity_specscalar`, their `_s` map.
const S_MAP: u32 = 0x1528_39b8;
/// `~crc32("Specular")`: `track_coloured_specular`'s and its `_alpha4glow` twin's map.
const COLOURED_SPECULAR: u32 = 0xf476_bff0;
/// `Texture1`, `art2_basic`'s picture.
const ART_PICTURE: u32 = 0x3bdc_0403;

/// The sun-lobe mask a material carries: `d_s_n_r`'s `D_Specular_A_Reflection`,
/// `mt_diffuse_specular`'s and `pb_diffusealfa4opacity_specscalar`'s `_s` map, `art2_basic`'s picture or `cf_diff_spec`'s
/// `SpecularTexture` (`docs/formats/rcsmaterial.md`,
/// "The lobe masks the authored exponents need"), or `track_coloured_specular`'s `Specular`
/// ("The solar wall's specular map").
fn lobe_map(material: &rcsmodel::Material) -> Option<&str> {
    let hash = match super::emissive::family(material) {
        "mt_diffuse_specular" | "pb_diffusealfa4opacity_specscalar" => S_MAP,
        // `art2_basic` multiplies the lobe by its own picture's colour.
        "art2_basic" => ART_PICTURE,
        // The two names share their programs.
        "track_coloured_specular" | "track_coloured_specular_alpha4glow" => COLOURED_SPECULAR,
        "cf_diff_spec" | "base_diffusespecular" => SPECULAR,
        _ => SPECULAR_REFLECTION,
    };
    material
        .samplers
        .iter()
        .find(|(h, _)| *h == hash)
        .and_then(|(_, path)| path.as_deref())
}

/// Binds `d_s_n_r`'s map third and weights its specular by the map's colour, on a slot no
/// other program holds: the same entry as `dn_diffuse_specular_emiss`'s with no glow colour
/// (`docs/formats/rcsmaterial.md`, "The specular map of `d_s_n_r`"). The albedo's alpha is
/// solid there, so the generic gloss mask drew a full lobe across the road.
///
/// A slot whose third binding is its normal map (`tangent` carried) takes the map fourth, in the
/// second table returned.
pub(super) fn specular_reflection(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    textures: Textures<'_>,
    (thirds, fourths, tangent): (&TextureSlots, &TextureSlots, &[TangentFrame]),
    packed: &mut [u32],
    table: &mut Vec<Material>,
    report: &mut Report,
) -> (TextureSlots, TextureSlots) {
    let mut maps: TextureSlots = vec![None; model.materials.len()];
    let mut fourth: TextureSlots = vec![None; model.materials.len()];
    if super::isolate::specular_picture_off() {
        return (maps, fourth);
    }
    let mut decoded: std::collections::HashMap<String, Option<Arc<ModelTexture>>> =
        Default::default();
    for (slot, material) in model.materials.iter().enumerate() {
        let third_held = thirds.get(slot).is_some_and(Option::is_some);
        let bumped = tangent.get(slot).is_some_and(|t| t.carried());
        if variants.get(slot).copied().flatten().is_none()
            || (third_held && (!bumped || fourths.get(slot).is_some_and(Option::is_some)))
        {
            continue;
        }
        let Some(path) = lobe_map(material) else {
            continue;
        };
        let Some(word) = packed.get_mut(slot) else {
            continue;
        };
        // `MAD H1.xyz, D, D.wwww, lit` (block #7 `@0x39`): the solar wall's lit chevrons.
        let self_glow =
            third_held && super::emissive::family(material) == "track_coloured_specular_alpha4glow";
        let map = decoded
            .entry(path.to_string())
            .or_insert_with(|| {
                textures(&format!("/{path}"))
                    .and_then(|bytes| decode_texture(path, &bytes))
                    .map(Arc::new)
            })
            .clone();
        let layer = Material::of(Surface::PictureAlphaEmissive {
            tint: if self_glow { [1.0; 3] } else { [0.0; 3] },
            specular_map: match (third_held, self_glow) {
                (false, _) => LobeMap::Third,
                (true, false) => LobeMap::Fourth,
                (true, true) => LobeMap::FourthSelfGlow,
            },
        });
        let index = table.iter().position(|seen| *seen == layer).or_else(|| {
            (table.len() + 1 < EMISSIVE_LIMIT).then(|| {
                table.push(layer);
                table.len() - 1
            })
        });
        let index = index.and_then(|i| u32::try_from(i + 1).ok());
        let (Some(map), Some(index), 0) = (map, index, slots::material_index(*word)) else {
            super::census::claim(
                slot,
                "specular_reflection",
                super::census::Outcome::NotDrawn,
            );
            report.specular_reflection_unread += 1;
            continue;
        };
        *word |= index << slots::MATERIAL_SHIFT;
        let bound = if third_held { &mut fourth } else { &mut maps };
        bound[slot] = Some(map);
        super::census::claim(slot, "specular_reflection", super::census::Outcome::Drawn);
        report.specular_reflection_bound += 1;
    }
    (maps, fourth)
}

/// Writes each admitted material's colour into the glow table as an entry of
/// `Program::PictureAlphaEmissive` and its index into `packed`, and returns the specular maps
/// to bind third (`None` where a slot has none).
pub(super) fn alpha_emissive(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    picks: &[Pick],
    textures: Textures<'_>,
    packed: &mut [u32],
    table: &mut Vec<Material>,
    report: &mut Report,
) -> TextureSlots {
    let mut maps: TextureSlots = vec![None; model.materials.len()];
    if super::isolate::alpha_emissive_off() {
        return maps;
    }
    let mut decoded: std::collections::HashMap<String, Option<Arc<ModelTexture>>> =
        Default::default();
    let mut blobs: std::collections::HashMap<String, Option<Vec<u8>>> = Default::default();
    for (slot, material) in model.materials.iter().enumerate() {
        // The bound picture has to be the sampler the term reads.
        let bound = picks
            .get(slot)
            .and_then(|pick| pick.albedo)
            .and_then(|entry| material.samplers.get(entry))
            .map(|&(hash, _)| hash);
        if bound != Some(PICTURE) {
            continue;
        }
        let Some(variant) = variants.get(slot).copied().flatten() else {
            continue;
        };
        let Some(blob) = blobs
            .entry(material.name.clone())
            .or_insert_with(|| textures(&format!("/{}", material.name)))
            .as_ref()
        else {
            continue;
        };
        let Some(program) = Program::parse(blob, variant.fragment.offset) else {
            continue;
        };
        let Some(colour) = gated_colour(&program) else {
            continue;
        };
        let Some(word) = packed.get_mut(slot) else {
            continue;
        };
        // A slot another family's program reading holds keeps it.
        let held = slots::material_index(*word) as usize;
        let generic = held == 0
            || (*word & slots::ADD_SECOND != 0
                && table.get(held - 1).is_some_and(Material::is_picture_add));
        if !generic {
            super::census::claim(slot, "alpha_emissive", super::census::Outcome::NotDrawn);
            report.alpha_emissive_unread += 1;
            continue;
        }
        let Some(value) = material.parameters.iter().find(|p| p.hash == colour) else {
            super::census::claim(slot, "alpha_emissive", super::census::Outcome::NotDrawn);
            report.alpha_emissive_unread += 1;
            continue;
        };
        let specular = specular_map(material, &program).and_then(|path| {
            decoded
                .entry(path.to_string())
                .or_insert_with(|| {
                    textures(&format!("/{path}"))
                        .and_then(|bytes| decode_texture(path, &bytes))
                        .map(Arc::new)
                })
                .clone()
        });
        let layer = Material::of(Surface::PictureAlphaEmissive {
            tint: [value.value[0], value.value[1], value.value[2]],
            specular_map: if specular.is_some() {
                LobeMap::Third
            } else {
                LobeMap::None
            },
        });
        let index = table.iter().position(|seen| *seen == layer).or_else(|| {
            (table.len() + 1 < EMISSIVE_LIMIT).then(|| {
                table.push(layer);
                table.len() - 1
            })
        });
        let Some(index) = index.and_then(|i| u32::try_from(i + 1).ok()) else {
            super::census::claim(slot, "alpha_emissive", super::census::Outcome::NotDrawn);
            report.alpha_emissive_unread += 1;
            continue;
        };
        *word &= slots::ROLE_MASK & !slots::ADD_SECOND;
        *word |= index << slots::MATERIAL_SHIFT;
        super::census::claim(slot, "alpha_emissive", super::census::Outcome::Drawn);
        report.alpha_emissive_bound += 1;
        if let Some(map) = specular {
            maps[slot] = Some(map);
            report.alpha_emissive_specular_maps += 1;
        }
    }
    maps
}

/// The path of the `SpecularTexture` the program multiplies its specular by: the program
/// declares the sampler and fetches its unit (three lanes or more), and the material names a
/// texture for it. The switch `OAG_SPECULAR_PICTURE_OFF` leaves it unbound.
fn specular_map<'m>(material: &'m rcsmodel::Material, program: &Program) -> Option<&'m str> {
    if super::isolate::specular_picture_off() {
        return None;
    }
    let unit = program
        .declared
        .samplers
        .iter()
        .find(|&&(hash, _)| hash == SPECULAR)
        .and_then(|&(_, unit)| u8::try_from(unit).ok())?;
    program
        .instructions
        .iter()
        .any(|i| i.is_texture() && i.unit == unit && (i.mask & 0b0111).count_ones() == 3)
        .then_some(())?;
    material
        .samplers
        .iter()
        .find(|(hash, path)| *hash == SPECULAR && path.is_some())
        .and_then(|(_, path)| path.as_deref())
}

/// [`COLOUR`] when `program` multiplies it by the alpha of its [`PICTURE`]
/// fetch and accumulates.
fn gated_colour(program: &Program) -> Option<u32> {
    let unit = program
        .declared
        .samplers
        .iter()
        .find(|&&(hash, _)| hash == PICTURE)
        .and_then(|&(_, unit)| u8::try_from(unit).ok())?;
    program
        .alpha_gated_parameter(unit)
        .filter(|&hash| hash == COLOUR)
}
