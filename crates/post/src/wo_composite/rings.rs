//! 2048's shockwave rings on the GPU: up to [`MAX_RINGS`] camera-facing rings drawn into the
//! half-resolution target the composite binds as `alphaTex`, each sampling the resolved scene
//! displaced along its own radius (`Shockwave_Draw`, `0x81031f44`;
//! `docs/ghidra/functions/vita-2048-eu-v104/bomb-and-hit-effects.md`, "The shockwave ring").
//!
//! The pass reads the scene target directly, so no copy of it is made, and nothing here runs on
//! a frame with no ring. Where a ring is and how wide is the caller's.

use super::Placement;
use crate::pass::{self, Target};
use oag_core::math::Mat4;

/// The pool's size (`Shockwave_Init`, `0x810315a8`).
pub const MAX_RINGS: usize = 24;
/// `32` segments of three bands of two triangles.
const RING_VERTICES: u32 = 32 * 3 * 6;

/// The layer's format: the display surface's, which target 8 is created with.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// One ring as it is drawn, laid out as the shader reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Ring {
    /// The centre in view space.
    pub centre: [f32; 3],
    /// `depthBias`: what the ring's depth is moved by, times its nearness.
    pub depth_bias: f32,
    /// The four circles' radii, from the innermost out.
    pub radii: [f32; 4],
    pub colour: [f32; 3],
    /// The two middle circles' alpha; the innermost and the outermost have none.
    pub alpha: f32,
    /// How far the two samples are pushed inward at the middle circles.
    pub dist: [f32; 2],
    pub _pad: [f32; 2],
}

/// What a view draws: its rings, the projection they are drawn through, and the depth its scene
/// was drawn with.
#[derive(Debug, Clone)]
pub struct Rings {
    pub rings: Vec<Ring>,
    pub projection: Mat4,
    pub depth: wgpu::TextureView,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Frame {
    projection: [f32; 16],
    rect: [f32; 4],
    texel: [f32; 4],
    rings: [Ring; MAX_RINGS],
}

/// The half-resolution size of `size`, as `PostFx_CreateTargets` halves it.
pub(super) fn half_of(size: (u32, u32)) -> (u32, u32) {
    ((size.0 >> 1).max(1), (size.1 >> 1).max(1))
}

/// The ring mesh's pipeline and uniform, which HD's pass ([`crate::hd_rings`]) draws with too.
#[derive(Debug)]
pub(crate) struct Mesh {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    depth_layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
}

/// One draw of the mesh: what it binds, where it goes and the view it is placed in.
pub(crate) struct Draw<'a> {
    pub groups: &'a (wgpu::BindGroup, wgpu::BindGroup),
    pub target: &'a wgpu::TextureView,
    pub load: wgpu::LoadOp<wgpu::Color>,
    /// The viewport's corner and size in `target`.
    pub viewport: ((f32, f32), (u32, u32)),
    /// The view's `(x, y, width, height)` in the scene, pixels.
    pub rect: [u32; 4],
    /// The `texel` the shader reads.
    pub texel: [f32; 4],
}

impl Mesh {
    /// Builds the pipeline that runs `fragment` into `target`; `multisampled` is whether the
    /// depth it reads is.
    pub(crate) fn new(
        device: &wgpu::Device,
        multisampled: bool,
        [vertex, fragment]: [&str; 2],
        target: wgpu::ColorTargetState,
    ) -> Self {
        let source = if multisampled {
            include_str!(concat!(env!("OUT_DIR"), "/wo_rings_msaa.wgsl"))
        } else {
            include_str!(concat!(env!("OUT_DIR"), "/wo_rings.wgsl"))
        };
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rings"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rings"),
            entries: &pass::source_entries(wgpu::ShaderStages::VERTEX_FRAGMENT),
        });
        let depth_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rings depth"),
            entries: &[pass::texture_entry(
                0,
                wgpu::ShaderStages::FRAGMENT,
                false,
                multisampled,
            )],
        });
        let pipeline = pass::mesh_pipeline(
            device,
            &shader,
            &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("rings"),
                bind_group_layouts: &[Some(&layout), Some(&depth_layout)],
                immediate_size: 0,
            }),
            "rings",
            vertex,
            fragment,
            target,
        );
        Self {
            pipeline,
            layout,
            depth_layout,
            uniform: pass::uniform_buffer::<Frame>(device, "rings"),
        }
    }

    /// A mesh blended premultiplied over `format`: an exported alpha of zero adds.
    pub(crate) fn adding(
        device: &wgpu::Device,
        multisampled: bool,
        entries: [&str; 2],
        format: wgpu::TextureFormat,
    ) -> Self {
        let target = wgpu::ColorTargetState {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ..pass::replacing(format)
        };
        Self::new(device, multisampled, entries, target)
    }

    /// The groups that sample `source` and test against `depth`.
    pub(crate) fn bind(
        &self,
        device: &wgpu::Device,
        source: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
        depth: &wgpu::TextureView,
    ) -> (wgpu::BindGroup, wgpu::BindGroup) {
        (
            pass::source_group(
                device,
                "rings",
                &self.layout,
                source,
                sampler,
                &self.uniform,
            ),
            pass::group(
                device,
                "rings depth",
                &self.depth_layout,
                &[wgpu::BindingResource::TextureView(depth)],
            ),
        )
    }

    pub(crate) fn draw(
        &self,
        queue: &dyn oag_gpu::writes::Writes,
        encoder: &mut wgpu::CommandEncoder,
        draw: Draw<'_>,
        rings: &Rings,
    ) {
        let mut frame = Frame {
            projection: rings.projection.to_cols_array(),
            rect: draw.rect.map(|v| v as f32),
            texel: draw.texel,
            rings: [Ring::default(); MAX_RINGS],
        };
        let count = rings.rings.len().min(MAX_RINGS);
        frame.rings[..count].copy_from_slice(&rings.rings[..count]);
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&frame));
        pass::draw_with(
            encoder,
            "rings",
            &self.pipeline,
            &[&draw.groups.0, &draw.groups.1],
            draw.target,
            draw.load,
            draw.viewport.0,
            draw.viewport.1,
            count as u32 * RING_VERTICES,
        );
    }
}

impl<'a> Draw<'a> {
    /// A draw that adds to what `target` holds, over `viewport` of it.
    pub(crate) fn onto(
        groups: &'a (wgpu::BindGroup, wgpu::BindGroup),
        target: &'a wgpu::TextureView,
        viewport: ((f32, f32), (u32, u32)),
    ) -> Self {
        Self {
            groups,
            target,
            load: wgpu::LoadOp::Load,
            viewport,
            rect: [0; 4],
            texel: [0.0; 4],
        }
    }
}

/// The pass, and the targets a scene size needs.
#[derive(Debug)]
pub(super) struct Pass {
    mesh: Mesh,
    sized: Option<Sized>,
}

#[derive(Debug)]
struct Sized {
    layer: Target,
    scene: wgpu::TextureView,
    depth: wgpu::TextureView,
    groups: (wgpu::BindGroup, wgpu::BindGroup),
    /// Binds the layer for the composite.
    read: wgpu::BindGroup,
}

impl Pass {
    /// Builds the pipeline; `multisampled` is whether the depth it reads is.
    pub(super) fn new(device: &wgpu::Device, multisampled: bool) -> Self {
        Self {
            mesh: Mesh::adding(device, multisampled, ["vs_ring", "fs_ring"], FORMAT),
            sized: None,
        }
    }

    /// Draws `rings` over `placement`'s rectangle of `scene` into the layer's corner, and returns
    /// the group the composite reads it through.
    pub(super) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &dyn oag_gpu::writes::Writes,
        encoder: &mut wgpu::CommandEncoder,
        (scene, read_layout, sampler): (&wgpu::TextureView, &wgpu::BindGroupLayout, &wgpu::Sampler),
        placement: Placement,
        rings: &Rings,
    ) -> &wgpu::BindGroup {
        let size = scene.texture().size();
        if self
            .sized
            .as_ref()
            .is_none_or(|sized| sized.scene != *scene || sized.depth != rings.depth)
        {
            let layer = Target::new(
                device,
                "wo rings",
                FORMAT,
                half_of((size.width, size.height)),
            );
            self.sized = Some(Sized {
                scene: scene.clone(),
                depth: rings.depth.clone(),
                groups: self.mesh.bind(device, scene, sampler, &rings.depth),
                read: pass::group(
                    device,
                    "wo rings layer",
                    read_layout,
                    &[wgpu::BindingResource::TextureView(&layer.view)],
                ),
                layer,
            });
        }
        let sized = self.sized.as_ref().expect("made above");
        let ((x, y), (width, height)) = (placement.source, placement.viewport);
        let draw = Draw {
            groups: &sized.groups,
            target: &sized.layer.view,
            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            viewport: ((0.0, 0.0), half_of(placement.viewport)),
            rect: [x, y, width, height],
            texel: [1.0 / size.width as f32, 1.0 / size.height as f32, 0.0, 0.0],
        };
        self.mesh.draw(queue, encoder, draw, rings);
        &sized.read
    }
}

#[cfg(test)]
mod tests;
