//! What every pass that draws casters through `caster.wgsl` is built from: the shader, one
//! matrix per slot of a uniform buffer, a depth-only pipeline and a depth-only pass.

use oag_mesh::mesh::GpuVertex;
use oag_mesh_render::mesh_render::SHADOW_DEPTH_FORMAT;

/// Bytes per caster uniform: one `mat4x4`, padded to the dynamic-offset alignment every
/// backend accepts.
pub(super) const UNIFORM_STRIDE: u64 = 256;

/// The bytes of a slot the shader reads.
const MATRIX: Option<std::num::NonZeroU64> = std::num::NonZeroU64::new(64);

/// The slope-scaled bias of a depth map a receiver compares its near side against. In the
/// rasterizer, which is where a depth bias belongs: a surface seen edge-on from the light spans
/// many depth units per texel, and a constant big enough for it detaches every other shadow from
/// what casts it. Chosen, not measured: nothing on any disc authors it.
pub(super) const SLOPE_BIAS: wgpu::DepthBiasState = wgpu::DepthBiasState {
    constant: 2,
    slope_scale: 3.0,
    clamp: 0.0,
};

/// The caster shader and the layout its one matrix is bound by.
#[derive(Debug)]
pub(super) struct CasterRig {
    pub(super) shader: wgpu::ShaderModule,
    layout: wgpu::BindGroupLayout,
    pub(super) pipeline_layout: wgpu::PipelineLayout,
}

impl CasterRig {
    /// `dynamic`: one bind group serves the whole buffer and an offset picks the slot, rather
    /// than a bind group per slot.
    pub(super) fn new(device: &wgpu::Device, label: &str, dynamic: bool) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(
                include_str!(concat!(env!("OUT_DIR"), "/caster.wgsl")).into(),
            ),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: dynamic,
                    min_binding_size: MATRIX.filter(|_| dynamic),
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        Self {
            shader,
            layout,
            pipeline_layout,
        }
    }

    /// A pipeline that writes depth and nothing else: no fragment stage, no colour target.
    pub(super) fn depth_pipeline(
        &self,
        device: &wgpu::Device,
        label: &str,
        cull_mode: Option<wgpu::Face>,
        depth_compare: wgpu::CompareFunction,
        bias: wgpu::DepthBiasState,
    ) -> wgpu::RenderPipeline {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&self.pipeline_layout),
            vertex: wgpu::VertexState {
                module: &self.shader,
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
                cull_mode,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: SHADOW_DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(depth_compare),
                stencil: Default::default(),
                bias,
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: oag_gpu::driver_cache::handle(device).as_ref(),
        })
    }

    /// A buffer of `slots` matrices, [`UNIFORM_STRIDE`] apart.
    pub(super) fn uniforms(device: &wgpu::Device, label: &str, slots: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: UNIFORM_STRIDE * slots,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// The bind group of the matrix in `slot` of `uniforms`; slot 0's serves every slot where
    /// the rig is dynamic.
    pub(super) fn bind(
        &self,
        device: &wgpu::Device,
        label: &str,
        uniforms: &wgpu::Buffer,
        slot: u64,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: uniforms,
                    offset: UNIFORM_STRIDE * slot,
                    size: MATRIX,
                }),
            }],
        })
    }
}

/// A pass over `view` alone, cleared to the far plane.
pub(super) fn begin_depth_pass<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    label: &str,
    view: &wgpu::TextureView,
    stamp: Option<&oag_gpu::timing::Stamp>,
) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.0),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: stamp.map(oag_gpu::timing::Stamp::render_writes),
        occlusion_query_set: None,
        multiview_mask: None,
    })
}
