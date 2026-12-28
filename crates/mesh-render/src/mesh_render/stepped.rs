//! Pipelines that write a coarse, integer-stepped depth, for a model drawn where the original's
//! depth precision shows in the picture.
//!
//! The original's GE compares a 16-bit integer depth, and a viewport may use few of its steps:
//! Pulse PSP's `Team Selection` draws its craft into 480 of the 65,536, so batches a float depth
//! would order land on one step and tie. Which batch wins a tie is the draw order's and the depth
//! function's, so where batches add over one another the ties make the craft's white glints
//! (`docs/ui/selection-screens.md`, "Where the glints come from"). These pipelines reproduce the
//! step and leave the order to the caller.
//!
//! A [`Recipe`] keeps what a model's [`super::build_with`] built its own pipelines from, so a
//! stepped pipeline binds that model's groups and reads its vertices unchanged. Only a model with
//! no velocity target keeps one: the stepped entries in `mesh.wesl` write one colour target.

use super::{DEPTH_FORMAT, GlowMask, Pipeline, Texcoords, pipeline_cache, vertex_layout};

/// The viewport's depth transform: the step a fragment lands on is
/// `floor(scale * z_gl + centre)`, `z_gl` the OpenGL-style depth in -1..1. A negative `scale`
/// puts the near plane on the larger step, which the stepped entries assume.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Steps {
    pub scale: f32,
    pub centre: f32,
}

/// What one stepped pipeline does with a fragment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Role {
    /// An alpha-tested batch: discarded below the draw's reference, otherwise written and
    /// compared `LessEqual` (the GE's `GEQUAL` with its depth reversed). `alpha_test_ref` is the
    /// draw's own reference, `None` for the model's default.
    Cutout { alpha_test_ref: Option<f32> },
    /// An opaque batch, the model's own colour: written, compared `Less` (`GREATER`).
    Opaque,
    /// An opaque batch in the blended pass's colour (an environment-mapped extra pass drawn
    /// with the GE's replace factors): written, compared `Less`.
    Replace,
    /// An opaque batch's own colour added onto what is already at its step (the GE's `EQUAL`),
    /// not written. The glow mask (alpha) is the batch's. Compared `LessEqual`, which passes on
    /// the same fragments once the batch's own extra pass has written its steps (nothing at a
    /// pixel can then be farther than the batch), and asks no `@invariant` position of the
    /// vertex stage as `Equal` does.
    AddOnEqual,
    /// The blended pass's colour under `blend`, not written. Compared `LessEqual`, where the
    /// original's `GREATER` loses every tie: glass within one coarse step of what is behind it
    /// would drop out triangle by triangle as the craft sways
    /// (`docs/ui/selection-screens.md`, "The glass keeps its ties").
    Over(wgpu::BlendState),
}

/// The colour `src + dst`, the alpha the source's: [`Role::AddOnEqual`]'s.
const ADD_COLOUR: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent::REPLACE,
};

/// What [`super::build_with`] built a model's pipelines from, kept to build stepped ones over
/// the same layout later.
#[derive(Debug, Clone)]
pub struct Recipe {
    pub(super) shader: wgpu::ShaderModule,
    pub(super) layout: wgpu::PipelineLayout,
    pub(super) texcoords: Texcoords,
    pub(super) constants: Vec<(&'static str, f64)>,
    pub(super) format: wgpu::TextureFormat,
    pub(super) multisample: wgpu::MultisampleState,
    pub(super) glow: GlowMask,
}

impl Recipe {
    /// The pipeline for `role` at `steps`, back faces culled when `cull`.
    #[must_use]
    pub fn pipeline(
        &self,
        device: &wgpu::Device,
        steps: Steps,
        role: Role,
        cull: bool,
    ) -> Pipeline {
        use wgpu::CompareFunction::{Less, LessEqual};
        let (entry, blend, writes, write, compare) = match role {
            Role::Cutout { .. } => (
                "fs_main_alpha_test_stepped",
                None,
                self.glow.writes(),
                true,
                LessEqual,
            ),
            Role::Opaque => ("fs_main_stepped", None, self.glow.writes(), true, Less),
            Role::Replace => (
                "fs_main_blend_stepped",
                None,
                self.glow.blend_writes(),
                true,
                Less,
            ),
            Role::AddOnEqual => (
                "fs_main_stepped",
                Some(ADD_COLOUR),
                self.glow.writes(),
                false,
                LessEqual,
            ),
            Role::Over(blend) => (
                "fs_main_blend_stepped",
                Some(blend),
                self.glow.blend_writes(),
                false,
                LessEqual,
            ),
        };
        let mut constants = self.constants.clone();
        constants.push(("depth_step_scale", f64::from(steps.scale)));
        constants.push(("depth_step_centre", f64::from(steps.centre)));
        if let Role::Cutout {
            alpha_test_ref: Some(reference),
        } = role
        {
            constants.retain(|(name, _)| *name != "alpha_test_ref");
            constants.push(("alpha_test_ref", f64::from(reference)));
        }
        let streamed = vertex_layout::streamed_attributes();
        let vertex_buffers = vertex_layout::buffers(self.texcoords, &streamed);
        pipeline_cache::cached_pipeline(&pipeline_cache::Request {
            device,
            layout: &self.layout,
            label: "mesh stepped depth",
            shader: &self.shader,
            vertex_entry: "vs_main_stepped",
            vertex_buffers: &vertex_buffers,
            fragment_entry: entry,
            targets: &[Some(wgpu::ColorTargetState {
                format: self.format,
                blend,
                write_mask: writes,
            })],
            primitive: wgpu::PrimitiveState {
                cull_mode: cull.then_some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(write),
                depth_compare: Some(compare),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: self.multisample,
            constants: &constants,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The depth a fragment at framebuffer depth `z` (0..1) stores, as `mesh.wesl`'s
    /// `stepped_depth` computes it.
    fn stored_depth(steps: Steps, z: f32) -> f32 {
        let step = (steps.scale * (2.0 * z - 1.0) + steps.centre + 1.0 / 256.0).floor();
        (65535.0 - step) / 65536.0
    }

    const PSP: Steps = Steps {
        scale: -240.0,
        centre: 65241.0,
    };

    /// The PSP menu viewport spans steps 65001 (far) to 65481 (near), nearer storing less.
    #[test]
    fn the_psp_menu_range_is_480_steps_with_near_storing_less() {
        let near = stored_depth(PSP, 0.0);
        let far = stored_depth(PSP, 0.999_999);
        assert_eq!(near, (65535.0 - 65481.0) / 65536.0);
        assert_eq!(far, (65535.0 - 65001.0) / 65536.0);
        assert!(near < far);
    }

    /// Two depths inside one step store the same value, so `Equal` passes and `Less` fails
    /// between them: the tie the glints come from.
    #[test]
    fn depths_within_one_step_tie() {
        // Steps 65241.2, 65241.8 and 65242.5: a step is 1/480 of the 0..1 depth.
        let a = stored_depth(PSP, 0.5 - 0.2 / 480.0);
        let b = stored_depth(PSP, 0.5 - 0.8 / 480.0);
        let c = stored_depth(PSP, 0.5 - 1.5 / 480.0);
        assert_eq!(a, b);
        assert_ne!(a, c);
    }
}
