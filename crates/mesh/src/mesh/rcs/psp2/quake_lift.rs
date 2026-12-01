//! The materials a Quake's wave lifts on 2048 and Omega.
//!
//! The Vita's `.rcsmaterial` files ship a `wo.VBE.StaticQuake` vertex program beside the
//! `StaticTransform` one, and Omega's ship it too: a vertex program binding the wave's
//! `quakePointA`. The program's arithmetic is not decoded on either; `quake.wesl` runs HD's over
//! the same four uniforms (`docs/ghidra/functions/ps3-hdfury-eu/quake.md`, "2048 and Omega").
//!
//! **Read per material file, off its own programs, never by name.**
//!
//! Every circuit material ships the program, the ground under the road included, and which
//! chunks the original draws under that class is unread. So only a road shape lifts
//! ([`is_road_shape`], **chosen, not measured**): a lifted ground sheet cuts up through the
//! road (the same page, "2048 and Omega").

use oag_rcs::gcn::Stage;
use oag_rcs::rcsmodel::psp2;
use oag_rcs::{gcn, gxp};

use super::Report;
use crate::mesh::rcs::Textures;

/// The uniform of the wave's first edge point.
const WAVE: &str = "quakePointA";

/// Which material slots ship a vertex program that reads the wave.
#[derive(Default)]
pub(super) struct Plan {
    lifted: Vec<bool>,
}

/// Whether a Maya shape name says the road: authored in the `tracksurface` namespace, or named
/// for the `wohdtrack` road and the pads laid on it. Not [`super::is_track_shape`], which every
/// scenery namespace (`trackpart01:`, `trackcrowd:`) passes.
fn is_road_shape(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with("tracksurface:") || name.contains("wohdtrack")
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
    /// `GpuVertex::quake` of a vertex of `material` on the mesh shape named `shape`.
    pub(super) fn flag(&self, material: Option<usize>, shape: Option<&str>) -> f32 {
        let lifted = shape.is_some_and(is_road_shape)
            && material.is_some_and(|m| self.lifted.get(m).copied().unwrap_or(false));
        f32::from(u8::from(lifted))
    }
}
