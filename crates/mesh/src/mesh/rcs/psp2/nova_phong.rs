//! 2048's lightmapped Phong law with a normal map, and the material files that compile it.
//!
//! One program, by register allocation apart, in every file of [`FAMILIES`]
//! (`docs/formats/2048-material-params.md`, "The files that compile the program-40 law"):
//!
//! ```text
//! light = nova + sun (1 - s.w) mask sat(N.L) + s.w sat(R.L) lm
//! rgb   = fog(light D^2 + E + sun_specular T G mask sat(R.L)^p)
//! ```
//!
//! What a file chooses is the exponent `p` (a uniform, or the program's literal), the specular
//! tint `T` (a uniform, or one), the gloss `G` (the picture's alpha, or a specular picture's
//! square) and the emissive `E` (none, a picture's square, or `D^2 D.a`). The picture a file adds
//! to the diffuse and the normal map rides the fourth binding, and the exponent the vertex's
//! specular lane: the glow table has no row to spare on a circuit with a hundred weapon pads.

use std::sync::Arc;

use oag_display::scene_store::SceneStore;
use oag_rcs::rcsmaterial::name_hash;
use oag_rcs::rcsmodel::psp2::{self, material::Material};

use super::{Report, picture_memo};
use crate::mesh::ModelTexture;
use crate::mesh::material::{Material as Described, PhongPicture, Surface};
use crate::mesh::rcs::Textures;
use crate::mesh::rcs::census::{self, Outcome};
use crate::mesh::rcs::picture_tint::tinted;

/// The exponent every program without a uniform for it carries as literal word 2.
const LITERAL_EXPONENT: f32 = 32.0;

/// One material file of the law, by the names its own fragment program declares.
struct Family {
    file: &'static str,
    colour: &'static str,
    /// The sampler decoded `2x - 1`, where the program declares one.
    normal: Option<&'static str>,
    exponent: Option<&'static str>,
    tint: Option<&'static str>,
    /// The hash of the sampler on the fourth binding and what the program does with it.
    fourth: Option<(u32, PhongPicture)>,
}

/// `~crc32("EmissiveMap")`.
const EMISSIVE_MAP: u32 = 0x19d1_66c1;
/// `~crc32("EmissiveTexture")`.
const EMISSIVE_TEXTURE: u32 = 0xb1f2_a176;
/// `~crc32("Specular")`.
const SPECULAR: u32 = 0xf476_bff0;
/// `~crc32("Emissive")`.
const SCROLLED_GLOW: u32 = 0xfa79_b1cd;
/// `~crc32("REFECT_TEXTURE")`, the file's own spelling.
const REFLECTION: u32 = 0xc6b8_6da8;

/// The blended strip beside a road: its programs output the normal map's alpha
/// (`docs/formats/2048-material-params.md`, "The run-off strip covers by its normal map").
const RUN_OFF: &str = "fc16_phong_alpha_tintspec_normal_alpha_alpha_specpow";

const FAMILIES: &[Family] = &[
    Family {
        file: "fc16_phong_alpha_normal_specpow",
        colour: "DiffuseMap",
        normal: Some("NormalMap"),
        exponent: Some("SpecPower"),
        tint: None,
        fourth: None,
    },
    Family {
        file: "fc16_phong_alphaspec_normal_emissive",
        colour: "DiffuseMap",
        normal: Some("NormalMap"),
        exponent: Some("SpecPower"),
        tint: None,
        fourth: Some((EMISSIVE_MAP, PhongPicture::Glow)),
    },
    Family {
        file: "fc18_phong_alpha_tintspec_normal_specpow",
        colour: "DiffuseMap",
        normal: Some("NormalMap"),
        exponent: Some("SpecPower"),
        tint: Some("SpecTint"),
        fourth: None,
    },
    Family {
        file: RUN_OFF,
        colour: "DiffuseMap",
        normal: Some("NormalMap"),
        exponent: Some("SpecPower"),
        tint: Some("SpecTint"),
        fourth: None,
    },
    Family {
        file: "diffuse_normal_specular",
        colour: "Texture1",
        normal: Some("Texture2"),
        exponent: Some("Constant1"),
        tint: None,
        fourth: None,
    },
    Family {
        file: "01_normal_diffuse_specularonalpha",
        colour: "Texture1",
        normal: Some("Texture2"),
        exponent: None,
        tint: None,
        fourth: None,
    },
    Family {
        file: "dc_diffusenormalspecular",
        colour: "Diffuse_SpecularInAlpha",
        normal: Some("NormalTexture"),
        exponent: Some("Constant1"),
        tint: None,
        fourth: None,
    },
    Family {
        file: "diffuse_normal_specularnew",
        colour: "diff_SpcFromAlpha",
        normal: Some("norm"),
        exponent: None,
        tint: None,
        fourth: None,
    },
    Family {
        file: "track_surface",
        colour: "DiffuseTexture",
        normal: Some("NormalTexture"),
        exponent: Some("SpecularPower"),
        tint: Some("SpecularColour"),
        fourth: Some((EMISSIVE_TEXTURE, PhongPicture::Glow)),
    },
    Family {
        file: "track_surface_no_emissive",
        colour: "DiffuseTexture",
        normal: Some("NormalTexture"),
        exponent: Some("SpecularPower"),
        tint: Some("SpecularColour"),
        fourth: None,
    },
    Family {
        file: "track_wall",
        colour: "DiffuseTexture",
        normal: Some("NormalTexture"),
        exponent: Some("SpecularPower"),
        tint: Some("SpecularColour"),
        fourth: None,
    },
    // Amphiseum's own file under the same name, another program.
    Family {
        file: "track_wall",
        colour: "Texture1",
        normal: Some("Texture2"),
        exponent: None,
        tint: None,
        fourth: Some((EMISSIVE_TEXTURE, PhongPicture::Glow)),
    },
    Family {
        file: "track_coloured_specular",
        colour: "Diffuse",
        normal: Some("Normal"),
        exponent: None,
        tint: None,
        fourth: Some((SPECULAR, PhongPicture::Specular)),
    },
    Family {
        file: "track_coloured_specular_alpha4glow",
        colour: "Texture1",
        normal: Some("NormalMap"),
        exponent: None,
        tint: None,
        fourth: Some((SPECULAR, PhongPicture::SpecularAlphaGlow)),
    },
];

/// Tech De Ra's files of the law without a normal map or the `s.w` terms
/// (`docs/formats/2048-material-params.md`, "Tech De Ra's own programs"), under names no other
/// circuit's model carries.
const PLAIN_FAMILIES: &[Family] = &[
    Family {
        file: "fc16_effects_cg_reflection",
        colour: "DiffuseTexture",
        normal: None,
        exponent: None,
        tint: None,
        fourth: Some((REFLECTION, PhongPicture::Mirror)),
    },
    Family {
        file: "lambert_spec_mult",
        colour: "Texture1",
        normal: None,
        exponent: Some("Constant1"),
        tint: Some("SpecMult"),
        fourth: None,
    },
    Family {
        file: "lambert_spec_mult_scroll",
        colour: "Texture1",
        normal: None,
        exponent: Some("SpecPower"),
        tint: Some("SpecMult"),
        fourth: Some((SCROLLED_GLOW, PhongPicture::Glow)),
    },
    Family {
        file: "tech_de_ra_emissive",
        colour: "Texture1",
        normal: None,
        exponent: None,
        tint: None,
        fourth: None,
    },
];

/// The program key of Amphiseum's own `track_wall`: the name is shared with another program.
const AMPHISEUM_WALL_KEY: u64 = 0x4643_cef5_dd6e_0cdc;

/// Whether a material read as Amphiseum's wall compiles that wall's program, `key`.
fn runs_its_program(material: &Material, key: Option<u64>) -> bool {
    !family(material).is_some_and(|f| f.file == "track_wall" && f.colour == "Texture1")
        || key == Some(AMPHISEUM_WALL_KEY)
}

/// The family of a material, where the material binds the normal map its program declares: a file
/// name another circuit reuses for another program names other samplers.
fn family(material: &Material) -> Option<&'static Family> {
    let stem = super::circuit_pads::material_stem(&material.name);
    FAMILIES
        .iter()
        .chain(PLAIN_FAMILIES)
        .filter(|f| stem.eq_ignore_ascii_case(f.file))
        .find(|f| (material.sampler(name_hash(f.normal.unwrap_or(f.colour)))).is_some())
}

/// The hash of the sampler `material`'s program decodes `2x - 1`, where it is of this law.
pub(super) fn normal_sampler(material: &Material) -> Option<u32> {
    family(material)?.normal.map(name_hash)
}

/// The picture `material`'s program squares as its colour: a file may list its normal map first.
pub(super) fn colour(material: &Material) -> Option<&str> {
    material.sampler(name_hash(family(material)?.colour))
}

/// The exponent and glow-table row a material of the law draws with, and its fourth picture.
fn reading(material: &Material) -> Option<(f32, Surface, Option<&str>)> {
    let family = family(material)?;
    let param = |name: Option<&str>| material.param(name_hash(name?));
    let exponent = param(family.exponent)
        .and_then(|v| v.first().copied())
        .unwrap_or(LITERAL_EXPONENT);
    let tint = match param(family.tint).as_deref() {
        Some([r, g, b, ..]) => [*r, *g, *b],
        _ => [1.0; 3],
    };
    let fourth = family
        .fourth
        .and_then(|(sampler, role)| Some((material.sampler(sampler)?, role)));
    let picture = match family.file {
        "tech_de_ra_emissive" => PhongPicture::SelfGlow,
        "lambert_spec_mult_scroll" => PhongPicture::ScrolledGlow {
            stretch: *param(Some("Ustretch"))?.first()?,
            rate: *param(Some("Time_Mult"))?.first()?,
        },
        RUN_OFF => PhongPicture::NormalAlphaCovers,
        _ => fourth.map_or(PhongPicture::None, |(_, role)| role),
    };
    let surface = Surface::VitaPhongSpecPow {
        tint,
        picture,
        shadow_lobe: family.normal.is_some(),
    };
    Some((exponent, surface, fourth.map(|(path, _)| path)))
}

/// The colour the scrolled picture is multiplied by, baked into it.
fn glow_tint(material: &Material) -> Option<[f32; 3]> {
    if family(material)?.file != "lambert_spec_mult_scroll" {
        return None;
    }
    let value = material.param(name_hash("EmissiveMult"))?;
    Some([*value.first()?, *value.get(1)?, *value.get(2)?])
}

/// Per material, the glow-table bits and the fourth picture.
#[derive(Default)]
pub(super) struct Plan {
    slots: Vec<u32>,
    exponents: Vec<Option<f32>>,
    fourths: Vec<Option<Arc<ModelTexture>>>,
}

impl Plan {
    /// The vertex bits that select `material`'s glow-table entry; `0` for one not of the law.
    pub(super) fn role(&self, material: Option<usize>) -> u32 {
        material
            .and_then(|m| self.slots.get(m))
            .copied()
            .unwrap_or(0)
    }

    /// The `specular_exponent` lane of `material`'s vertices; `lane` for one not of the law.
    pub(super) fn exponent(&self, material: Option<usize>, lane: f32) -> f32 {
        material
            .and_then(|m| *self.exponents.get(m)?)
            .unwrap_or(lane)
    }

    pub(super) fn fourth(&self, material: Option<usize>) -> Option<&Arc<ModelTexture>> {
        self.fourths.get(material?)?.as_ref()
    }

    pub(super) fn any_fourth(&self) -> bool {
        self.fourths.iter().any(Option::is_some)
    }
}

/// Gives each material of the law its row in `emissive`, one per distinct reading. A material
/// whose fourth picture does not decode draws the law without that picture's term, and is counted
/// not drawn. Empty on a PS4 model, whose programs are another compile.
pub(super) fn plan(
    decoded: &psp2::Model,
    ps4: bool,
    emissive: &mut Vec<Described>,
    textures: Textures<'_>,
    report: &mut Report,
) -> Plan {
    let mut out = Plan::default();
    if ps4 {
        return out;
    }
    let mut pictures: std::collections::HashMap<(&str, [u32; 3]), Option<Arc<ModelTexture>>> =
        std::collections::HashMap::new();
    for (index, material) in decoded.materials.iter().enumerate() {
        out.slots.push(0);
        out.fourths.push(None);
        out.exponents.push(None);
        let Some((exponent, mut surface, path)) = reading(material) else {
            continue;
        };
        if !runs_its_program(
            material,
            super::emissive_add::program_of(material, textures),
        ) {
            continue;
        }
        let glow = glow_tint(material);
        let fourth = path.and_then(|path| {
            pictures
                .entry((path, glow.unwrap_or([1.0; 3]).map(f32::to_bits)))
                .or_insert_with(|| {
                    let picture = picture_memo::picture(path, textures, report)?;
                    match glow {
                        Some(tint) => tinted(&picture, tint, SceneStore::Squared).map(Arc::new),
                        None => Some(picture),
                    }
                })
                .clone()
        });
        let missing = path.is_some() && fourth.is_none();
        if missing && let Surface::VitaPhongSpecPow { picture, .. } = &mut surface {
            *picture = PhongPicture::None;
        }
        let Some(slot) = super::emissive_add::slot_of(emissive, Described::of(surface)) else {
            census::claim(index, "nova_phong", Outcome::NotDrawn);
            continue;
        };
        out.slots[index] = slot << crate::mesh::slots::MATERIAL_SHIFT;
        out.fourths[index] = fourth;
        out.exponents[index] = Some(exponent);
        let outcome = if missing {
            Outcome::NotDrawn
        } else {
            Outcome::Drawn
        };
        census::claim(index, "nova_phong", outcome);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_rcs::rcsmodel::psp2::material::Param;

    fn material(file: &str, samplers: &[&str], params: &[(&str, &[f32])]) -> Material {
        Material {
            name: format!("x/materials/{file}.rcsmaterial"),
            technique: None,
            textures: Vec::new(),
            lightmap: None,
            params: params
                .iter()
                .map(|(n, v)| Param {
                    hash: name_hash(n),
                    bits: v.iter().map(|f| f.to_bits()).collect(),
                })
                .collect(),
            samplers: samplers
                .iter()
                .map(|n| (name_hash(n), format!("{n}.gxt")))
                .collect(),
            state: None,
        }
    }

    #[test]
    fn a_road_takes_its_own_exponent_and_specular_colour() {
        let road = material(
            "Track_Surface",
            &["DiffuseTexture", "NormalTexture"],
            &[
                ("SpecularPower", &[70.0, 0.0]),
                ("SpecularColour", &[1.0, 0.5, 0.25, 0.0]),
            ],
        );
        assert_eq!(normal_sampler(&road), Some(name_hash("NormalTexture")));
        let (exponent, surface, fourth) = reading(&road).unwrap();
        assert_eq!(fourth, None);
        assert_eq!(exponent, 70.0);
        assert_eq!(
            surface,
            Surface::VitaPhongSpecPow {
                tint: [1.0, 0.5, 0.25],
                picture: PhongPicture::None,
                shadow_lobe: true,
            }
        );
    }

    #[test]
    fn the_colour_is_named_when_the_normal_map_is_listed_first() {
        let wall = material(
            "track_coloured_specular_alpha4glow",
            &["NormalMap", "Specular", "Texture1"],
            &[],
        );
        assert_eq!(colour(&wall), Some("Texture1.gxt"));
    }

    #[test]
    fn chenghous_road_takes_the_law_with_the_literal_exponent() {
        let road = material(
            "diffuse_normal_specularNEW",
            &["diff_SpcFromAlpha", "lightmap", "norm"],
            &[],
        );
        assert_eq!(normal_sampler(&road), Some(name_hash("norm")));
        assert_eq!(colour(&road), Some("diff_SpcFromAlpha.gxt"));
        let (exponent, _, fourth) = reading(&road).unwrap();
        assert_eq!((exponent, fourth), (32.0, None));
    }

    #[test]
    fn a_file_name_on_another_program_is_not_admitted() {
        assert!(reading(&material("track_surface", &["Texture1", "Texture2"], &[])).is_none());
    }

    #[test]
    fn amphiseums_wall_is_admitted_by_its_program() {
        let wall = material("track_wall", &["Texture1", "Texture2"], &[]);
        assert!(runs_its_program(&wall, Some(AMPHISEUM_WALL_KEY)));
        assert!(!runs_its_program(&wall, Some(1)));
        assert!(!runs_its_program(&wall, None));
    }

    #[test]
    fn amphiseums_wall_takes_its_emissive_picture_and_the_literal_exponent() {
        let wall = material(
            "track_wall",
            &["EmissiveTexture", "Texture1", "Texture2"],
            &[],
        );
        assert_eq!(colour(&wall), Some("Texture1.gxt"));
        let (exponent, surface, fourth) = reading(&wall).unwrap();
        assert_eq!((exponent, fourth), (32.0, Some("EmissiveTexture.gxt")));
        assert_eq!(
            surface,
            Surface::VitaPhongSpecPow {
                tint: [1.0; 3],
                picture: PhongPicture::Glow,
                shadow_lobe: true,
            }
        );
    }

    #[test]
    fn a_coloured_specular_takes_the_literal_exponent_and_its_picture() {
        let wall = material(
            "track_coloured_specular",
            &["Diffuse", "Normal", "Specular"],
            &[],
        );
        let (exponent, surface, fourth) = reading(&wall).unwrap();
        assert_eq!(fourth, Some("Specular.gxt"));
        assert_eq!(exponent, 32.0);
        assert_eq!(
            surface,
            Surface::VitaPhongSpecPow {
                tint: [1.0; 3],
                picture: PhongPicture::Specular,
                shadow_lobe: true,
            }
        );
    }
}
