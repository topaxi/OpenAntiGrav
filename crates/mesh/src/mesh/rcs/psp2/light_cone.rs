//! Omega's light shafts (`dc_lightcone`): HD's cone, [`Surface::LightCone`], with the material's
//! own `Constant1` as its scale and `EmmColour`, where it authors one, as its colour intensity.
//!
//! The pixel program is HD's law on the real vertex normal: `rgb = noise` under fog and `alpha =
//! Constant1 * noise * ramp(N.V)`, `noise` `Texture1` and `ramp` `Texture2` read at
//! `dot(N, V)` (`docs/ghidra/functions/ps4-omega-eu/lightmap-prelit.md`, "The light cone"). The
//! blend is HD's additive pair and the sRGB decode of both taps is HD's, inherited: the file
//! authors neither.

use std::collections::HashMap;

use oag_rcs::rcsmaterial::name_hash;
use oag_rcs::rcsmodel::psp2::{self, material::Material};

use crate::mesh::material::{Material as Described, Surface};

/// One admitted material: its glow-table slot and the two pictures.
pub(super) struct Cone {
    pub slot: u32,
    pub noise: String,
    pub ramp: String,
    surface: Surface,
}

#[derive(Default)]
pub(super) struct Plan(HashMap<usize, Cone>);

impl Plan {
    pub fn of(&self, material: Option<usize>) -> Option<&Cone> {
        self.0.get(&material?)
    }

    pub fn surface(&self, material: Option<usize>) -> Option<Surface> {
        self.of(material).map(|c| c.surface)
    }

    pub fn any(&self) -> bool {
        !self.0.is_empty()
    }
}

/// Admits each `dc_lightcone` of a PS4 model that authors `Constant1` and both pictures.
pub(super) fn plan(decoded: &psp2::Model, ps4: bool, emissive: &mut Vec<Described>) -> Plan {
    let mut out = Plan::default();
    if !ps4 {
        return out;
    }
    for (index, material) in decoded.materials.iter().enumerate() {
        let Some((noise, ramp, scale, intensity)) = read(material) else {
            continue;
        };
        let surface = Surface::LightCone {
            intensity,
            scale,
            gated: false,
        };
        let Some(slot) = super::emissive_add::slot_of(emissive, Described::of(surface)) else {
            continue;
        };
        out.0.insert(
            index,
            Cone {
                slot,
                noise,
                ramp,
                surface,
            },
        );
    }
    out
}

fn read(material: &Material) -> Option<(String, String, f32, [f32; 3])> {
    let file = material.name.rsplit(['/', '\\']).next()?;
    if !file.to_ascii_lowercase().starts_with("dc_lightcone") {
        return None;
    }
    let picture = |name| {
        material
            .sampler(name_hash(name))
            .filter(|p| !p.is_empty())
            .map(str::to_string)
    };
    let scale = *material.param(name_hash("Constant1"))?.first()?;
    // Talon's Junction's programs multiply the noise by it; Amphiseum's declare none.
    let intensity = material
        .param(name_hash("EmmColour"))
        .and_then(|v| Some([*v.first()?, *v.get(1)?, *v.get(2)?]))
        .unwrap_or([1.0; 3]);
    Some((picture("Texture1")?, picture("Texture2")?, scale, intensity))
}
