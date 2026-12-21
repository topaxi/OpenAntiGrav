//! The three per-model uniform tables `mesh.wesl` reads from bind group 3.
//!
//! Split out of [`super`] under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change. They share
//! a shape deliberately - slot 0 is the identity or the absence, so the
//! overwhelming majority of geometry costs one indexed load and no branch -
//! and they differ in one way worth knowing: [`Emissives`] is written once at
//! build, where the other two sample a curve on the CPU every frame.

use oag_mesh::mesh::Model;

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
    pub transform: [[f32; 4]; oag_mesh::mesh::ANIM_TRACK_LIMIT],
}

impl Default for TexAnims {
    fn default() -> Self {
        Self {
            transform: [[1.0, 1.0, 0.0, 0.0]; oag_mesh::mesh::ANIM_TRACK_LIMIT],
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
    /// [`Model`] is a plain struct anyone can fill in and [`oag_mesh::mesh::merge`]
    /// concatenates track lists without re-checking the ceiling. A model past
    /// it animates its first [`oag_mesh::mesh::ANIM_TRACK_LIMIT`] `- 1` tracks and
    /// leaves the rest at identity, which is what the builder does too.
    #[must_use]
    pub fn sample(model: &Model, seconds: f32) -> Self {
        let mut out = Self::default();
        for (slot, track) in model
            .anim_tracks
            .iter()
            .take(oag_mesh::mesh::ANIM_TRACK_LIMIT - 1)
            .enumerate()
        {
            let (scale, offset) = track.sample(seconds);
            out.transform[slot + 1] = [scale[0], scale[1], offset[0], offset[1]];
        }
        out
    }
}

/// Size, in bytes, of the [`TexAnims`] uniform buffer.
pub const TEX_ANIMS_SIZE: u64 = std::mem::size_of::<TexAnims>() as u64;

/// The node-transform table `mesh.wesl` reads from bind group 4: one world
/// matrix per entry of [`Model::anim_nodes`], sampled for this frame.
///
/// Slot 0 is the identity, which is what [`GpuVertex::xform`] `== 0` selects,
/// so the 93% of a circuit's geometry that does not move costs one indexed load
/// and no branch - deliberately the same shape as [`TexAnims`].
///
/// 48 KiB at [`oag_mesh::mesh::NODE_ANIM_LIMIT`], inside the 64 KiB
/// `max_uniform_buffer_binding_size` every device is requested with.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct NodeAnims {
    /// One column-major world matrix per node. The layout
    /// `oag_vex::vex` already uses - see `mesh.wesl`'s own note.
    pub transform: [[f32; 16]; oag_mesh::mesh::NODE_ANIM_LIMIT],
}

impl Default for NodeAnims {
    fn default() -> Self {
        Self {
            transform: [oag_vex::vex::IDENTITY; oag_mesh::mesh::NODE_ANIM_LIMIT],
        }
    }
}

impl NodeAnims {
    /// Samples every `Anim Transform` of `model` at `seconds` and packs the
    /// table.
    ///
    /// `seconds` is the model's animation clock, the same one
    /// [`TexAnims::sample`] takes and for the same reason: the original passes
    /// the race clock to every world mesh's updater, and each node wraps on its
    /// own authored `LoopEnd`.
    #[must_use]
    pub fn sample(model: &Model, seconds: f32) -> Self {
        Self::sample_started(model, seconds, &|_| None)
    }

    /// [`Self::sample`] with the channels that start animations ([`Model::sample_anim_nodes_started`]).
    #[must_use]
    pub fn sample_started(
        model: &Model,
        seconds: f32,
        started: &dyn Fn(oag_mesh::mesh::Start) -> Option<f32>,
    ) -> Self {
        let mut out = Self::default();
        for (slot, matrix) in model
            .sample_anim_nodes_started(seconds, started)
            .into_iter()
            .enumerate()
        {
            out.transform[slot + 1] = matrix;
        }
        out
    }

    /// The live head of the table [`Self::sample_started`] builds: slot 0 (the identity) and
    /// then one matrix per node, no further. Every slot past it holds the identity the buffer
    /// was built with and nothing writes it, so uploading only this head at the buffer's start
    /// leaves the GPU's table byte-for-byte what a full upload leaves, for the cost of
    /// `model.anim_nodes.len() + 1` matrices rather than [`oag_mesh::mesh::NODE_ANIM_LIMIT`].
    #[must_use]
    pub fn head_started(
        model: &Model,
        seconds: f32,
        started: &dyn Fn(oag_mesh::mesh::Start) -> Option<f32>,
    ) -> Vec<[f32; 16]> {
        let live = model
            .anim_nodes
            .len()
            .min(oag_mesh::mesh::NODE_ANIM_LIMIT - 1);
        let mut out = Vec::with_capacity(live + 1);
        out.push(oag_vex::vex::IDENTITY);
        model.sample_anim_nodes_after(seconds, started, &mut out);
        out
    }
}

/// Size, in bytes, of the [`NodeAnims`] uniform buffer.
pub const NODE_ANIMS_SIZE: u64 = std::mem::size_of::<NodeAnims>() as u64;

/// The additive glow table `mesh.wesl` reads from bind group 3: one entry per
/// [`Model::materials`] entry, lowered by [`super::encode::row`], indexed by
/// [`oag_mesh::mesh::slots::material_index`].
///
/// **Written once at build, not per frame.** Every number in it is an authored
/// constant - the tint the sample is multiplied by, and the two floats that
/// remap the coordinate before `scene.time` is added. The clock is the only
/// moving part and the shader already has it, so there is nothing to re-upload.
/// That is the one way this differs from [`TexAnims`] and [`NodeAnims`], which
/// both sample a curve on the CPU each frame.
///
/// Slot 0 is "no glow", which is what a `material_index` of 0 selects, so the
/// vast majority of geometry costs one indexed load and no branch - the same
/// shape as the two tables above.
///
/// 4 KiB at [`oag_mesh::mesh::rcs::EMISSIVE_LIMIT`], inside the 64 KiB uniform
/// binding every wgpu backend guarantees.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Emissives {
    /// `rgb` the tint, `w` the coordinate offset `a`.
    pub tint_offset: [[f32; 4]; oag_mesh::mesh::rcs::EMISSIVE_LIMIT],
    /// `x` the coordinate scale `b`, `y` whether the clock moves this layer,
    /// `z` and `w` [`Emissive::program`](oag_mesh_render::mesh_render::encode::Emissive::program).
    pub scale: [[f32; 4]; oag_mesh::mesh::rcs::EMISSIVE_LIMIT],
}

impl Default for Emissives {
    fn default() -> Self {
        Self {
            tint_offset: [[0.0; 4]; oag_mesh::mesh::rcs::EMISSIVE_LIMIT],
            scale: [[0.0; 4]; oag_mesh::mesh::rcs::EMISSIVE_LIMIT],
        }
    }
}

impl Emissives {
    /// Lowers a model's materials into its glow table (`super::encode::row`). Slot 0 stays
    /// zero, which adds nothing.
    #[must_use]
    pub fn of(model: &Model) -> Self {
        Self::from_rows(model.materials.iter().map(super::encode::row))
    }

    /// Packs lowered rows, the first at slot 1.
    pub(super) fn from_rows(rows: impl IntoIterator<Item = super::encode::Emissive>) -> Self {
        let mut out = Self::default();
        for (slot, layer) in rows
            .into_iter()
            .take(oag_mesh::mesh::rcs::EMISSIVE_LIMIT - 1)
            .enumerate()
        {
            out.tint_offset[slot + 1] = [layer.tint[0], layer.tint[1], layer.tint[2], layer.offset];
            out.scale[slot + 1] = [layer.scale, layer.rate, layer.program[0], layer.program[1]];
        }
        out
    }
}

/// Size, in bytes, of the [`Emissives`] uniform buffer.
pub const EMISSIVES_SIZE: u64 = std::mem::size_of::<Emissives>() as u64;

#[cfg(test)]
mod tests;
