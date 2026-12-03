//! The depth prepass's two pipelines, for a model whose opaque list costs
//! more in overdraw than in drawing it twice: Wipeout HD's circuit.
//!
//! [`Prepass::depth`] lays the opaque list's depth down with nothing shaded,
//! every colour target's write mask empty and the fragment stage a constant,
//! and [`Prepass::shade`] then draws the same list with the real
//! fragment shader, comparing `LessEqual` against that depth and writing
//! none, so each sample is shaded by the one surface that owns it.
//!
//! **The caller draws the shaded half in reverse.** Under the prepass every
//! exactly coplanar surface passes `LessEqual`, so the last one shaded wins;
//! drawn in reverse that is the *first* in draw order, which is the surface
//! the plain `Less` pipeline lets win. So the prepass changes what is shaded
//! and not what is seen - provided the two pipelines place a vertex at the
//! same depth to the bit, which they do by sharing `vs_main` with no
//! pipeline constants on the vertex stage.

use super::pipeline_cache;

/// The pair a model built with a prepass carries.
#[derive(Debug, Clone)]
pub struct Prepass {
    /// Depth only: `Less`, depth written, every colour target masked.
    pub depth: super::Pipeline,
    /// The opaque pipeline's own shading, `LessEqual` against the prepass's
    /// depth, depth not written.
    pub shade: super::Pipeline,
    /// [`Self::shade`] specialised to the draws of [`super::Built::plain_draws`], which name no
    /// emissive row. `None` on a model the split does not help.
    pub plain: Option<super::Pipeline>,
}

impl Prepass {
    /// The shading pipeline for a draw of the plain half (`plain`) or the rest.
    #[must_use]
    pub fn shading(&self, plain: bool) -> &super::Pipeline {
        self.plain.as_ref().filter(|_| plain).unwrap_or(&self.shade)
    }
}

/// What [`pipelines`] shares with the opaque pipeline `build` has made.
pub(super) struct Shared<'a> {
    pub device: &'a wgpu::Device,
    pub shader: &'a wgpu::ShaderModule,
    pub layout: &'a wgpu::PipelineLayout,
    pub vertex_buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    pub constants: &'a [(&'static str, f64)],
    /// [`Self::constants`] for [`Prepass::plain`], where the model has a plain half.
    pub plain_constants: Option<&'a [(&'static str, f64)]>,
    pub velocity: super::Velocity,
    /// The opaque pipeline's own targets and fragment entry.
    pub targets: &'a [Option<wgpu::ColorTargetState>],
    pub fragment_entry: &'static str,
    pub primitive: wgpu::PrimitiveState,
    pub multisample: wgpu::MultisampleState,
}

pub(super) fn pipelines(shared: &Shared<'_>) -> Prepass {
    let depth_state = |write: bool, compare: wgpu::CompareFunction| wgpu::DepthStencilState {
        format: super::DEPTH_FORMAT,
        depth_write_enabled: Some(write),
        depth_compare: Some(compare),
        stencil: Default::default(),
        bias: Default::default(),
    };
    let masked: Vec<Option<wgpu::ColorTargetState>> = shared
        .targets
        .iter()
        .map(|target| {
            target.clone().map(|t| wgpu::ColorTargetState {
                write_mask: wgpu::ColorWrites::empty(),
                ..t
            })
        })
        .collect();
    let make = |label: &str,
                entry: &'static str,
                targets: &[Option<wgpu::ColorTargetState>],
                depth: wgpu::DepthStencilState,
                constants: &[(&'static str, f64)]| {
        pipeline_cache::cached_pipeline(&pipeline_cache::Request {
            device: shared.device,
            layout: shared.layout,
            label,
            shader: shared.shader,
            vertex_entry: "vs_main",
            vertex_buffers: shared.vertex_buffers,
            fragment_entry: entry,
            targets,
            primitive: shared.primitive,
            depth_stencil: Some(depth.clone()),
            multisample: shared.multisample,
            constants,
        })
    };
    Prepass {
        depth: make(
            "mesh depth prepass",
            shared
                .velocity
                .entry("fs_depth_only", "fs_depth_only_velocity"),
            &masked,
            depth_state(true, wgpu::CompareFunction::Less),
            shared.constants,
        ),
        shade: make(
            "mesh prepassed shade",
            shared.fragment_entry,
            shared.targets,
            depth_state(false, wgpu::CompareFunction::LessEqual),
            shared.constants,
        ),
        plain: shared.plain_constants.map(|constants| {
            make(
                "mesh prepassed shade, plain draws",
                shared.fragment_entry,
                shared.targets,
                depth_state(false, wgpu::CompareFunction::LessEqual),
                constants,
            )
        }),
    }
}
