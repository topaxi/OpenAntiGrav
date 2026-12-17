//! Omega's glowing weapon bodies, drawn by the programs their materials hold.
//!
//! `oag_rcs::gcn::weapon_glow` says which program a material's file computes; this files one
//! glow-table entry for it, [`PROGRAM_WEAPON_GLOW`] with the program's number beside it, and
//! `shaders/weapon_glow.wesl` answers the pixel whole. The clocks are the draw's: `AlphaAnim`,
//! `V_Anim`, `Shockwave_scalar` and `UV_offset` are the model's own clock, `time` the scene's.
//! `docs/rendering/hd-unlit-programs.md`, "The weapon glows on Omega".
//!
//! 2048 ships the same materials on its own programs and raises none of these bodies in its own
//! events (`docs/ghidra/functions/vita-2048-eu-v104/weapon-models.md`, "The bodies only an
//! HD-lineage mode builds"), so its programs are read on that page and not drawn.

use oag_rcs::gcn::{RampClock, WeaponGlow};
use oag_rcs::rcsmaterial::name_hash;
use oag_rcs::rcsmodel::psp2::{self, SubMesh, material::Material};

use super::Report;
use crate::mesh::rcs::{EMISSIVE_LIMIT, Textures, census};
use crate::mesh::{Emissive, PROGRAM_WEAPON_GLOW, slots};

/// The entry's second lane: which program `shaders/weapon_glow.wesl` runs.
fn number(glow: WeaponGlow) -> f32 {
    match glow {
        WeaponGlow::PlasmaHead => 1.0,
        WeaponGlow::Ball => 2.0,
        WeaponGlow::BombFire => 3.0,
        WeaponGlow::BombShock => 4.0,
        WeaponGlow::BombHalo => 5.0,
        WeaponGlow::Ramp(RampClock::Model) => 6.0,
        WeaponGlow::Ramp(RampClock::Scene) => 7.0,
        WeaponGlow::PlasmaRing => 8.0,
        WeaponGlow::PlasmaHalo => 9.0,
    }
}

/// The program's entry: `Constant1` in `scale` and `Speed` in `offset`, each where its program
/// declares it. `None` where the material authors no value for one its program reads.
fn entry(glow: WeaponGlow, material: &Material) -> Option<Emissive> {
    let authored = |name: &str| material.param(name_hash(name))?.first().copied();
    let (constant, speed) = match glow {
        WeaponGlow::PlasmaHead | WeaponGlow::BombFire => (authored("Constant1")?, 0.0),
        WeaponGlow::BombHalo => (1.0, authored("Speed")?),
        _ => (1.0, 0.0),
    };
    Some(Emissive {
        tint: [1.0; 3],
        offset: speed,
        scale: constant,
        rate: 0.0,
        program: [PROGRAM_WEAPON_GLOW, number(glow)],
    })
}

/// The weapon glow each material draws, and its glow-table slot.
#[derive(Default)]
pub(super) struct Plan(Vec<Option<(WeaponGlow, u32)>>);

/// Files an entry for each PS4 material whose program reads as a weapon glow.
pub(super) fn plan(
    decoded: &psp2::Model,
    ps4: bool,
    emissive: &mut Vec<Emissive>,
    textures: Textures<'_>,
    report: &mut Report,
) -> Plan {
    if !ps4 {
        return Plan::default();
    }
    let drawn = |(index, material): (usize, &Material)| {
        let glow = oag_rcs::gcn::weapon_glow(&textures(&material.name)?)?;
        let slot = entry(glow, material).and_then(|entry| {
            let at = emissive.iter().position(|e| *e == entry).or_else(|| {
                (emissive.len() + 1 < EMISSIVE_LIMIT).then(|| {
                    emissive.push(entry);
                    emissive.len() - 1
                })
            })?;
            u32::try_from(at + 1).ok()
        });
        let outcome = match slot {
            Some(_) => census::Outcome::Drawn,
            None => census::Outcome::NotDrawn,
        };
        census::claim(index, "weapon_glow", outcome);
        report.weapon_glow_materials += usize::from(slot.is_some());
        report.weapon_glow_unread += usize::from(slot.is_none());
        Some((glow, slot?))
    };
    Plan(decoded.materials.iter().enumerate().map(drawn).collect())
}

impl Plan {
    fn of(&self, material: Option<usize>) -> Option<(WeaponGlow, u32)> {
        *self.0.get(material?)?
    }

    /// The entry's number in the vertex's slot word, 0 for any other material.
    pub(super) fn role(&self, material: Option<usize>) -> u32 {
        self.of(material)
            .map_or(0, |(_, slot)| slot << slots::MATERIAL_SHIFT)
    }

    /// `(colour, sun_mask)` of a vertex whose program reads baked colours: the Bomb's and the
    /// Plasma's rings take `VertexColour1.rgb` and `VertexColour2.a`, the Plasma's halo
    /// `VertexColour1.rgb * VertexColour1.a`.
    pub(super) fn vertex(&self, submesh: &SubMesh, i: usize) -> Option<([f32; 4], f32)> {
        let (glow, _) = self.of(submesh.material)?;
        let unit = |c: &[u8; 4]| c.map(|v| f32::from(v) / 255.0);
        let first = || submesh.colours.get(i).map(unit);
        match glow {
            WeaponGlow::BombShock | WeaponGlow::PlasmaRing => {
                let [r, g, b, _] = first()?;
                let [.., a] = submesh.ps4_vertex_colour2.get(i).map(unit)?;
                Some(([r, g, b, 1.0], a))
            }
            WeaponGlow::PlasmaHalo => {
                let [r, g, b, a] = first()?;
                Some(([r * a, g * a, b * a, 1.0], 1.0))
            }
            _ => None,
        }
    }
}
