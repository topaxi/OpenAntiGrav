//! Omega's `glass_reflect_opacity` panes: the picture lit, plus the circuit's sky cube through
//! one minus the picture's alpha, which is also the pane's own alpha.
//!
//! The law is `docs/rendering/hd-track-tone.md`, "Omega's `glass_reflect_opacity` programs":
//!
//! ```text
//! rgb   = fog(T.rgb * light + (1 - T.a) * W * sky(R; lod) + (1 - T.a) * spec)
//! alpha = T.a                                      (drawn SrcAlpha/OneMinusSrcAlpha)
//! ```
//!
//! | family | `W` | `R`, `lod` | `spec` |
//! | --- | --- | --- | --- |
//! | `glass_reflect_opacity`, `_castshipshadows` | 1 | vertex normal, 0 | none |
//! | `_fresnel_n` | `Min + Scale (1 - N.V)^Power` | mapped normal, `2 * Blur` | none |
//! | `_fresnel_nocull` | `ReflectivityStrength` times that | mapped normal, `2 * Blur` | `SpecStrength` lobe |
//!
//! The sky is [`super::sky_reflection`]'s map on the scene's sky binding. The entry is the
//! scenery-glass one HD's programs use ([`WINDOW_REFLECTION_RATE`]), and the two Fresnel
//! families take two more behind it under `Program::OmegaGlassFresnel`:
//!
//! | entry | tint | offset |
//! | --- | --- | --- |
//! | 0 | `W`'s scale, `Mode::Reflective`'s flags | 0 |
//! | 1 | `Min`, `Scale`, `Power` | `2 * ReflectivityBlur` |
//! | 2 | `SpecStrength`, `SpecPower` | |
//!
//! PS4 only: 2048's two circuits that ship the name declare no reflection sampler.

use oag_rcs::rcsmodel::psp2::{self, material::Material};

use super::{Report, normal_map};
use crate::mesh::material::{Material as Described, Reflection, Surface, encode};
use crate::mesh::rcs::window_glass::Mode;
use crate::mesh::{Emissive, slots};

/// `~crc32("Texture1")`: the pane's picture and coverage.
const TEXTURE1: u32 = 0x3bdc_0403;

/// The parameters the Fresnel families read, by hash.
const REFLECTIVITY_MIN: u32 = 0x20ea_500d;
const REFLECTIVITY_SCALE: u32 = 0x9164_3095;
const REFLECTIVITY_POWER: u32 = 0xd6a8_14b1;
const REFLECTIVITY_BLUR: u32 = 0x3704_9fda;
const REFLECTIVITY_STRENGTH: u32 = 0xd6c9_5600;
const SPEC_STRENGTH: u32 = 0x2920_cd2d;
const SPEC_POWER: u32 = 0x05fe_c07d;

/// Which program a material's file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Plain,
    Fresnel,
    FresnelSpecular,
}

/// What [`plan`] counted, in materials, for the load report.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Census {
    /// Materials drawn through the pane law.
    pub bound: usize,
    /// Of those, the ones with a Fresnel weight.
    pub fresnel: usize,
    /// Materials of the family left to the generic reading (a missing picture, parameter or
    /// normal map, a slot another family holds, or a full glow table).
    pub unread: usize,
}

impl Census {
    /// A clause for [`Report::describe`], empty when no material of the family is there.
    pub fn describe(&self) -> String {
        if self.bound + self.unread == 0 {
            return String::new();
        }
        format!(
            "; {} reflective glass material(s) show the sky cube through their picture's alpha ({} with a Fresnel weight, {} left to the generic reading)",
            self.bound, self.fresnel, self.unread
        )
    }
}

/// Per material, the glow-table slot (entry index plus one) it names.
#[derive(Default)]
pub(super) struct Plan {
    slots: Vec<Option<u32>>,
}

impl Plan {
    /// The vertex bits that select this material's entry; `0` for any other.
    pub(super) fn role(&self, material: Option<usize>) -> u32 {
        material
            .and_then(|m| self.slots.get(m).copied().flatten())
            .map_or(0, |slot| slot << slots::MATERIAL_SHIFT)
    }
}

fn kind(material: &Material) -> Option<Kind> {
    let stem = material.name.rsplit(['/', '\\']).next()?;
    let stem = stem.trim_suffix(".rcsmaterial").to_ascii_lowercase();
    match stem.as_str() {
        "glass_reflect_opacity" | "glass_reflect_opacity_castshipshadows" => Some(Kind::Plain),
        "glass_reflect_opacity_fresnel_n" => Some(Kind::Fresnel),
        "glass_reflect_opacity_fresnel_nocull" => Some(Kind::FresnelSpecular),
        _ => None,
    }
}

/// The glow-table entries of a material, `None` when a parameter it reads is missing.
fn entries(material: &Material, kind: Kind) -> Option<Vec<Emissive>> {
    let p = |hash| material.param(hash)?.first().copied();
    let row = |tint, offset| {
        encode::row(&Described::of(Surface::Constants {
            tint,
            offset,
            scale: 0.0,
        }))
    };
    let [pane, gate] = Mode::Reflective.flags();
    let layer = |weight| {
        encode::row(&Described::of(Surface::Lit).reflecting(Reflection::Window {
            weight,
            mode: [pane, gate],
            glow: false,
            specular_bound: false,
        }))
    };
    if kind == Kind::Plain {
        return Some(vec![layer(1.0)]);
    }
    let specular = kind == Kind::FresnelSpecular;
    let strength = if specular {
        p(REFLECTIVITY_STRENGTH)?
    } else {
        1.0
    };
    let lobe = if specular {
        [p(SPEC_STRENGTH)?, p(SPEC_POWER)?, 0.0]
    } else {
        [0.0; 3]
    };
    Some(vec![
        encode::row(
            &Described::of(Surface::Lit).reflecting(Reflection::FresnelWindow {
                weight: strength,
                mode: [pane, gate],
            }),
        ),
        row(
            [
                p(REFLECTIVITY_MIN)?,
                p(REFLECTIVITY_SCALE)?,
                p(REFLECTIVITY_POWER)?,
            ],
            2.0 * p(REFLECTIVITY_BLUR)?,
        ),
        row(lobe, 0.0),
    ])
}

/// Admits each pane material, writing its entries into `emissive`. `taken` says which materials
/// another family already claimed.
pub(super) fn plan(
    decoded: &psp2::Model,
    (ps4, normals): (bool, &normal_map::Plan),
    taken: &[bool],
    emissive: &mut Vec<Emissive>,
    report: &mut Report,
) -> Plan {
    let mut out = Plan {
        slots: vec![None; decoded.materials.len()],
    };
    if !ps4 {
        return out;
    }
    for (index, material) in decoded.materials.iter().enumerate() {
        let Some(kind) = kind(material) else {
            continue;
        };
        let pictured = material.sampler(TEXTURE1).is_some_and(|p| !p.is_empty());
        let mapped = kind == Kind::Plain || normals.of(Some(index)).is_some();
        let rows = entries(material, kind)
            .filter(|_| pictured && mapped && !taken.get(index).copied().unwrap_or(false));
        let at = rows.and_then(|rows| {
            let n = rows.len();
            emissive
                .windows(n)
                .position(|w| w == rows.as_slice())
                .or_else(|| {
                    (emissive.len() + n < crate::mesh::rcs::EMISSIVE_LIMIT).then(|| {
                        emissive.extend(rows);
                        emissive.len() - n
                    })
                })
        });
        let slot = at.and_then(|at| u32::try_from(at + 1).ok());
        let outcome = if slot.is_some() {
            crate::mesh::rcs::census::Outcome::Drawn
        } else {
            crate::mesh::rcs::census::Outcome::NotDrawn
        };
        crate::mesh::rcs::census::claim(index, "glass_reflect_opacity", outcome);
        report.glass_reflect_opacity.bound += usize::from(slot.is_some());
        report.glass_reflect_opacity.fresnel += usize::from(slot.is_some() && kind != Kind::Plain);
        report.glass_reflect_opacity.unread += usize::from(slot.is_none());
        out.slots[index] = slot;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_rcs::rcsmaterial::name_hash;

    #[test]
    fn the_hashes_are_the_names() {
        assert_eq!(TEXTURE1, name_hash("Texture1"));
        assert_eq!(REFLECTIVITY_MIN, name_hash("ReflectivityMin"));
        assert_eq!(REFLECTIVITY_SCALE, name_hash("ReflectivityScale"));
        assert_eq!(REFLECTIVITY_POWER, name_hash("ReflectivityPower"));
        assert_eq!(REFLECTIVITY_BLUR, name_hash("ReflectivityBlur"));
        assert_eq!(REFLECTIVITY_STRENGTH, name_hash("ReflectivityStrength"));
        assert_eq!(SPEC_STRENGTH, name_hash("SpecStrength"));
        assert_eq!(SPEC_POWER, name_hash("SpecPower"));
    }

    #[test]
    fn only_the_read_programs_are_admitted() {
        let named = |stem: &str| {
            kind(&Material {
                name: format!("x/materials/{stem}.rcsmaterial"),
                technique: None,
                textures: Vec::new(),
                lightmap: None,
                params: Vec::new(),
                samplers: Vec::new(),
                state: None,
            })
        };
        assert_eq!(named("Glass_reflect_opacity"), Some(Kind::Plain));
        assert_eq!(
            named("glass_reflect_opacity_CastShipShadows"),
            Some(Kind::Plain)
        );
        assert_eq!(
            named("Glass_reflect_opacity_Fresnel_N"),
            Some(Kind::Fresnel)
        );
        assert_eq!(
            named("Glass_reflect_opacity_Fresnel_Nocull"),
            Some(Kind::FresnelSpecular)
        );
        assert_eq!(named("glass_reflect_opacity_normal"), None);
        assert_eq!(named("glass_reflect_opacity_glow"), None);
        assert_eq!(named("glass_reflect"), None);
    }
}
