//! The materials a Quake's wave lifts on 2048 and Omega.
//!
//! The Vita's `.rcsmaterial` files ship a `wo.VBE.StaticQuake` vertex program beside the
//! `StaticTransform` one, and Omega's ship it too: a vertex program binding the wave's
//! `quakePointA`. The program's arithmetic is not decoded on either; `quake.wesl` runs HD's over
//! the same four uniforms (`docs/ghidra/functions/ps3-hdfury-eu/quake.md`, "2048 and Omega").
//!
//! Every circuit material ships the program, so the material does not choose. The shape does:
//! both titles' track pass picks `StaticQuake` for a static mesh object flagged as road
//! (`TrackPass_FilterSubmesh`; the same page, "Which chunks lift"). Whether the material ships the
//! program is still read off its own file, since the pair must exist to be drawn.

use oag_rcs::gcn::Stage;
use oag_rcs::rcsmodel::psp2;
use oag_rcs::rcsmodel::psp2::nodes::MeshObject;
use oag_rcs::{gcn, gxp};

use super::{Report, road};
use crate::mesh::rcs::Textures;

/// The uniform of the wave's first edge point.
const WAVE: &str = "quakePointA";

/// Which material slots ship a vertex program that reads the wave.
#[derive(Default)]
pub(super) struct Plan {
    lifted: Vec<bool>,
}

/// Whether the original draws a mesh object with the `StaticQuake` vertex class.
fn is_lifted(object: &MeshObject) -> bool {
    object.is_static() && road::is_flagged_road(&object.name)
}

fn reads_the_wave(file: &[u8], ps4: bool) -> bool {
    if ps4 {
        gcn::scan(file).iter().any(|(_, program)| {
            program.as_ref().is_ok_and(|p| {
                p.stage == Stage::Vertex
                    && p.reflection
                        .as_ref()
                        .is_ok_and(|r| r.constants.iter().any(|c| c.name == WAVE))
            })
        })
    } else {
        gxp::programs(file).iter().any(|(_, program)| {
            program
                .as_ref()
                .is_ok_and(|p| !p.is_fragment() && p.parameter(WAVE).is_some())
        })
    }
}

/// Reads each material file once.
pub(super) fn plan(
    decoded: &psp2::Model,
    ps4: bool,
    textures: Textures<'_>,
    report: &mut Report,
) -> Plan {
    let mut by_file: std::collections::HashMap<&str, bool> = std::collections::HashMap::new();
    let lifted: Vec<bool> = decoded
        .materials
        .iter()
        .map(|material| {
            *by_file.entry(material.name.as_str()).or_insert_with(|| {
                textures(&material.name).is_some_and(|blob| reads_the_wave(&blob, ps4))
            })
        })
        .collect();
    report.quake_lifted_materials += lifted.iter().filter(|l| **l).count();
    Plan { lifted }
}

impl Plan {
    /// `GpuVertex::quake` of a vertex of `material` on the mesh object `object`.
    pub(super) fn flag(&self, material: Option<usize>, object: Option<&MeshObject>) -> f32 {
        let lifted = object.is_some_and(is_lifted)
            && material.is_some_and(|m| self.lifted.get(m).copied().unwrap_or(false));
        f32::from(u8::from(lifted))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(name: &str, flags: u16) -> MeshObject {
        MeshObject {
            name: name.to_owned(),
            name_hash: 0,
            vex_hash: 0,
            node: None,
            flags,
            submesh_records: Vec::new(),
            sphere: None,
        }
    }

    #[test]
    fn a_static_shape_named_wohdtrack_lifts_and_the_rest_of_the_road_model_does_not() {
        const STATIC: u16 = 0x0101;
        for road in [
            "tracksurface:wohdtrack_0022Shape",
            "trackpart02:WOHDTrack_12Shape",
            "weapon_pad_wohdtrack_016Shape",
        ] {
            assert!(is_lifted(&object(road, STATIC)), "{road}");
        }
        for still in [
            "tracksurface:slot_lShape",
            "tracksurface:nondriveableShape",
            "tracksurface:generic_start_gantry_vShape",
            "trackpart:LandShape",
        ] {
            assert!(!is_lifted(&object(still, STATIC)), "{still}");
        }
        let road = "wohdtrack_000Shape1";
        assert!(!is_lifted(&object(road, 0x0201)), "bound to a node");
        assert!(!is_lifted(&object(road, psp2::nodes::SKINNED_FLAGS)));
        assert!(is_lifted(&object(road, psp2::nodes::CROWD_ENTITY_FLAGS)));
    }
}
