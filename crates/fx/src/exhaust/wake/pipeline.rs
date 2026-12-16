//! The wakes' draw: a copy of the scene under them, then the strips over the scene target, both
//! ahead of the post chain. No depth attachment: the fragment stage reads the scene's depth, for
//! what stands in front and for the soft edge.

use super::{MAX_STREAM_VERTICES, STREAMS, WakeVertex};
use oag_core::math::Mat4;
use std::num::NonZeroU64;
use wgpu::util::DeviceExt;

/// Streams one view can draw: a full grid's.
pub const MAX_STREAMS: usize = super::super::MAX_TRAILS * STREAMS;
const VERTEX_BYTES: u64 = std::mem::size_of::<WakeVertex>() as u64;
const PARAM_BYTES: u64 = 64 + 16 + 16;

/// What one view draws.
#[derive(Debug, Clone, Default)]
pub struct Placement {
    pub vertices: Vec<WakeVertex>,
    /// Points in each strip, three vertices a point, in the order `vertices` holds them.
    pub strips: Vec<usize>,
    pub view_projection: Mat4,
    pub projection: Mat4,
    /// The view's rectangle in the target.
    pub viewport: [f32; 4],
}

impl Placement {
    /// Whether there is a strip to draw.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.vertices.is_empty()
    }

    /// The camera's near plane, out of a projection onto a depth of `0` to `1`.
    fn near(&self) -> f32 {
        self.projection.w_axis.z / self.projection.z_axis.z
    }
}

/// What a size of target needs: the scene's copy, and the groups over it and the depth.
#[derive(Debug)]
struct Target {
    scene: wgpu::TextureView,
    depth: wgpu::TextureView,
    copy: wgpu::TextureView,
    copy_group: wgpu::BindGroup,
    group: wgpu::BindGroup,
}

/// The wakes' pipelines and buffers.
#[derive(Debug)]
pub struct Pipeline {
    strip: wgpu::RenderPipeline,
    copy: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    copy_layout: wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    sampler: wgpu::Sampler,
    params: wgpu::Buffer,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    target: std::cell::RefCell<Option<Target>>,
}

fn texture_entry(binding: u32, multisampled: bool, filterable: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled,
        },
        count: None,
    }
}

/// Two quads a segment: an edge to the centre, and the centre to the other edge.
fn strip_indices() -> Vec<u16> {
    (0..(MAX_STREAM_VERTICES / 3 - 1) as u16)
        .flat_map(|segment| {
            [0, 1].into_iter().flat_map(move |half| {
                let a = segment * 3 + half;
                [a, a + 1, a + 3, a + 1, a + 4, a + 3]
            })
        })
        .collect()
}

impl Pipeline {
    /// Builds the pipelines for a scene target of `format`; `multisampled` is whether the depth
    /// it reads is.
    #[must_use]
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, multisampled: bool) -> Self {
        let source = include_str!(concat!(env!("OUT_DIR"), "/wake.wgsl"));
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("wake"),
            source: wgpu::ShaderSource::Wgsl(if multisampled {
                source
                    .replace(
                        "var depth_tex: texture_2d<f32>;",
                        "var depth_tex: texture_multisampled_2d<f32>;",
                    )
                    .into()
            } else {
                source.into()
            }),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("wake"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: NonZeroU64::new(PARAM_BYTES),
                    },
                    count: None,
                },
                texture_entry(1, false, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                texture_entry(3, multisampled, false),
            ],
        });
        let copy_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("wake scene copy"),
            entries: &[texture_entry(1, false, true)],
        });
        let build =
            |label, group: &wgpu::BindGroupLayout, entries: (&str, &str), over, buffers: &[_]| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(
                        &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                            label: Some(label),
                            bind_group_layouts: &[Some(group)],
                            immediate_size: 0,
                        }),
                    ),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some(entries.0),
                        buffers,
                        compilation_options: Default::default(),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(entries.1),
                        targets: &[Some(wgpu::ColorTargetState {
                            format,
                            blend: over,
                            // The scene's alpha is the post chain's, not the wakes'.
                            write_mask: wgpu::ColorWrites::COLOR,
                        })],
                        compilation_options: Default::default(),
                    }),
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    multiview_mask: None,
                    cache: oag_gpu::driver_cache::handle(device).as_ref(),
                })
            };
        let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x2];
        let strip = build(
            "wake",
            &layout,
            ("vs_main", "fs_main"),
            Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::REPLACE,
            }),
            &[Some(wgpu::VertexBufferLayout {
                array_stride: VERTEX_BYTES,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &attributes,
            })],
        );
        let copy = build(
            "wake scene copy",
            &copy_layout,
            ("vs_copy", "fs_copy"),
            None,
            &[],
        );
        Self {
            strip,
            copy,
            layout,
            copy_layout,
            format,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("wake"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            params: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("wake"),
                size: PARAM_BYTES,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            vertices: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("wake"),
                size: (MAX_STREAMS * MAX_STREAM_VERTICES) as u64 * VERTEX_BYTES,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("wake"),
                contents: bytemuck::cast_slice(&strip_indices()),
                usage: wgpu::BufferUsages::INDEX,
            }),
            target: std::cell::RefCell::new(None),
        }
    }

    fn make_target(
        &self,
        device: &wgpu::Device,
        scene: &wgpu::TextureView,
        depth: &wgpu::TextureView,
    ) -> Target {
        let copy = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("wake scene copy"),
                size: scene.texture().size(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default());
        let copy_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("wake scene copy"),
            layout: &self.copy_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(scene),
            }],
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("wake"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&copy),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(depth),
                },
            ],
        });
        Target {
            scene: scene.clone(),
            depth: depth.clone(),
            copy,
            copy_group,
            group,
        }
    }

    /// Draws `placement` into `scene`, which is single-sampled, reading `depth`.
    pub fn encode(
        &self,
        device: &wgpu::Device,
        queue: &dyn oag_gpu::writes::Writes,
        encoder: &mut wgpu::CommandEncoder,
        scene: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        placement: &Placement,
    ) {
        if placement.is_empty() {
            return;
        }
        let mut target = self.target.borrow_mut();
        if target
            .as_ref()
            .is_none_or(|target| target.scene != *scene || target.depth != *depth)
        {
            *target = Some(self.make_target(device, scene, depth));
        }
        let target = target.as_ref().expect("made above");
        let [x, y, width, height] = placement.viewport;
        let mut params = [0.0_f32; (PARAM_BYTES / 4) as usize];
        params[..16].copy_from_slice(&placement.view_projection.to_cols_array());
        params[16..20].copy_from_slice(&placement.viewport);
        params[20] = placement.near();
        queue.write_buffer(&self.params, 0, bytemuck::cast_slice(&params));
        let count = placement
            .vertices
            .len()
            .min(MAX_STREAMS * MAX_STREAM_VERTICES);
        queue.write_buffer(
            &self.vertices,
            0,
            bytemuck::cast_slice(&placement.vertices[..count]),
        );
        let mut pass =
            |label: &'static str, view, load, draw: &dyn Fn(&mut wgpu::RenderPass<'_>)| {
                let stamp = oag_gpu::timing::stamp(label);
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(label),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: stamp.as_ref().map(oag_gpu::timing::Stamp::render_writes),
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                oag_gpu::perfprobe::marks::mark(&mut pass, label);
                pass.set_viewport(x, y, width, height, 0.0, 1.0);
                pass.set_scissor_rect(x as u32, y as u32, width as u32, height as u32);
                draw(&mut pass);
                oag_gpu::perfprobe::marks::close(&mut pass);
            };
        pass(
            "wake scene copy",
            &target.copy,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            &|pass| {
                pass.set_pipeline(&self.copy);
                pass.set_bind_group(0, &target.copy_group, &[]);
                pass.draw(0..3, 0..1);
            },
        );
        pass("wake", scene, wgpu::LoadOp::Load, &|pass| {
            pass.set_pipeline(&self.strip);
            pass.set_bind_group(0, &target.group, &[]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
            let mut base = 0;
            for &points in placement.strips.iter().take(MAX_STREAMS) {
                if points > 1 {
                    pass.draw_indexed(0..(points as u32 - 1) * 12, base, 0..1);
                }
                base += points as i32 * 3;
            }
        });
    }
}
