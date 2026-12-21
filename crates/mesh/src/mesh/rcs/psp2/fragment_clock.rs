//! 2048's materials whose fragment program moves a picture with the engine `time`.
//!
//! Read off the fragment programs (`docs/formats/2048-material-params.md`, "The magstrip wave"
//! and "The scrolling glow"). Each admitted material takes a glow-table entry, and up to a third
//! and a fourth binding beside its picture.
//!
//! **The magstrips** (`mageffect*`): HD's magstrip inputs under the same names, the wave read at
//! `uv * UVScale + time`, both pictures squared first.
//!
//! - `mageffect08`, `mageffect08_floor`: HD's dodge, `e / (1 - mix(e, w, a) * Colour)`.
//! - `mageffect_modded`: `e + mix(e, w * (1, 1, 0), a)`; no `Colour`.
//!
//! **The scrolling glow** (`scroller_glow_v3`, `_v4`): the colour picture `B` is read at
//! `(Streak * (0.1 u + time * U_offest_per_second), v + time * V_offest_per_second)`, the drawn
//! picture is `Multiply`, and the output is `c * (light + 2)` with `c = Multiply^2 * B^2` (`_v4`)
//! or `Multiply^2 * H.a * screen(H^2, B^2)`, `H` the `Hexagon` picture at `uv * (UTile, VTile)`
//! (`_v3`).

use std::sync::Arc;

use oag_rcs::rcsmaterial::name_hash;
use oag_rcs::rcsmodel::psp2::{self, material::Material};

use super::Report;
use crate::mesh::material::{Material as Described, Surface, WaveCombine, slot_word};
use crate::mesh::rcs::Textures;
use crate::mesh::rcs::mag_wave::{COLOUR, EMISSIVE_SAMPLER, SCALE, WAVE_SAMPLER};
use crate::mesh::{ModelTexture, slots};

/// `mageffect_modded`'s wave tint, a literal of its programs (`sa`, `(1.0, 0.0)` read as
/// `.xxyz`).
const MODDED_TINT: [f32; 3] = [1.0, 1.0, 0.0];

/// One admitted material: its vertex bits and what it binds beside (or instead of) its picture.
struct Admitted {
    role: u32,
    picture: Option<String>,
    third: Arc<ModelTexture>,
    fourth: Option<Arc<ModelTexture>>,
}

/// Per material, what it binds.
#[derive(Default)]
pub(super) struct Plan {
    admitted: Vec<Option<Admitted>>,
}

impl Plan {
    fn of(&self, material: Option<usize>) -> Option<&Admitted> {
        self.admitted.get(material?)?.as_ref()
    }

    pub fn any(&self) -> bool {
        self.admitted.iter().any(Option::is_some)
    }

    /// The vertex bits: the role and the glow-table entry; `0` for any other material.
    pub fn role(&self, material: Option<usize>) -> u32 {
        self.of(material).map_or(0, |a| a.role)
    }

    /// The picture the draw binds in place of the material's own choice.
    pub fn picture(&self, material: Option<usize>) -> Option<&str> {
        self.of(material)?.picture.as_deref()
    }

    pub fn third(&self, material: Option<usize>) -> Option<&Arc<ModelTexture>> {
        self.of(material).map(|a| &a.third)
    }

    pub fn fourth(&self, material: Option<usize>) -> Option<&Arc<ModelTexture>> {
        self.of(material)?.fourth.as_ref()
    }
}

/// What an admitted material reads before its pictures are decoded.
struct Reads<'m> {
    surface: Surface,
    picture: Option<&'m str>,
    third: &'m str,
    fourth: Option<&'m str>,
    speed: f32,
}

fn sampler<'m>(material: &'m Material, name: &str) -> Option<&'m str> {
    material.sampler(name_hash(name)).filter(|p| !p.is_empty())
}

fn scalar(material: &Material, name: &str) -> Option<f32> {
    material.param(name_hash(name))?.first().copied()
}

fn magstrip<'m>(material: &'m Material, stem: &str) -> Option<Option<Reads<'m>>> {
    let (combine, colour) = match stem {
        "mageffect08" | "mageffect08_floor" => (WaveCombine::Squared, None),
        "mageffect_modded" => (WaveCombine::SquaredAdd, Some(MODDED_TINT)),
        _ => return None,
    };
    let reads = || {
        let colour = match colour {
            Some(c) => c,
            None => {
                let c = material.param(COLOUR)?;
                [*c.first()?, *c.get(1)?, *c.get(2)?]
            }
        };
        let path = |hash| material.sampler(hash).filter(|p| !p.is_empty());
        Some(Reads {
            surface: Surface::MagWave {
                colour,
                floor: 0.0,
                scale: *material.param(SCALE)?.first()?,
                looped: false,
                combine,
            },
            picture: None,
            third: path(EMISSIVE_SAMPLER)?,
            fourth: Some(path(WAVE_SAMPLER)?),
            speed: 1.0,
        })
    };
    Some(reads())
}

fn scroller<'m>(material: &'m Material, stem: &str) -> Option<Option<Reads<'m>>> {
    let hexagon = match stem {
        "scroller_glow_v3" => true,
        "scroller_glow_v4" => false,
        _ => return None,
    };
    let reads = || {
        let tile = if hexagon {
            [
                scalar(material, "UTileValue")?,
                scalar(material, "VTileValue")?,
            ]
        } else {
            [1.0, 1.0]
        };
        Some(Reads {
            surface: Surface::ScrollerGlow {
                rate: [
                    scalar(material, "U_offest_per_second")?,
                    scalar(material, "V_offest_per_second")?,
                ],
                streak: scalar(material, "Streak")?,
                tile,
                hexagon,
            },
            picture: Some(sampler(material, "Multiply")?),
            third: sampler(material, "BaseColour")?,
            fourth: if hexagon {
                Some(sampler(material, "Hexagon")?)
            } else {
                None
            },
            speed: 0.0,
        })
    };
    Some(reads())
}

/// `None` for a material no rule names; `Some(None)` for a named one that does not author what
/// its program reads.
fn reads(material: &Material) -> Option<Option<Reads<'_>>> {
    let stem = super::refraction::file_stem(material).to_ascii_lowercase();
    magstrip(material, &stem).or_else(|| scroller(material, &stem))
}

/// Admits each material whose pictures decode. A file whose programs are GCN (`ps4`) keeps its
/// still picture: the laws were read off the Vita programs only.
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
    let mut cache: std::collections::HashMap<String, Option<Arc<ModelTexture>>> =
        std::collections::HashMap::new();
    for (at, material) in decoded.materials.iter().enumerate() {
        out.admitted.push(None);
        let Some(named) = reads(material) else {
            continue;
        };
        let mut picture = |path: &str| {
            cache
                .entry(path.to_string())
                .or_insert_with(|| super::picture_memo::picture(path, textures, report))
                .clone()
        };
        let admitted = named.and_then(|r| {
            let third = picture(r.third)?;
            let fourth = match r.fourth {
                Some(path) => Some(picture(path)?),
                None => None,
            };
            let entry = Described::of(r.surface).at(r.speed);
            let index = emissive
                .iter()
                .position(|seen| *seen == entry)
                .or_else(|| {
                    (emissive.len() + 1 < crate::mesh::rcs::EMISSIVE_LIMIT).then(|| {
                        emissive.push(entry);
                        emissive.len() - 1
                    })
                })?;
            Some(Admitted {
                role: slot_word::roles(&entry)
                    | (u32::try_from(index + 1).ok()? << slots::MATERIAL_SHIFT),
                picture: r.picture.map(str::to_string),
                third,
                fourth,
            })
        });
        let outcome = if admitted.is_some() {
            report.fragment_clock_bound += 1;
            crate::mesh::rcs::census::Outcome::Drawn
        } else {
            report.fragment_clock_unread += 1;
            crate::mesh::rcs::census::Outcome::NotDrawn
        };
        crate::mesh::rcs::census::claim(at, "fragment_clock", outcome);
        out.admitted[at] = admitted;
    }
    out
}
