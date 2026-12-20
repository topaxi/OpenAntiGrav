//! A submesh's light-selection bound and the vertex word that names it.

/// The box a draw's vertices fill, in world space (a static submesh; a node-bound one has none).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightBound {
    pub lo: [f32; 3],
    pub hi: [f32; 3],
}

/// [`crate::mesh::GpuVertex::quake`] of a vertex that is `lifted` by the Quake and whose draw's
/// bound is the `bound`th of its model's [`crate::mesh::Model::light_bounds`] (`None` for no bound).
///
/// The lift is bit 0 and the bound index plus one the rest, so a vertex with neither is `0.0` as
/// it is on every other title. Exact in an `f32` up to 2^24.
#[must_use]
pub fn pack_quake(lifted: bool, bound: Option<usize>) -> f32 {
    let index = bound.map_or(0, |b| b + 1);
    (index * 2 + usize::from(lifted)) as f32
}

/// The inverse of [`pack_quake`]: whether the Quake lifts the vertex, and its bound's index.
#[must_use]
pub fn unpack_quake(quake: f32) -> (bool, Option<usize>) {
    let word = quake.max(0.0).round() as usize;
    (word & 1 == 1, (word >> 1).checked_sub(1))
}
