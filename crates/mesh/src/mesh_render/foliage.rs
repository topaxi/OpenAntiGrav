//! The two pipelines that give a circuit's blended foliage its own depth.
//!
//! The original draws list B (trees, translucent floor patches, glass) far to
//! near by one queue key per mesh and writes no depth, so which tree is over
//! which is a property of the key and the order a strip authors its planes in
//! (`docs/rendering/draw-order.md`, "Trees overlapping trees on Platinum Rush
//! White"). With `ScenerySort::Depth` a foliage draw is submitted twice:
//! [`Foliage::depth`] lays the depth of its solid texels down first, for every
//! foliage draw of the list, and [`Foliage::colour`] then draws the usual
//! alpha-over blend against that depth with `LessEqual` and no write, so a
//! texel is shown only where nothing nearer is solid.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};

use super::{pipeline_cache, velocity_targets};

/// What [`pipelines`] shares with the pipelines [`super::build`] has already
/// made, borrowed so this does not grow `build`'s own argument list.
pub(super) struct Shared<'a> {
    pub device: &'a wgpu::Device,
    pub shader: &'a wgpu::ShaderModule,
    pub layout: &'a wgpu::PipelineLayout,
    pub vertex_buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    pub constants: &'a [(&'static str, f64)],
    pub format: wgpu::TextureFormat,
    pub multisample: wgpu::MultisampleState,
    /// The alpha-over blend and the colour write mask of the blended pipeline.
    pub blend: wgpu::BlendState,
    pub write_mask: wgpu::ColorWrites,
    /// The second target a blended draw rides with, masked empty.
    pub velocity_target: Option<Option<wgpu::ColorTargetState>>,
    /// The scene's own depth comparison.
    pub depth_compare: wgpu::CompareFunction,
}

/// The foliage pair, each `[0]` two-sided and `[1]` back-face culled like every
/// other blended pipeline.
#[derive(Debug, Clone)]
pub struct Foliage {
    /// Depth only: the texels at or above half alpha, depth written, every
    /// colour target masked.
    pub depth: [wgpu::RenderPipeline; 2],
    /// The alpha-over colour pass: `LessEqual` against [`Self::depth`], none written.
    pub colour: [wgpu::RenderPipeline; 2],
}

impl Foliage {
    /// Whether a draw takes part: a circuit's list-B mesh (it carries the depth
    /// point the original's key is taken from) that blends alpha-over by the
    /// recovered class, not by a factor pair its file authors, and not
    /// additively. Translucent floor patches and glass fades take part, but write
    /// depth only where they are at least half opaque.
    #[must_use]
    pub fn takes_part(draw: &crate::mesh::DrawCall) -> bool {
        draw.depth_point.is_some()
            && draw.blend_state.is_none()
            && matches!(draw.blend, Some(oag_vex::vex::BlendClass::AlphaOver) | None)
    }
}

/// What [`pipelines`] reads, owned, for a build that leaves the pair until it is asked for:
/// a race that starts under `ScenerySort::Original` builds it when the player switches to
/// `Depth`, from a menu (`oag_raceplay`'s `Scene::pending_foliage`, built on a worker).
///
/// The pair it builds is the one the race build would have made: the same module, layout,
/// constants (the open scope's included) and states. A clone shares the built pair, and the
/// build scope hands one recipe to every model whose pair would be the same pipelines
/// (`pipeline_cache::deferred_foliage`), so a scene compiles each distinct pair once.
#[derive(Debug, Clone)]
pub struct Recipe {
    shader: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    texcoords: super::Texcoords,
    constants: Vec<(&'static str, f64)>,
    format: wgpu::TextureFormat,
    multisample: wgpu::MultisampleState,
    blend: wgpu::BlendState,
    write_mask: wgpu::ColorWrites,
    velocity_target: Option<Option<wgpu::ColorTargetState>>,
    depth_compare: wgpu::CompareFunction,
    built: Arc<OnceLock<Foliage>>,
    missed: Arc<AtomicU32>,
}

impl Recipe {
    /// Keeps what `shared` holds; `texcoords` is what its vertex buffers were made from.
    pub(super) fn of(shared: &Shared<'_>, texcoords: super::Texcoords) -> Self {
        Self {
            shader: shared.shader.clone(),
            layout: shared.layout.clone(),
            texcoords,
            constants: shared.constants.to_vec(),
            format: shared.format,
            multisample: shared.multisample,
            blend: shared.blend,
            write_mask: shared.write_mask,
            velocity_target: shared.velocity_target.clone(),
            depth_compare: shared.depth_compare,
            built: Arc::default(),
            missed: Arc::default(),
        }
    }

    /// Whether `self` and `other` build the same four pipelines.
    pub(super) fn same_pipelines(&self, other: &Self) -> bool {
        let bits = |constants: &[(&'static str, f64)]| {
            constants
                .iter()
                .map(|(name, value)| (*name, value.to_bits()))
                .collect::<Vec<_>>()
        };
        self.shader == other.shader
            && self.layout == other.layout
            && self.texcoords == other.texcoords
            && bits(&self.constants) == bits(&other.constants)
            && self.format == other.format
            && self.multisample == other.multisample
            && self.blend == other.blend
            && self.write_mask == other.write_mask
            && self.velocity_target == other.velocity_target
            && self.depth_compare == other.depth_compare
    }

    /// The four pipelines, compiled now unless they already are.
    pub fn build(&self, device: &wgpu::Device) -> &Foliage {
        self.built.get_or_init(|| {
            let streamed = super::vertex_layout::streamed_attributes();
            let vertex_buffers = super::vertex_layout::buffers(self.texcoords, &streamed);
            pipelines(&Shared {
                device,
                shader: &self.shader,
                layout: &self.layout,
                vertex_buffers: &vertex_buffers,
                constants: &self.constants,
                format: self.format,
                multisample: self.multisample,
                blend: self.blend,
                write_mask: self.write_mask,
                velocity_target: self.velocity_target.clone(),
                depth_compare: self.depth_compare,
            })
        })
    }

    /// The pair, once [`Self::build`] made it.
    #[must_use]
    pub fn get(&self) -> Option<&Foliage> {
        self.built.get()
    }

    /// Counts a draw that wanted the pair before it was built (it draws the list without
    /// it); says so the first time.
    pub fn miss(&self, label: &str) {
        if self.missed.fetch_add(1, Ordering::Relaxed) == 0 {
            log::warn!("{label}: foliage depth asked for before its pipelines were built");
        }
    }

    /// How many draws [`Self::miss`] counted.
    #[must_use]
    pub fn missed(&self) -> u32 {
        self.missed.load(Ordering::Relaxed)
    }
}

pub(super) fn pipelines(shared: &Shared<'_>) -> Foliage {
    let depth_state = |write: bool, compare: wgpu::CompareFunction| wgpu::DepthStencilState {
        format: super::DEPTH_FORMAT,
        depth_write_enabled: Some(write),
        depth_compare: Some(compare),
        stencil: Default::default(),
        bias: Default::default(),
    };
    let colour_target = |blend: Option<wgpu::BlendState>, write_mask: wgpu::ColorWrites| {
        velocity_targets(
            wgpu::ColorTargetState {
                format: shared.format,
                blend,
                write_mask,
            },
            shared.velocity_target.clone(),
        )
    };
    let make = |label: &str,
                entry: &'static str,
                targets: &[Option<wgpu::ColorTargetState>],
                depth: wgpu::DepthStencilState,
                cull: bool| {
        let primitive = wgpu::PrimitiveState {
            cull_mode: cull.then_some(wgpu::Face::Back),
            ..Default::default()
        };
        pipeline_cache::cached_pipeline(
            shared.shader,
            "vs_main",
            shared.vertex_buffers,
            entry,
            targets,
            primitive,
            Some(depth.clone()),
            shared.multisample,
            shared.constants,
            || {
                shared
                    .device
                    .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                        label: Some(label),
                        layout: Some(shared.layout),
                        vertex: wgpu::VertexState {
                            module: shared.shader,
                            entry_point: Some("vs_main"),
                            buffers: shared.vertex_buffers,
                            compilation_options: Default::default(),
                        },
                        fragment: Some(wgpu::FragmentState {
                            module: shared.shader,
                            entry_point: Some(entry),
                            targets,
                            compilation_options: wgpu::PipelineCompilationOptions {
                                constants: shared.constants,
                                ..Default::default()
                            },
                        }),
                        primitive,
                        depth_stencil: Some(depth),
                        multisample: shared.multisample,
                        multiview_mask: None,
                        cache: None,
                    })
            },
        )
    };
    let masked = colour_target(None, wgpu::ColorWrites::empty());
    let blended = colour_target(Some(shared.blend), shared.write_mask);
    let depth = depth_state(true, shared.depth_compare);
    let colour = depth_state(false, wgpu::CompareFunction::LessEqual);
    Foliage {
        depth: [
            make(
                "mesh foliage depth (two-sided)",
                "fs_blend_cutout_depth",
                &masked,
                depth.clone(),
                false,
            ),
            make(
                "mesh foliage depth (culled)",
                "fs_blend_cutout_depth",
                &masked,
                depth,
                true,
            ),
        ],
        colour: [
            make(
                "mesh foliage colour (two-sided)",
                "fs_main_blend",
                &blended,
                colour.clone(),
                false,
            ),
            make(
                "mesh foliage colour (culled)",
                "fs_main_blend",
                &blended,
                colour,
                true,
            ),
        ],
    }
}
