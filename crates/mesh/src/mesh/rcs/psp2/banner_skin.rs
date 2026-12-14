//! 2048's skinned banners: `fc06_lambert_simple_bonecount2` meshes (flags `0x0306`) placed by
//! their joints.
//!
//! The mesh's vertices are in the mesh's own space around the origin and no node is bound to it.
//! Each vertex names two joints with a weight each. A joint index is global: it counts the
//! skeleton's nodes and [`oag_rcs::rcsmodel::psp2::nodes::Scene::inverse_binds`] alike. A vertex
//! draws through `p * inverse_bind[j] * world[j](t)`
//! (`docs/formats/2048-rcsmodel.md`, "The Vita's skinned banners"). A banner's first joint is
//! its post's, the lowest index its vertices weigh.
//!
//! Built on the node table: each banner is baked at its **root** joint (which no clip moves), the
//! moving joints' table entries are pre-multiplied into the space of that bake
//! ([`Model::skin_binds`]), and a vertex following two joints carries both in its `xform`
//! ([`crate::mesh::node_blend`]). No new node slot is taken.

use std::collections::HashMap;

use oag_rcs::rcsmodel::psp2;

use super::Report;
use super::placement::{Placement, Plan};
use crate::mesh::{Model, node_blend};

/// Only this family is skinned here. The start animation's skin (one mesh, 34 joints) does not
/// index the skeleton the same way and is left alone.
const FAMILY: &str = "_bonecount2";

/// Poses sampled over one loop to bound a banner's swing.
const SAMPLES: usize = 16;

/// One skinned submesh's way of being drawn.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Skinned {
    /// Where its vertices are baked: the root joint's inverse bind and world.
    pub place: Placement,
    /// The `xform` of each vertex.
    pub xforms: Vec<u32>,
    /// How far, in the circuit's units, the cloth moves past where the bake puts it.
    pub swing: f32,
}

/// The skinned submeshes of one model by their record.
#[derive(Debug, Default)]
pub(super) struct Skins(HashMap<usize, Skinned>);

impl Skins {
    /// How `submesh` is drawn, if it is a skinned banner this could place.
    pub fn of(&self, submesh: &psp2::SubMesh) -> Option<&Skinned> {
        self.0.get(&submesh.record)
    }
}

/// Places every banner of `decoded`, and pushes its joints' matrices into `model`. A banner that
/// cannot be placed is counted in [`Report::banners_unplaced`] and left as the file has it.
///
/// `model.anim_nodes` must already be the plan's.
pub(super) fn plan(
    decoded: &psp2::Model,
    plan: &Plan,
    model: &mut Model,
    report: &mut Report,
) -> Skins {
    let mut skins = Skins::default();
    for mesh in &decoded.scene.meshes {
        if mesh.flags != psp2::nodes::SKINNED_FLAGS {
            continue;
        }
        let submeshes: Vec<&psp2::SubMesh> = mesh
            .submesh_records
            .iter()
            .filter_map(|&r| decoded.submeshes.iter().find(|s| s.record == r))
            .collect();
        let banner = !submeshes.is_empty()
            && submeshes.iter().all(|s| {
                s.material
                    .and_then(|m| decoded.materials.get(m))
                    .is_some_and(|m| m.name.to_ascii_lowercase().contains(FAMILY))
            });
        if !banner {
            continue;
        }
        match one(decoded, plan, model, &submeshes) {
            Some(placed) => {
                report.banners += 1;
                skins.0.extend(placed);
            }
            None => report.banners_unplaced += 1,
        }
    }
    swings(decoded, &mut skins, model, plan);
    skins
}

/// The joints `submeshes`' vertices weigh, as the first and last index.
fn joint_range(submeshes: &[&psp2::SubMesh]) -> Option<(usize, usize)> {
    let used = || {
        submeshes
            .iter()
            .flat_map(|s| s.skin_weights.iter().zip(&s.skin_indices))
            .flat_map(|(w, i)| w.iter().zip(i))
            .filter(|(w, _)| **w > 0.0)
            .map(|(_, &i)| usize::from(i))
    };
    Some((used().min()?, used().max()?))
}

/// One banner: its joints are the run of skeleton nodes its vertices weigh.
fn one(
    decoded: &psp2::Model,
    plan: &Plan,
    model: &mut Model,
    submeshes: &[&psp2::SubMesh],
) -> Option<Vec<(usize, Skinned)>> {
    let (first, last) = joint_range(submeshes)?;
    let joints = plan.joints.get(first..=last)?;
    let binds = decoded.scene.inverse_binds.get(first..=last)?;
    let root = joints.first()?;
    // Every joint but the root needs a table entry, and no mesh may hang from a joint whose
    // entry is about to be re-based. A root without one stands still.
    let rebased = |j: &&super::placement::Joint| j.slot.is_some();
    if joints[1..].iter().any(|j| j.slot.is_none())
        || decoded.scene.meshes.iter().filter_map(|m| m.node).any(|n| {
            joints
                .iter()
                .filter(rebased)
                .any(|j| j.model_node == Some(n))
        })
    {
        return None;
    }
    let bake = oag_vex::vex::multiply(&binds[0], &root.world);
    let unbake = oag_core::math::Mat4::from_cols_array(&bake)
        .inverse()
        .to_cols_array();
    // A still root's matrix is the identity in the bake's space: slot 0.
    let slot = |index: u8| -> Option<u32> {
        let joint = joints.get(usize::from(index).checked_sub(first)?)?;
        joint.slot.map_or(Some(0), |s| u32::try_from(s + 1).ok())
    };
    let mut out = Vec::new();
    for submesh in submeshes {
        if submesh.skin_weights.len() != submesh.positions.len() {
            return None;
        }
        let xforms = submesh
            .skin_weights
            .iter()
            .zip(&submesh.skin_indices)
            .map(|(w, i)| {
                let used: Vec<(u8, f32)> = i
                    .iter()
                    .copied()
                    .zip(w.iter().copied())
                    .filter(|&(_, w)| w > 0.0)
                    .collect();
                match used[..] {
                    [(a, _)] => slot(a),
                    [(a, wa), (b, _)] => Some(node_blend::word(
                        slot(a)?,
                        slot(b)?,
                        (wa * 255.0).round() as u8,
                    )),
                    _ => None,
                }
            })
            .collect::<Option<Vec<u32>>>()?;
        out.push((
            submesh.record,
            Skinned {
                place: Placement {
                    to_world: bake,
                    xform: 0,
                    world_at_zero: bake,
                    hidden: false,
                    unplaced: false,
                },
                xforms,
                swing: 0.0,
            },
        ));
    }
    for (joint, bind) in joints.iter().zip(binds) {
        let Some(node) = joint.slot.and_then(|s| u32::try_from(s).ok()) else {
            continue;
        };
        model
            .skin_binds
            .push((node, oag_vex::vex::multiply(&unbake, bind)));
    }
    Some(out)
}

/// The farthest any vertex of a banner gets from its baked place over the clip's loop.
fn swings(decoded: &psp2::Model, skins: &mut Skins, model: &Model, plan: &Plan) {
    if skins.0.is_empty() {
        return;
    }
    let duration = plan.joints.iter().fold(0.0f32, |d, j| d.max(j.duration));
    let tables: Vec<Vec<[f32; 16]>> = (0..SAMPLES)
        .map(|s| {
            let mut table = vec![oag_vex::vex::IDENTITY];
            model.sample_anim_nodes_after(
                duration * s as f32 / SAMPLES as f32,
                &|_| None,
                &mut table,
            );
            table
        })
        .collect();
    for submesh in &decoded.submeshes {
        let Some(skinned) = skins.0.get_mut(&submesh.record) else {
            continue;
        };
        let bake = oag_core::math::Mat4::from_cols_array(&skinned.place.to_world);
        for (position, &xform) in submesh.positions.iter().zip(&skinned.xforms) {
            let baked = bake.transform_point3((*position).into());
            for table in &tables {
                let matrix =
                    oag_core::math::Mat4::from_cols_array(&node_blend::matrix(xform, table));
                let moved = matrix.transform_point3(baked);
                skinned.swing = skinned.swing.max(moved.distance(baked));
            }
        }
    }
}
