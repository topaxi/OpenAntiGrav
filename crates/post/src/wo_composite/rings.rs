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

/// The pass, and the targets a scene size needs.
#[derive(Debug)]
pub(super) struct Pass {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    depth_layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    sized: Option<Sized>,
}

#[derive(Debug)]
struct Sized {
    layer: Target,
    scene: wgpu::TextureView,
    scene_group: wgpu::BindGroup,
    depth: wgpu::TextureView,
    depth_group: wgpu::BindGroup,
    /// Binds the layer for the composite.
    read: wgpu::BindGroup,
}

impl Pass {
    /// Builds the pipeline; `multisampled` is whether the depth it reads is.
    pub(super) fn new(device: &wgpu::Device, multisampled: bool) -> Self {
        let source = if multisampled {
            include_str!(concat!(env!("OUT_DIR"), "/wo_rings_msaa.wgsl"))
        } else {
            include_str!(concat!(env!("OUT_DIR"), "/wo_rings.wgsl"))
        };
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("wo rings"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("wo rings"),
            entries: &pass::source_entries(wgpu::ShaderStages::VERTEX_FRAGMENT),
        });
        let depth_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("wo rings depth"),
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
                label: Some("wo rings"),
                bind_group_layouts: &[Some(&layout), Some(&depth_layout)],
                immediate_size: 0,
            }),
            "wo rings",
            "vs_ring",
            "fs_ring",
            wgpu::ColorTargetState {
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                ..pass::replacing(FORMAT)
            },
        );
        Self {
            pipeline,
            layout,
            depth_layout,
            uniform: pass::uniform_buffer::<Frame>(device, "wo rings"),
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
                scene_group: pass::source_group(
                    device,
                    "wo rings",
                    &self.layout,
                    scene,
                    sampler,
                    &self.uniform,
                ),
                depth: rings.depth.clone(),
                depth_group: pass::group(
                    device,
                    "wo rings depth",
                    &self.depth_layout,
                    &[wgpu::BindingResource::TextureView(&rings.depth)],
                ),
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
        let mut frame = Frame {
            projection: rings.projection.to_cols_array(),
            rect: [x, y, width, height].map(|v| v as f32),
            texel: [1.0 / size.width as f32, 1.0 / size.height as f32, 0.0, 0.0],
            rings: [Ring::default(); MAX_RINGS],
        };
        let count = rings.rings.len().min(MAX_RINGS);
        frame.rings[..count].copy_from_slice(&rings.rings[..count]);
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&frame));
        pass::draw_with(
            encoder,
            "wo rings",
            &self.pipeline,
            &[&sized.scene_group, &sized.depth_group],
            &sized.layer.view,
            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            (0.0, 0.0),
            half_of(placement.viewport),
            count as u32 * RING_VERTICES,
        );
        &sized.read
    }
}

#[cfg(test)]
mod tests;
