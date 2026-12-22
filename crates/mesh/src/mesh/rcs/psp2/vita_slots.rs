//! Vita-specific glow-table slot and unlit-emissive material classifiers.

use oag_rcs::rcsmodel::psp2::{self, lineage_blend};

use crate::mesh::material::{Material as Described, Surface};

/// The specular exponent of a Vita material drawn by `Program::VitaPhongSpecPow`, or `None` for
/// a material of another program.
///
/// Two families run the one lightmapped program (#16, the same instructions but for register
/// allocation): `fc16_phong_Alpha_normal_SpecPow`, whose exponent is the instance's `SpecPower`,
/// and the HD-lineage circuits' `diffuse_normal_specular`, whose exponent is the instance's
/// `Constant1` where the program declares it (Moa Therma: 70, or 1 on the pit and stripe
/// instances) and the program's own literal 32 elsewhere (the other seven DLC circuits)
/// (`docs/formats/2048-material-params.md`, "Moa Therma's road").
pub(super) fn phong_spec_pow_exponent(material: &psp2::material::Material) -> Option<f32> {
    const SPEC_POWER_HASH: u32 = 0x05fe_c07d;
    const CONSTANT1_HASH: u32 = 0x7611_a2d8;
    const DIFFUSE_NORMAL_SPECULAR_LITERAL: f32 = 32.0;
    let file = material.name.rsplit(['/', '\\']).next()?;
    let first = |hash| material.param(hash).and_then(|v| v.first().copied());
    if file.eq_ignore_ascii_case("fc16_phong_alpha_normal_specpow.rcsmaterial") {
        Some(first(SPEC_POWER_HASH).unwrap_or(70.0))
    } else if file.eq_ignore_ascii_case("diffuse_normal_specular.rcsmaterial") {
        Some(first(CONSTANT1_HASH).unwrap_or(DIFFUSE_NORMAL_SPECULAR_LITERAL))
    } else {
        None
    }
}

/// Assigns `Program::VitaPhongSpecPow` glow-table slots to the materials
/// [`phong_spec_pow_exponent`] admits, deduplicated by exponent.
pub(super) fn vita_phong_spec_pow_slots(
    decoded: &psp2::Model,
    ps4: bool,
    emissive: &mut Vec<crate::mesh::material::Material>,
) -> Vec<u32> {
    if ps4 {
        return Vec::new();
    }
    decoded
        .materials
        .iter()
        .map(|material| {
            let Some(spec_power) = phong_spec_pow_exponent(material) else {
                return 0;
            };
            let slot = if let Some(idx) = emissive.iter().position(|e| {
                matches!(e.surface, Surface::VitaPhongSpecPow { exponent }
                    if (exponent - spec_power).abs() < 1e-3)
            }) {
                idx + 1
            } else if emissive.len() + 1 < crate::mesh::rcs::EMISSIVE_LIMIT {
                emissive.push(Described::of(Surface::VitaPhongSpecPow {
                    exponent: spec_power,
                }));
                emissive.len()
            } else {
                return 0;
            };
            u32::try_from(slot).unwrap_or(0) << crate::mesh::slots::MATERIAL_SHIFT
        })
        .collect()
}

/// Where a Vita hull program's lobe takes its exponent from, and whether it reflects the probes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum HullProgram {
    /// Reflection, and a lobe at the circuit's exponent (`ShipSpecularScale2048`).
    CircuitPaint,
    /// Reflection, and a lobe at the material's own exponent (`SpecScale`).
    Paint,
    /// No reflection, a lobe at the material's own exponent.
    Matte,
    /// Neither: the program declares no specular uniform.
    Dull,
    /// [`Self::Paint`], and the rim of the material's own `fresnelBase`.
    Rimmed,
}

/// The program family of a hull material file
/// (`docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md`, "The HD-lineage hull").
fn hull_program(file: &str) -> Option<HullProgram> {
    const FAMILIES: [(&str, HullProgram); 10] = [
        ("2048_ship_paint_shiny_final", HullProgram::CircuitPaint),
        ("2048_ship_paint_shiny", HullProgram::Paint),
        (
            "diffuse_with_specular_from_alpha_n_vcol",
            HullProgram::Paint,
        ),
        ("diffuse_with_specular_from_alpha_n", HullProgram::Paint),
        ("2048_ship_tech", HullProgram::Matte),
        ("2048_ship_plastic", HullProgram::Matte),
        ("diffuse_vcol", HullProgram::Dull),
        // Both compile `diffuse_vcol`'s own race programs, word for word.
        ("2048_ship_paint_matt", HullProgram::Dull),
        ("detonator_diffuse_vcol", HullProgram::Dull),
        // `docs/ghidra/functions/vita-2048-eu-v104/zone-hull.md`, "The paint".
        ("zoneship01", HullProgram::Rimmed),
    ];
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    FAMILIES
        .iter()
        .find(|(family, _)| stem.eq_ignore_ascii_case(family))
        .map(|&(_, program)| program)
}

/// Assigns `Program::VitaShipPaint` glow-table slots to 2048's hull materials: `tint.x` 1 adds
/// the probes' reflection, `tint.y` is the material's own exponent (parameter `0x4232e459`, which
/// the programs take as `SpecScale`), 0 where the circuit's applies or the program has no lobe
/// (`docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md`, "The race draws the patch's
/// programs", "Tech and plastic take their own exponent" and "The HD-lineage hull"). A matte
/// material that authors no exponent gets no specular. Every one reads its gloss off the picture's
/// alpha ([`crate::mesh::slots::DEFAULT`]), opaque or not: the slot word's zero is the red lane.
pub(super) fn vita_ship_paint_slots(
    decoded: &psp2::Model,
    ps4: bool,
    emissive: &mut Vec<crate::mesh::material::Material>,
) -> Vec<u32> {
    if ps4 {
        return Vec::new();
    }
    let mut slots: Vec<((bool, u32, u32), u32)> = Vec::new();
    decoded
        .materials
        .iter()
        .map(|material| {
            let Some(file) = material.name.rsplit(['/', '\\']).next() else {
                return 0;
            };
            let Some(program) = hull_program(file) else {
                return 0;
            };
            let shiny = matches!(
                program,
                HullProgram::CircuitPaint | HullProgram::Paint | HullProgram::Rimmed
            );
            let exponent = match program {
                HullProgram::CircuitPaint | HullProgram::Dull => 0.0,
                HullProgram::Paint | HullProgram::Matte | HullProgram::Rimmed => material
                    .param(oag_rcs::rcsmaterial::SPEC_EXPONENT)
                    .and_then(|v| v.first().copied())
                    .filter(|e| e.is_finite() && *e > 0.0)
                    .unwrap_or(0.0),
            };
            let rim = (program == HullProgram::Rimmed)
                .then(|| material.param(crate::mesh::rcs::cannon_bolt::FRESNEL_BASE))
                .flatten()
                .and_then(|v| v.first().copied())
                .filter(|f| f.is_finite())
                .unwrap_or(0.0);
            let key = (shiny, exponent.to_bits(), rim.to_bits());
            if let Some((_, slot)) = slots.iter().find(|(k, _)| *k == key) {
                return *slot;
            }
            if emissive.len() + 1 >= crate::mesh::rcs::EMISSIVE_LIMIT {
                return 0;
            }
            emissive.push(Described::of(Surface::VitaShipPaint {
                shiny,
                exponent,
                rim,
            }));
            let packed = u32::try_from(emissive.len()).unwrap_or(0)
                << crate::mesh::slots::MATERIAL_SHIFT
                | crate::mesh::slots::DEFAULT;
            slots.push((key, packed));
            packed
        })
        .collect()
}

/// `~crc32("emisiveTint")`, the uniform name as the file spells it.
const EMISIVE_TINT_HASH: u32 = 0x7e05_dea4;

fn is_emistint(material: &psp2::material::Material) -> bool {
    material
        .name
        .rsplit(['/', '\\'])
        .next()
        .is_some_and(|f| f.eq_ignore_ascii_case("fc01_emissive_alpha_emistint.rcsmaterial"))
}

/// `cf_chenghou_sign`, one pair: every colour-writing fragment program is
/// `fog(VertexColour1 * T1^2)`, with no light term
/// (`docs/formats/2048-material-params.md`, "The one-pair sign").
pub(super) fn is_vertex_tinted_sign(material: &psp2::material::Material) -> bool {
    file_is(&material.name, "cf_chenghou_sign")
}

/// Assigns `Program::VitaTintedEmissive` glow-table slots to 2048's `fc01_emissive_Alpha_EmisTint`
/// materials, deduplicated by `emisiveTint` (a material that authors no tint gets no slot), and
/// one slot to the signs that take their tint from the vertex.
pub(super) fn vita_emistint_slots(
    decoded: &psp2::Model,
    ps4: bool,
    emissive: &mut Vec<crate::mesh::material::Material>,
) -> Vec<u32> {
    if ps4 {
        return Vec::new();
    }
    decoded
        .materials
        .iter()
        .enumerate()
        .map(|(index, material)| {
            let per_vertex = is_vertex_tinted_sign(material);
            let tint = if per_vertex {
                [1.0; 3]
            } else if is_emistint(material) {
                let Some(tint) = material.param(EMISIVE_TINT_HASH).filter(|v| v.len() >= 3) else {
                    return 0;
                };
                [tint[0], tint[1], tint[2]]
            } else {
                return 0;
            };
            let slot = if let Some(idx) = emissive.iter().position(|e| {
                matches!(e.surface, Surface::VitaTintedEmissive { tint: seen, per_vertex: seen_vertex }
                    if seen.map(f32::to_bits) == tint.map(f32::to_bits) && seen_vertex == per_vertex)
            }) {
                idx + 1
            } else if emissive.len() + 1 < crate::mesh::rcs::EMISSIVE_LIMIT {
                emissive.push(Described::of(Surface::VitaTintedEmissive { tint, per_vertex }));
                emissive.len()
            } else {
                return 0;
            };
            crate::mesh::rcs::census::claim(
                index,
                "emistint",
                crate::mesh::rcs::census::Outcome::Drawn,
            );
            u32::try_from(slot).unwrap_or(0) << crate::mesh::slots::MATERIAL_SHIFT
        })
        .collect()
}

/// Per material, [`crate::mesh::slots::DEFAULT`] (the first picture's alpha as the surface's
/// coverage) where 2048's own fragment programs say the picture's alpha is it: an alpha test
/// whose program tests the diffuse texel's alpha and `kill`s (`oag_rcs::gxp::alpha_kill`), or a
/// blend whose programs all output that alpha (`oag_rcs::gxp::output_alpha`). Else 0, and 0 too
/// for a blend on our chosen equation whose picture is solid.
///
/// The slot word's default reads the red lane, which a canopy's, a fence's or a graffiti's
/// picture does not carry its cut-out in (`docs/formats/2048-material-params.md`, "The alpha
/// test reads the diffuse alpha" and "A blended surface covers by its own output alpha"). Omega's
/// builder gives every material the alpha lane already.
pub(super) fn vita_alpha_lane_slots(
    decoded: &psp2::Model,
    ps4: bool,
    pictures: &mut super::Pictures,
    textures: &mut dyn FnMut(&str) -> Option<Vec<u8>>,
) -> Vec<u32> {
    use psp2::material::Mode;
    // Per material file: whether its alpha test `kill`s on the diffuse alpha, and the sampler
    // whose alpha its blend programs output.
    let mut kills: std::collections::HashMap<&str, bool> = std::collections::HashMap::new();
    let mut outputs: std::collections::HashMap<&str, Option<u32>> =
        std::collections::HashMap::new();
    let mut solid: std::collections::HashMap<&str, bool> = std::collections::HashMap::new();
    decoded
        .materials
        .iter()
        .map(|material| {
            let name = material.name.as_str();
            let covers = match material.mode().filter(|_| !ps4) {
                Some(Mode::AlphaTest) => *kills.entry(name).or_insert_with(|| {
                    // The crowd `kill`s on a sample it takes itself, which the reader of
                    // prefetched texels cannot see.
                    samples_own_alpha(name)
                        || textures(name)
                            .is_some_and(|f| oag_rcs::gxp::alpha_kill::kills_on_diffuse_alpha(&f))
                }),
                Some(Mode::Blended) => {
                    let sampler = *outputs.entry(name).or_insert_with(|| {
                        use oag_rcs::gxp::output_alpha as alpha;
                        let file = textures(name)?;
                        // These read their sheet through coordinates they compute.
                        alpha::output_alpha_sampler(&file)
                            .or_else(|| {
                                is_team_decal(name)
                                    .then(|| alpha::output_alpha_sampler_with_caster(&file))?
                            })
                            .or_else(|| {
                                samples_own_alpha(name)
                                    .then(|| alpha::output_alpha_sampler_dependent(&file))?
                            })
                            .map(|s| oag_rcs::rcsmaterial::name_hash(&s))
                    });
                    // Only where that sampler is the picture this draw binds.
                    let picture = sampler
                        .and_then(|hash| material.sampler(hash))
                        .filter(|&p| material.diffuse_texture() == Some(p));
                    // A picture authored solid under our chosen alpha-over would turn the
                    // surface solid, and the equation the original blends it with is unread.
                    picture.is_some_and(|picture| {
                        lineage_blend::inherited(name).is_some()
                            || !*solid
                                .entry(picture)
                                .or_insert_with(|| solid_picture(picture, pictures, textures))
                    })
                }
                _ => false,
            };
            if covers {
                crate::mesh::slots::DEFAULT
            } else {
                0
            }
        })
        .collect()
}

/// Whether every texel of the picture at `path` authors alpha 255, its decode kept in
/// `pictures` for the draws that bind it, so the build reads the file once. A file this
/// cannot read or decode is not solid.
fn solid_picture(
    path: &str,
    pictures: &mut super::Pictures,
    textures: &mut dyn FnMut(&str) -> Option<Vec<u8>>,
) -> bool {
    let solid_texels = |texture: &crate::mesh::ModelTexture| match &texture.texels {
        crate::mesh::Texels::Rgba8(rgba) => {
            Some(rgba.as_chunks::<4>().0.iter().all(|t| t[3] == u8::MAX))
        }
        _ => None,
    };
    if let Some(Ok((texture, _))) = pictures.get(path)
        && let Some(solid) = solid_texels(texture)
    {
        return solid;
    }
    let Some((texture, form)) =
        textures(path).and_then(|blob| super::decode_texture_form(path, &blob))
    else {
        return false;
    };
    let solid = solid_texels(&texture) == Some(true);
    pictures.entry(path.to_string()).or_insert_with(|| {
        let texture = crate::mesh::texture_offer::offer(texture);
        Ok((std::sync::Arc::new(texture), form))
    });
    solid
}

/// The slot bits [`vita_alpha_lane_slots`] gave `material`.
pub(super) fn lane(slots: &[u32], material: Option<usize>) -> u32 {
    material.and_then(|m| slots.get(m)).copied().unwrap_or(0)
}

/// Whether a material is `sign_emissive_glow`, the start gantry's and the advert hoardings' quad,
/// on 2048 and on Omega. Every program of either title that samples the picture draws it under fog
/// and reads no vertex colour, lightmap or light, while the meshes can carry a black `NOVAColor` or
/// a near-black lightmap (`docs/formats/rcsmaterial.md`, "2048's `sign_emissive_glow`").
pub(super) fn is_sign_glow(material: &psp2::material::Material) -> bool {
    material
        .name
        .rsplit(['/', '\\'])
        .next()
        .is_some_and(|file| file.eq_ignore_ascii_case("sign_emissive_glow.rcsmaterial"))
}

/// Whether a Vita material is an unlit emissive surface (`fc01_emissive_simple`,
/// `fc01_video_emissive`, `fc01_emissive_Alpha_EmisTint`,
/// `fc01_effects_vscroll_emissive_alpha_glow`, `2048_Ship_Lights`, `videoscreen_*` or
/// `zonefc01_video_emissive`) whose fragment program skips ambient and sun. The Zone screen's
/// `ZoneMode2048` program is the race screen's word for word
/// (`docs/formats/2048-material-params.md`, "The Zone screens").
pub(super) fn is_vita_unlit_emissive(material: &psp2::material::Material) -> bool {
    let Some(file) = material.name.rsplit(['/', '\\']).next() else {
        return false;
    };
    let lower = file.to_ascii_lowercase();
    lower == "fc01_emissive_simple.rcsmaterial"
        || lower == "fc01_video_emissive.rcsmaterial"
        || lower == "zonefc01_video_emissive.rcsmaterial"
        || lower == "fc01_emissive_alpha_emistint.rcsmaterial"
        || lower == "2048_ship_lights.rcsmaterial"
        || lower == "animlights.rcsmaterial"
        || lower == "cf_chenghou_sign.rcsmaterial"
        || lower == "fc01_effects_vscroll_emissive_alpha_glow.rcsmaterial"
        || (lower.starts_with("videoscreen_") && lower.ends_with(".rcsmaterial"))
}

/// `basicalpha`, the HD-lineage hulls' decals and team lettering: its lit programs all output the
/// picture's alpha beside the shadow map's caster
/// (`docs/ghidra/functions/vita-2048-eu-v104/zone-hull.md`, "The lettering").
fn is_team_decal(name: &str) -> bool {
    file_is(name, "basicalpha")
}

/// Whether the material path `name` is the file `<stem>.rcsmaterial`.
fn file_is(name: &str, stem: &str) -> bool {
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
    (file.rsplit_once('.')).is_some_and(|(own, _)| own.eq_ignore_ascii_case(stem))
}

/// The families whose programs sample their sheet at coordinates they compute and cover by that
/// sample's alpha: the flipbook and the five more the reader pins
/// (`docs/formats/2048-material-params.md`, "The flags cover by their own alpha").
fn samples_own_alpha(name: &str) -> bool {
    let stem = name.rsplit('/').next().unwrap_or(name).to_ascii_lowercase();
    super::glow::is_flipbook(name)
        || matches!(
            stem.trim_end_matches(".rcsmaterial"),
            "fc08_effects_crowd"
                | "hd_bombfire_bloomring"
                | "hd_leachbeam_bloomring"
                | "hd_missile_explosion_lightrays_glow"
                | "cf_glow_tube"
        )
}

#[cfg(test)]
mod tests {
    use oag_rcs::rcsmaterial::name_hash;
    use oag_rcs::rcsmodel::psp2::material::{Material, Param};

    use super::*;

    fn material(file: &str, params: &[(&str, f32)]) -> Material {
        Material {
            name: format!("data/art/published/dlc1/environments/moa_therma/materials/{file}"),
            technique: None,
            textures: Vec::new(),
            lightmap: None,
            params: params
                .iter()
                .map(|&(n, v)| Param {
                    hash: name_hash(n),
                    bits: vec![v.to_bits()],
                })
                .collect(),
            samplers: Vec::new(),
            state: Some(124),
        }
    }

    #[test]
    fn a_zone_circuits_screen_is_unlit_like_the_race_screen() {
        let screen = Material {
            name: "data/art/published/environments/shared/objectlibrary/materials/ZoneMaterials/\
                   zonefc01_video_emissive.rcsmaterial"
                .to_string(),
            ..material("", &[])
        };
        assert!(is_vita_unlit_emissive(&screen));
        let lambert = material("zonefc06_lambert_emissive.rcsmaterial", &[]);
        assert!(!is_vita_unlit_emissive(&lambert));
    }

    #[test]
    fn diffuse_normal_specular_runs_program_40_with_constant1_or_the_literal() {
        let moa = material(
            "diffuse_normal_specular.rcsmaterial",
            &[("Constant1", 70.0)],
        );
        assert_eq!(phong_spec_pow_exponent(&moa), Some(70.0));
        let sol = material("diffuse_normal_specular.rcsmaterial", &[]);
        assert_eq!(phong_spec_pow_exponent(&sol), Some(32.0));
        let fc16 = material(
            "fc16_phong_Alpha_normal_SpecPow.rcsmaterial",
            &[("SpecPower", 50.0)],
        );
        assert_eq!(phong_spec_pow_exponent(&fc16), Some(50.0));
        let other = material("diffuse_normal_specular_emmissive.rcsmaterial", &[]);
        assert_eq!(phong_spec_pow_exponent(&other), None);
    }
}
