//! 2048's magstrip wave, the fragment-clocked `mageffect*` materials.
//!
//! All three carry HD's magstrip inputs under the same names (`Emiss_Mask`, `Wave`, `UVScale`,
//! the engine `time`) and read the wave at `uv * UVScale + time`, but square both pictures
//! (`docs/formats/2048-material-params.md`, "The magstrip wave"). Read off the fragment programs,
//! `e` the emissive picture and `w` the wave, both squared, `a` the emissive alpha:
//!
//! - `mageffect08` and `mageffect08_floor`: HD's dodge, `e / (1 - mix(e, w, a) * Colour)`.
//! - `mageffect_modded`: `e + mix(e, w * (1, 1, 0), a)`; no `Colour`.
//!
//! The result is added after the light and before the fog, which is HD's `mag_wave` shader
//! branch with the lineage code in the entry's second lane.

use std::sync::Arc;

use oag_rcs::rcsmodel::psp2::{self, material::Material};

use super::Report;
use crate::mesh::material::{Material as Described, Surface, WaveCombine, slot_word};
use crate::mesh::rcs::Textures;
use crate::mesh::rcs::mag_wave::{COLOUR, EMISSIVE_SAMPLER, SCALE, WAVE_SAMPLER};
use crate::mesh::{ModelTexture, slots};

/// `mageffect_modded`'s wave tint, a literal of its programs (`sa`, `(1.0, 0.0)` read as
/// `.xxyz`).
const MODDED_TINT: [f32; 3] = [1.0, 1.0, 0.0];

/// One admitted material: its vertex bits and its two pictures.
struct Wave {
    role: u32,
    emissive: Arc<ModelTexture>,
    wave: Arc<ModelTexture>,
}

/// Per material, the wave it binds.
#[derive(Default)]
pub(super) struct Plan {
    waves: Vec<Option<Wave>>,
}

impl Plan {
    fn of(&self, material: Option<usize>) -> Option<&Wave> {
        self.waves.get(material?)?.as_ref()
    }

    pub fn any(&self) -> bool {
        self.waves.iter().any(Option::is_some)
    }

    /// The vertex bits: the wave's role and its glow-table entry; `0` for any other.
    pub fn role(&self, material: Option<usize>) -> u32 {
        self.of(material).map_or(0, |w| w.role)
    }

    /// The emissive picture, for the third binding.
    pub fn emissive(&self, material: Option<usize>) -> Option<&Arc<ModelTexture>> {
        self.of(material).map(|w| &w.emissive)
    }

    /// The wave picture, for the fourth binding.
    pub fn wave(&self, material: Option<usize>) -> Option<&Arc<ModelTexture>> {
        self.of(material).map(|w| &w.wave)
    }
}

/// The combine and tint of a magstrip material, by its file.
fn combine(material: &Material) -> Option<(WaveCombine, [f32; 3])> {
    match super::refraction::file_stem(material)
        .to_ascii_lowercase()
        .as_str()
    {
        "mageffect08" | "mageffect08_floor" => {
            let c = material.param(COLOUR)?;
            Some((WaveCombine::Squared, [*c.first()?, *c.get(1)?, *c.get(2)?]))
        }
        "mageffect_modded" => Some((WaveCombine::SquaredAdd, MODDED_TINT)),
        _ => None,
    }
}

/// Admits each magstrip material whose two pictures decode. A file whose programs are GCN
/// (`ps4`) keeps its still picture: the law was read off the Vita programs only.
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
        out.waves.push(None);
        let Some((combine, colour)) = combine(material) else {
            continue;
        };
        let path = |hash| material.sampler(hash).filter(|p| !p.is_empty());
        let (Some(e_path), Some(w_path), Some(scale)) = (
            path(EMISSIVE_SAMPLER),
            path(WAVE_SAMPLER),
            material.param(SCALE).and_then(|v| v.first().copied()),
        ) else {
            report.magstrip_unread += 1;
            crate::mesh::rcs::census::claim(
                at,
                "magstrip",
                crate::mesh::rcs::census::Outcome::NotDrawn,
            );
            continue;
        };
        let mut picture = |path: &str| {
            cache
                .entry(path.to_string())
                .or_insert_with(|| super::picture_memo::picture(path, textures, report))
                .clone()
        };
        let pictures = (picture(e_path), picture(w_path));
        let entry = Described::of(Surface::MagWave {
            colour,
            floor: 0.0,
            scale,
            looped: false,
            combine,
        })
        .at(1.0);
        let index = emissive.iter().position(|seen| *seen == entry).or_else(|| {
            (emissive.len() + 1 < crate::mesh::rcs::EMISSIVE_LIMIT).then(|| {
                emissive.push(entry);
                emissive.len() - 1
            })
        });
        let (Some(e), Some(w), Some(slot)) = (
            pictures.0,
            pictures.1,
            index.and_then(|i| u32::try_from(i + 1).ok()),
        ) else {
            report.magstrip_unread += 1;
            crate::mesh::rcs::census::claim(
                at,
                "magstrip",
                crate::mesh::rcs::census::Outcome::NotDrawn,
            );
            continue;
        };
        out.waves[at] = Some(Wave {
            role: slot_word::roles(&entry) | (slot << slots::MATERIAL_SHIFT),
            emissive: e,
            wave: w,
        });
        report.magstrip_bound += 1;
        crate::mesh::rcs::census::claim(at, "magstrip", crate::mesh::rcs::census::Outcome::Drawn);
    }
    out
}
