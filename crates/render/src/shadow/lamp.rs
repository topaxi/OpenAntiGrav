//! Wipeout HD's spot-light maps: the craft each lamp touches, as depth from the lamp.
//!
//! `Shadow_RenderSpotShadowMaps` (`0x0040ffe0`) draws one depth map for each of the eight lamps
//! nearest the camera that hold a craft: no colour, front faces culled, no depth bias, the
//! lamp's own projection
//! ([`spot-shadow-maps.md`](../../../../docs/ghidra/functions/ps3-hdfury-eu/spot-shadow-maps.md)).
//! Which lamps and which craft is the caller's choice; this is the pass.
//!
//! **Ours**: the maps are squares of one layer of the scene's depth array
//! ([`oag_mesh_render::mesh_render::spot_table::lamp_square`]) and not a texture each, since the
//! scene group already binds every sampled texture WebGPU allows by default, and they hold 32
//! bits where the original's hold 16.

use oag_core::math::Mat4;
use oag_mesh::mesh::GpuVertex;
use oag_mesh_render::mesh_render::SHADOW_DEPTH_FORMAT;
use oag_mesh_render::mesh_render::spot_table::{LAMP_LAYER, LAMP_MAPS, lamp_square};

use super::layer_uniforms::LayerUniforms;
use super::map::{Caster, DEPTH_LAYERS};

const _: () = assert!(LAMP_LAYER == DEPTH_LAYERS);

/// Bytes per caster uniform: one `mat4x4`, padded to the dynamic-offset alignment.
const UNIFORM_STRIDE: u64 = 256;

/// The most casters one view draws: a craft casts into two lamps at most, and there are eight.
const MAX_DRAWS: usize = 16;

/// One craft in one lamp's map.
#[derive(Debug, Clone, Copy)]
pub struct LampDraw<'a> {
    /// The lamp's rank by distance, nearest first: which square it draws into.
    pub rank: usize,
    /// World to the lamp's clip space.
    pub matrix: Mat4,
    /// The craft.
    pub caster: Caster<'a>,
}

/// The lamp layer of a [`super::map::Map`]'s depth array, and the pass that fills it.
#[derive(Debug)]
pub struct Maps {
    view: wgpu::TextureView,
    size: u32,
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind: wgpu::BindGroup,
    staged: LayerUniforms,
    drawn: usize,
}

impl Maps {
    /// The pass over `depth`, a [`super::map::Map::depth_texture`] built with a lamp layer.
    #[must_use]
    pub fn new(device: &wgpu::Device, depth: &wgpu::Texture) -> Self {
        let view = depth.create_view(&wgpu::TextureViewDescriptor {
            label: Some("lamp shadow maps"),
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_array_layer: LAMP_LAYER,
            array_layer_count: Some(1),
            ..Default::default()
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lamp shadow caster"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!(concat!(env!("OUT_DIR"), "/caster.wgsl")).into(),
            ),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lamp shadow caster"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: std::num::NonZeroU64::new(64),
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lamp shadow caster"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("lamp shadow caster"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<GpuVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3],
                })],
                compilation_options: Default::default(),
            },
            fragment: None,
            primitive: wgpu::PrimitiveState {
                // The original's `SET_CULL_FACE` `0x404`: the map holds a craft's far side.
                cull_mode: Some(wgpu::Face::Front),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: SHADOW_DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: oag_gpu::driver_cache::handle(device).as_ref(),
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lamp shadow caster uniforms"),
            size: UNIFORM_STRIDE * MAX_DRAWS as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lamp shadow caster"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &uniforms,
                    offset: 0,
                    size: std::num::NonZeroU64::new(64),
                }),
            }],
        });
        Self {
            view,
            size: depth.width(),
            pipeline,
            uniforms,
            bind,
            staged: LayerUniforms::new(UNIFORM_STRIDE, MAX_DRAWS as u32),
            drawn: 0,
        }
    }

    /// Clears the layer to the far plane and draws each of `draws` into its lamp's square, and
    /// records nothing at all where `draws` is empty: no light then names a map.
    ///
    /// The matrices land with this call's one write, so a view's maps are only its own when its
    /// commands are submitted before the next view's are prepared.
    pub fn render(
        &mut self,
        queue: &dyn oag_gpu::writes::Writes,
        encoder: &mut wgpu::CommandEncoder,
        draws: &[LampDraw<'_>],
    ) {
        let draws = &draws[..draws.len().min(MAX_DRAWS)];
        self.drawn = draws.iter().map(|draw| draw.caster.ranges.len()).sum();
        if draws.is_empty() {
            return;
        }
        for (slot, draw) in draws.iter().enumerate() {
            self.staged.stage(slot, draw.matrix * draw.caster.model);
        }
        self.staged.write(queue, &self.uniforms);
        let stamp = oag_gpu::timing::stamp("lamp shadow maps");
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lamp shadow maps"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: stamp.as_ref().map(oag_gpu::timing::Stamp::render_writes),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        oag_gpu::perfprobe::marks::mark(&mut pass, "lamp shadow maps");
        pass.set_pipeline(&self.pipeline);
        for (slot, draw) in draws.iter().enumerate() {
            if draw.caster.ranges.is_empty() || draw.rank >= LAMP_MAPS {
                continue;
            }
            let (x, side) = lamp_square(draw.rank, self.size);
            pass.set_viewport(x as f32, 0.0, side as f32, side as f32, 0.0, 1.0);
            pass.set_scissor_rect(x, 0, side, side);
            pass.set_bind_group(0, &self.bind, &[(UNIFORM_STRIDE * slot as u64) as u32]);
            let mut cursor = draw.caster.geometry.cursor(&mut pass);
            pass.set_index_buffer(draw.caster.indices.slice(..), wgpu::IndexFormat::Uint32);
            for range in draw.caster.ranges {
                cursor.draw(&mut pass, range);
            }
        }
        oag_gpu::perfprobe::marks::close(&mut pass);
    }

    /// How many index ranges the last [`Self::render`] drew.
    #[must_use]
    pub fn draws(&self) -> usize {
        self.drawn
    }
}
