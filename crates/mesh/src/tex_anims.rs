//! A model's texture transforms at one moment, as data: what a renderer binds as a table and a
//! rasteriser reads per vertex.

use crate::mesh::Model;

/// The texture-transform table `mesh.wesl` reads from bind group 3: one
/// `(scale, offset)` pair per entry of [`Model::anim_tracks`], already sampled
/// for this frame.
///
/// Slot 0 is the identity, which is what [`GpuVertex::anim`] `== 0` selects, so
/// the shader needs no branch for the overwhelming majority of vertices.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct TexAnims {
    /// `[scale_u, scale_v, offset_u, offset_v]` per track.
    pub transform: [[f32; 4]; crate::mesh::ANIM_TRACK_LIMIT],
}

impl Default for TexAnims {
    fn default() -> Self {
        Self {
            transform: [[1.0, 1.0, 0.0, 0.0]; crate::mesh::ANIM_TRACK_LIMIT],
        }
    }
}

impl TexAnims {
    /// Samples every track of `model` at `seconds` and packs the table.
    ///
    /// `seconds` is the model's animation clock. The original gives each model
    /// its own - the boost plume's is its flare's life timer, reset at every
    /// reveal - but for **world meshes** it passes the race clock, which is
    /// what a track's scenery gets here. See
    /// `docs/ghidra/functions/psp-pulse-usa/texture-animation.md`, "The values
    /// gap is closed"; one mesh in that page's one-frame census was seen on a
    /// different clock, and which models get their own is not recovered.
    ///
    /// Every track wraps on its own authored period, so there is no shared
    /// phase to keep them in step and nothing to seam at a global wrap.
    ///
    /// Clamped to the table's size here as well as in the builder, because
    /// [`Model`] is a plain struct anyone can fill in and [`crate::mesh::merge`]
    /// concatenates track lists without re-checking the ceiling. A model past
    /// it animates its first [`crate::mesh::ANIM_TRACK_LIMIT`] `- 1` tracks and
    /// leaves the rest at identity, which is what the builder does too.
    #[must_use]
    pub fn sample(model: &Model, seconds: f32) -> Self {
        let mut out = Self::default();
        for (slot, track) in model
            .anim_tracks
            .iter()
            .take(crate::mesh::ANIM_TRACK_LIMIT - 1)
            .enumerate()
        {
            let (scale, offset) = track.sample(seconds);
            out.transform[slot + 1] = [scale[0], scale[1], offset[0], offset[1]];
        }
        out
    }
}
