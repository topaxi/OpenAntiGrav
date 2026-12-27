//! The circuit's caustic pass: Pulse's flagged batches redrawn under the ripple frame the world
//! clock picks (`oag_mesh::mesh::caustic_pass`).
//!
//! The pass is the circuit's shine pass over again - a drawable over the batches' own vertices
//! that redraws what the circuit shows - with sixteen sets of draws, one per picture, of which
//! [`TrackCaustic::frame_draws`] hands the recording the set the clock names. Its coordinates are
//! a function of position alone, so nothing is streamed.

use super::*;

/// `GU_ADD`, `GU_SRC_ALPHA` / `GU_FIX 0xffffff`: what `Gfx_BuildBatchStateList` programs for the
/// pass's `pass_mask` `0x202` (`BlendClass::Additive`, `docs/ghidra/functions/psp-pulse-usa/
/// mesh-draw.md`). The alpha channel is the bloom's glow mask and is left as it was, as the
/// shine pass leaves it.
pub(super) const BLEND: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::SrcAlpha,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
};

/// A circuit's caustic pass: its drawable, and for each draw the circuit draw it redraws.
#[derive(Debug)]
pub(super) struct TrackCaustic {
    drawable: Drawable,
    sources: Vec<usize>,
    per_frame: usize,
    blended_from: usize,
}

/// One frame's redraws, as recording reads them: the pass's drawable, and per list the circuit
/// draws redrawn with the index of the first of the pass's draws that redraws them.
#[derive(Debug, Clone, Copy)]
pub(super) struct CausticFrame<'a> {
    pub(super) drawable: &'a Drawable,
    pub(super) opaque: (&'a [usize], usize),
    pub(super) blended: (&'a [usize], usize),
}

impl TrackCaustic {
    /// `None` when the circuit's flagged batches have no frames (the setting is `off`, the
    /// title or the disc has none) or none is drawable.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn build(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        track: &Model,
        format: wgpu::TextureFormat,
        store: oag_display::scene_store::SceneStore,
        anisotropy: Anisotropy,
        sample_count: u32,
        zone_art: &mesh_render::zone::StageArt,
        shadow_maps: mesh_render::ShadowMaps<'_>,
    ) -> Result<Option<Self>> {
        let Some(pass) = oag_mesh::mesh::caustic_pass::build(track) else {
            return Ok(None);
        };
        let drawable = Drawable::new(
            device,
            queue,
            pass.model,
            mesh_render::BuildOptions {
                store,
                anisotropy,
                sample_count,
                depth: mesh_render::Depth::Overlay,
                blend: BLEND,
                glow: mesh_render::GlowMask::Written,
                zone: zone_art,
                shadow_maps,
                receives_shadow: mesh_render::ShadowReceiver::Never,
                velocity: mesh_render::Velocity::Write,
                bindless: true,
                ..mesh_render::BuildOptions::new(format)
            },
        )?;
        Ok(Some(Self {
            drawable,
            sources: pass.sources,
            per_frame: pass.per_frame,
            blended_from: pass.blended_from,
        }))
    }

    /// The redraws of the frame at `seconds`.
    pub(super) fn frame_draws(&self, seconds: f32) -> CausticFrame<'_> {
        let first = oag_mesh::mesh::caustic_pass::frame(seconds) * self.per_frame;
        let split = first + self.blended_from;
        CausticFrame {
            drawable: &self.drawable,
            opaque: (&self.sources[first..split], first),
            blended: (&self.sources[split..first + self.per_frame], split),
        }
    }

    /// Moves the pass's matrices onto the shared buffer.
    pub(super) fn share_uniforms(&mut self, device: &wgpu::Device, blocks: &mut UniformBlocks) {
        self.drawable.share_uniforms(device, blocks);
    }

    /// Moves the pass onto the shine block: black fog, an additive pass fading with distance.
    pub(super) fn share_scene(&mut self, device: &wgpu::Device, blocks: &mut SceneBlocks) {
        self.drawable.share_scene(device, blocks, SceneKind::Shine);
    }
}

impl Scene {
    /// Writes the pass's matrices for this view.
    pub(super) fn write_caustic(&self, queue: &Uploads<'_>, view_projection: Mat4, prev_vp: Mat4) {
        if let Some(caustic) = &self.track_caustic {
            caustic
                .drawable
                .write(queue, view_projection, Mat4::IDENTITY, prev_vp);
        }
    }

    /// What the recording draws of the pass this frame.
    pub(super) fn caustic_frame(&self) -> Option<CausticFrame<'_>> {
        self.track_caustic
            .as_ref()
            .map(|c| c.frame_draws(self.anim_clock.get()))
    }
}
