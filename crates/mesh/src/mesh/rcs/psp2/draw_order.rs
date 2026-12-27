//! What Wipeout 2048 orders a circuit's blended draws by.
//!
//! The original sorts each pass far to near by the squared distance from the eye to the mesh
//! object's bounding sphere centre, one distance for every submesh of the object, and a shape of
//! vertex class 2 has its centre taken through its node first. No state bit and no material name
//! takes part beyond the blend itself (`docs/ghidra/functions/vita-2048-eu-v104/draw-order.md`).
//!
//! A moving node's centre is its pose at time zero, where the original reads the node's matrix of
//! the frame: **chosen, not measured**.
//!
//! Omega's executable builds its own key (`Scene_BuildMaterialSortKeys`) and its sort is not
//! read, so a PS4 model keeps file order.

use oag_rcs::rcsmodel::psp2;
use oag_vex::vex;

use super::placement;
use crate::mesh::{DepthPoint, Model};

/// Gives every blended draw of a Vita model the point it is ordered by.
pub(super) fn key(decoded: &psp2::Model, plan: &placement::Plan, model: &mut Model) {
    for draw in &mut model.transparent_draws {
        let centre = draw
            .chunk
            .and_then(|mesh| decoded.scene.meshes.get(mesh as usize))
            .and_then(|object| sphere_centre(object, plan));
        draw.depth_point = Some(DepthPoint::EyeDistance(
            centre.unwrap_or(draw.bounds.centre),
        ));
    }
}

/// The object's sphere centre as the original's frame has it.
fn sphere_centre(object: &psp2::nodes::MeshObject, plan: &placement::Plan) -> Option<[f32; 3]> {
    let [x, y, z, _] = object.sphere?;
    if !object.is_node_bound() {
        return Some([x, y, z]);
    }
    let placement = plan.placements.get(object.node?)?;
    Some(vex::transform_point(&placement.world_at_zero, [x, y, z]))
}
