//! A circuit's own pads as 2048's and Omega's `.rcsmodel` holds them, and which of them a build
//! leaves out.
//!
//! The two containers name no pad class: a pad is a submesh on a pad material, or a shape the
//! artists named `speedup_pad` or `weapon_pad`, drawn in the world pass with everything else.
//! HD's pads are named by `.vex` nodes and built apart (`super::super::pads`).

use oag_rcs::rcsmodel::psp2;

use oag_vex::pads::PadSet;

use super::Report;

/// Which of a circuit's own pad submeshes a build leaves out. A left-out submesh keeps its
/// empty draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HidePads {
    /// Every pad is drawn.
    #[default]
    None,
    /// The weapon pads, for a race with weapons off: the original neither draws nor arms them
    /// (`oag_race::Mode::weapons_enabled`). Speed pads stay.
    Weapon,
    /// Speed and weapon pads, for a race that draws its own pad model in their place.
    All,
    /// The weapon pads of a set the race's `m_activeWeaponPads` leaves off, read off the shape
    /// name as the trigger side reads the node's ([`oag_vex::pads::PadSet::armed`]).
    Unarmed(u8),
    /// [`Self::Unarmed`], and every speed pad with it: an event whose `m_options` switches the
    /// speed pads off (`docs/gameplay/pickups.md`, "2048's pad sets"). A mask of `0b1111`
    /// hides the speed pads alone.
    SpeedAndUnarmed(u8),
    /// Everything but the speed and weapon pads, and the textures no pad binds are not read:
    /// the build that lends a circuit's pads to a track file.
    AllButPads,
}

impl HidePads {
    pub(super) fn hides(self, decoded: &psp2::Model, submesh: &psp2::SubMesh) -> bool {
        match self {
            Self::None => false,
            Self::Weapon => is_weapon_pad(decoded, submesh),
            Self::All => is_circuit_pad(decoded, submesh),
            Self::AllButPads => !is_circuit_pad(decoded, submesh),
            Self::Unarmed(mask) => is_unarmed(decoded, submesh, mask),
            Self::SpeedAndUnarmed(mask) => {
                is_unarmed(decoded, submesh, mask)
                    || is_circuit_pad(decoded, submesh) && !is_weapon_pad(decoded, submesh)
            }
        }
    }
}

impl HidePads {
    /// Under [`Self::AllButPads`], drops every other submesh and the texture names of every
    /// material no pad is drawn with, before anything plans or decodes them.
    pub(super) fn strip(self, decoded: &mut psp2::Model) {
        if self != Self::AllButPads {
            return;
        }
        let mut submeshes = std::mem::take(&mut decoded.submeshes);
        submeshes.retain(|submesh| is_circuit_pad(decoded, submesh));
        for (index, material) in decoded.materials.iter_mut().enumerate() {
            if !submeshes.iter().any(|s| s.material == Some(index)) {
                material.textures.clear();
            }
        }
        decoded.submeshes = submeshes;
    }
}

fn is_unarmed(decoded: &psp2::Model, submesh: &psp2::SubMesh, mask: u8) -> bool {
    is_weapon_pad(decoded, submesh)
        && !oag_vex::pads::PadSet::of_name(&shape_of(decoded, submesh)).armed(mask)
}

/// One glow-table entry a weapon pad's light bars draw from, and whose pad it is.
#[derive(Debug, Clone, PartialEq)]
pub struct PadBar {
    /// The entry's glow-table slot (`Model::materials[slot - 1]`), whose `pad_bars` names the
    /// pad's [`PadClass`]. A model's bar entries are consecutive slots.
    pub slot: u32,
    /// The pad's shape name, lower case.
    pub shape: String,
    /// The middle of the picture's bounds, in the circuit's space.
    pub centre: [f32; 3],
    /// The trigger this picture belongs to, matched at load; `None` until then.
    pub trigger: Option<PadTrigger>,
}

/// A weapon pad's place in the race's trigger lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PadTrigger {
    /// Index into the armed pads, the list the race's refresh timers run over.
    pub armed: u32,
    /// Index among the circuit's authored pads, which no weapon pad mask shifts.
    pub authored: u32,
}

/// The glow-table entry each (material, pad) of weapon pad draws its bars from: the material's
/// own emissive add, copied once per pad so each pad can be recoloured on its own.
#[derive(Default)]
pub(super) struct PadBars {
    /// `(material, mesh object, slot)`.
    slots: Vec<(usize, usize, u32)>,
}

impl PadBars {
    /// Copies an entry per pad for every drawn weapon pad whose material draws an add, and lists
    /// them in `bars`. A full table leaves the pad on the material's own entry and says so.
    ///
    /// **Plan it last**: the pads take what the other planners leave, and their entries are
    /// consecutive so one write a frame covers them.
    pub(super) fn plan(
        decoded: &psp2::Model,
        adds: &super::emissive_add::Plan,
        hide_pads: HidePads,
        emissive: &mut Vec<crate::mesh::material::Material>,
        bars: &mut Vec<PadBar>,
        report: &mut Report,
    ) -> Self {
        let mut out = Self::default();
        // Each entry's picture, `(lo, hi)`, beside `out.slots`.
        let mut bounds: Vec<([f32; 3], [f32; 3])> = Vec::new();
        let first = bars.len();
        for submesh in &decoded.submeshes {
            if !is_weapon_pad(decoded, submesh) || hide_pads.hides(decoded, submesh) {
                continue;
            }
            let (Some(material), Some(mesh), Some(add)) =
                (submesh.material, submesh.mesh, adds.of(submesh.material))
            else {
                continue;
            };
            let grow = |(lo, hi): &mut ([f32; 3], [f32; 3])| {
                for p in &submesh.positions {
                    for a in 0..3 {
                        lo[a] = lo[a].min(p[a]);
                        hi[a] = hi[a].max(p[a]);
                    }
                }
            };
            if let Some(at) = out
                .slots
                .iter()
                .position(|&(m, o, _)| m == material && o == mesh)
            {
                grow(&mut bounds[at]);
                continue;
            }
            let Some(entry) = emissive.get(add.slot as usize - 1).copied() else {
                continue;
            };
            let shape = shape_of(decoded, submesh);
            let entry = crate::mesh::material::Material {
                pad_bars: Some(PadSet::of_name(&shape).class),
                ..entry
            };
            if emissive.len() + 1 >= crate::mesh::rcs::EMISSIVE_LIMIT {
                report.pad_bars_unheld += 1;
                continue;
            }
            emissive.push(entry);
            crate::mesh::rcs::census::claim(
                material,
                "pad_bars",
                crate::mesh::rcs::census::Outcome::Drawn,
            );
            let slot = u32::try_from(emissive.len()).unwrap_or(0);
            out.slots.push((material, mesh, slot));
            let mut picture = ([f32::MAX; 3], [f32::MIN; 3]);
            grow(&mut picture);
            bounds.push(picture);
            bars.push(PadBar {
                slot,
                shape,
                centre: [0.0; 3],
                trigger: None,
            });
        }
        for (bar, (lo, hi)) in bars[first..].iter_mut().zip(&bounds) {
            bar.centre = std::array::from_fn(|a| (lo[a] + hi[a]) * 0.5);
        }
        out
    }

    fn slot(&self, material: usize, mesh: usize) -> Option<u32> {
        self.slots
            .iter()
            .find(|(m, o, _)| *m == material && *o == mesh)
            .map(|&(_, _, slot)| slot)
    }

    /// The vertex bits for `submesh` where it is a weapon pad with an entry of its own.
    pub(super) fn role(&self, submesh: &psp2::SubMesh) -> Option<u32> {
        self.slot(submesh.material?, submesh.mesh?)
            .map(|slot| slot << crate::mesh::slots::MATERIAL_SHIFT)
    }
}

/// The material file's name without its path, extension, case or the PS4 Pro `_1`/`_2` suffix.
pub(super) fn material_stem(name: &str) -> String {
    let leaf = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(name)
        .to_ascii_lowercase();
    let stem = leaf.trim_suffix(".rcsmaterial");
    stem.strip_suffix("_1")
        .or_else(|| stem.strip_suffix("_2"))
        .unwrap_or(stem)
        .to_string()
}

/// Whether a material file is one of the circuit's own pads: `weapon_pads`, `speed_pads` or
/// `speedup_material`.
fn is_circuit_pad_material(name: &str) -> bool {
    matches!(
        material_stem(name).as_str(),
        "weapon_pads" | "speed_pads" | "speedup_material"
    )
}

fn material_of<'a>(decoded: &'a psp2::Model, submesh: &psp2::SubMesh) -> Option<&'a str> {
    submesh
        .material
        .and_then(|m| decoded.materials.get(m))
        .map(|m| m.name.as_str())
}

fn shape_of(decoded: &psp2::Model, submesh: &psp2::SubMesh) -> String {
    submesh
        .mesh
        .and_then(|m| decoded.scene.meshes.get(m))
        .map_or_else(String::new, |m| m.name.to_ascii_lowercase())
}

/// Whether a submesh is one of the circuit's own pads: on a pad material, or a shape the artists
/// named `speedup_pad` or `weapon_pad` (Omega's HD-lineage circuits draw a speed pad on
/// `diffuse_normal_specular_emmissive`, the start-line material, under a shape of that name).
#[must_use]
pub fn is_circuit_pad(decoded: &psp2::Model, submesh: &psp2::SubMesh) -> bool {
    let shape = shape_of(decoded, submesh);
    material_of(decoded, submesh).is_some_and(is_circuit_pad_material)
        || shape.contains("speedup_pad")
        || shape.contains("weapon_pad")
}

/// Whether a submesh is one of the circuit's own **weapon** pads.
///
/// **The shape name wins over the material**: Omega's `zone_1` to `zone_4` circuits draw their
/// speed pads, shapes named `speedup_pad`, on `weapon_pads.rcsmaterial`.
#[must_use]
pub fn is_weapon_pad(decoded: &psp2::Model, submesh: &psp2::SubMesh) -> bool {
    let shape = shape_of(decoded, submesh);
    weapon_pad_by_name(material_of(decoded, submesh).unwrap_or_default(), &shape)
}

fn weapon_pad_by_name(material: &str, shape: &str) -> bool {
    shape.contains("weapon_pad")
        || (material_stem(material) == "weapon_pads" && !shape.contains("speedup_pad"))
}

#[cfg(test)]
mod tests {
    use super::{is_circuit_pad_material, weapon_pad_by_name};
    use oag_vex::pads::{PadClass, PadSet};

    #[test]
    fn the_class_is_read_offensive_first() {
        let of = |shape: &str| PadSet::of_name(shape).class;
        assert_eq!(
            of("wohdtrack_weapon_pad_offensive_2shape"),
            PadClass::Offensive
        );
        assert_eq!(
            of("wohdtrack_weapon_pad_elim_offensive_2shape"),
            PadClass::Offensive
        );
        assert_eq!(
            of("wohdtrack_weapon_pad_elim_defensive_2shape"),
            PadClass::Defensive
        );
        assert_eq!(
            of("tracksurface:weapon_pad_wohdtrack_010shape"),
            PadClass::Other
        );
    }

    #[test]
    fn pad_materials_match_in_any_case_separator_and_suffix() {
        for name in [
            "data/environments/x/materials/weapon_pads.rcsmaterial",
            "Data\\Environments2048\\x\\Materials\\Speed_Pads.rcsmaterial",
            "materials/Speedup_Material.rcsmaterial",
            "materials/weapon_pads_1.rcsmaterial",
            "materials/WEAPON_PADS_2.rcsmaterial",
        ] {
            assert!(is_circuit_pad_material(name), "{name}");
        }
        for name in [
            "materials/diffuse_normal_specular_emmissive.rcsmaterial",
            "materials/diffuse_normal_specular_emmissive_alpha.rcsmaterial",
            "materials/chevron_facing_material.rcsmaterial",
            "materials/speed_pads_extra.rcsmaterial",
        ] {
            assert!(!is_circuit_pad_material(name), "{name}");
        }
    }

    #[test]
    fn a_speedup_shape_on_the_weapon_pad_material_is_not_a_weapon_pad() {
        let material = "materials/weapon_pads.rcsmaterial";
        assert!(weapon_pad_by_name(material, "weapon_pad_3shape"));
        assert!(weapon_pad_by_name(material, "polysurface12"));
        assert!(!weapon_pad_by_name(
            material,
            "wohdtrack_speedup_pad_4shape"
        ));
        assert!(weapon_pad_by_name(
            "materials/diffuse.rcsmaterial",
            "wohdtrack_weapon_pad_4shape"
        ));
        assert!(!weapon_pad_by_name(
            "materials/speed_pads.rcsmaterial",
            "wohdtrack_speedup_pad_4shape"
        ));
    }
}
