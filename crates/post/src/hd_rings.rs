//! HD / Fury's shockwave rings on the GPU: `Shockwave_Draw` (`0x003f6770`), which draws them
//! into the scene itself, after the bloom ladder has read it and before the exposure resolve
//! (`docs/ghidra/functions/ps3-hdfury-eu/plasma.md`, "The program and where it draws").
//!
//! The mesh and the vertex program are [`crate::wo_composite::rings`]'s. What differs is the
//! fragment program, the blend and the target: a ring samples a copy of the scene taken before
//! the first ring, as the pass writes the texture it would otherwise read. Which buffer the
//! original samples is not identified. Nothing here runs on a frame with no ring.

use crate::pass;
use crate::wo_composite::rings::MAX_RINGS;
use crate::wo_composite::{Ring, Rings};

/// `32` segments of three bands of two triangles.
const RING_VERTICES: u32 = 32 * 3 * 6;

/// The uniform `wo_rings.wesl` declares.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Frame {
    projection: [f32; 16],
    rect: [f32; 4],
    texel: [f32; 4],
    rings: [Ring; MAX_RINGS],
}

/// The pass, and the copy of the scene it samples.
#[derive(Debug)]
pub struct Pass {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    depth_layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    sampler: wgpu::Sampler,
    sized: Option<Sized>,
}

#[derive(Debug)]
struct Sized {
    copy: wgpu::Texture,
    scene_group: wgpu::BindGroup,
    depth: wgpu::TextureView,
    depth_group: wgpu::BindGroup,
}

impl Pass {
    /// Builds the pipeline for a scene target of `format`; `multisampled` is whether the depth it
    /// reads is.
    #[must_use]
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, multisampled: bool) -> Self {
        let source = if multisampled {
            include_str!(concat!(env!("OUT_DIR"), "/wo_rings_msaa.wgsl"))
        } else {
            include_str!(concat!(env!("OUT_DIR"), "/wo_rings.wgsl"))
        };
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hd rings"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hd rings"),
            entries: &pass::source_entries(wgpu::ShaderStages::VERTEX_FRAGMENT),
        });
        let depth_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hd rings depth"),
            entries: &[pass::texture_entry(
                0,
                wgpu::ShaderStages::FRAGMENT,
                false,
                multisampled,
            )],
        });
        // `0x302, 0x303` on colour and on alpha alike.
        let over = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::SrcAlpha,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = pass::mesh_pipeline(
            device,
            &shader,
            &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("hd rings"),
                bind_group_layouts: &[Some(&layout), Some(&depth_layout)],
                immediate_size: 0,
            }),
            "hd rings",
            "vs_ring",
            "fs_ring_hd",
            wgpu::ColorTargetState {
                blend: Some(wgpu::BlendState {
                    color: over,
                    alpha: over,
                }),
                ..pass::replacing(format)
            },
        );
        Self {
            pipeline,
            layout,
            depth_layout,
            uniform: pass::uniform_buffer::<Frame>(device, "hd rings"),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("hd rings"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            sized: None,
        }
    }

    /// Draws `rings` into `scene` over the view's rectangle `(x, y, width, height)`. `scene` has
    /// to allow `COPY_SRC`, and `view` is its own.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &dyn oag_gpu::writes::Writes,
        encoder: &mut wgpu::CommandEncoder,
        (scene, view): (&wgpu::Texture, &wgpu::TextureView),
        (x, y, width, height): (u32, u32, u32, u32),
        rings: &Rings,
    ) {
        let count = rings.rings.len().min(MAX_RINGS);
        if count == 0 {
            return;
        }
        let size = scene.size();
        if self.sized.as_ref().is_none_or(|sized| {
            sized.copy.size() != size
                || sized.copy.format() != scene.format()
                || sized.depth != rings.depth
        }) {
            self.sized = Some(self.build(device, scene, &rings.depth));
        }
        let sized = self.sized.as_ref().expect("made above");
        encoder.copy_texture_to_texture(scene.as_image_copy(), sized.copy.as_image_copy(), size);
        let columns = rings.projection.to_cols_array();
        // The picture's height over width, off the projection: a stereo eye packed into half
        // the columns has a rectangle of another shape than its picture.
        let shape = columns[0] / columns[5];
        let mut frame = Frame {
            projection: columns,
            rect: [x, y, width, height].map(|v| v as f32),
            texel: [
                1.0 / size.width as f32,
                1.0 / size.height as f32,
                shape,
                0.0,
            ],
            rings: [Ring::default(); MAX_RINGS],
        };
        frame.rings[..count].copy_from_slice(&rings.rings[..count]);
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&frame));
        pass::draw_with(
            encoder,
            "hd rings",
            &self.pipeline,
            &[&sized.scene_group, &sized.depth_group],
            view,
            wgpu::LoadOp::Load,
            (x as f32, y as f32),
            (width, height),
            count as u32 * RING_VERTICES,
        );
    }

    fn build(
        &self,
        device: &wgpu::Device,
        scene: &wgpu::Texture,
        depth: &wgpu::TextureView,
    ) -> Sized {
        let copy = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hd rings scene"),
            size: scene.size(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: scene.format(),
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Sized {
            scene_group: pass::source_group(
                device,
                "hd rings",
                &self.layout,
                &copy.create_view(&wgpu::TextureViewDescriptor::default()),
                &self.sampler,
                &self.uniform,
            ),
            depth: depth.clone(),
            depth_group: pass::group(
                device,
                "hd rings depth",
                &self.depth_layout,
                &[wgpu::BindingResource::TextureView(depth)],
            ),
            copy,
        }
    }
}

#[cfg(test)]
mod tests;
