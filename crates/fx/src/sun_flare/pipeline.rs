//! The 2048-lineage flare's draw: an occlusion pass into a 1x1 float target per view, then the
//! quads in a pass of their own over the scene target, no depth attachment.
//!
//! The occlusion value never comes back to the CPU: the flare's vertex stage loads the texel, as
//! Omega's fragment program samples its own 1x1 target. 2048's smoothing reads the view's
//! previous value from the other target of a pair, so each view (a split's included) keeps its
//! own history.

use super::{Atlas, MAX_QUADS, Occlusion, Placement, Setup};
use oag_mesh::mesh_render::fragment_options;
use wgpu::util::DeviceExt;

/// Floats per vertex: position, stretch, uv, split, rgb, then kind and texture as bits.
const VERTEX_FLOATS: usize = 12;
const VERTEX_BYTES: usize = VERTEX_FLOATS * 4;
const VERTICES: usize = MAX_QUADS * 6;
const OCCLUSION_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;

/// One view's occlusion history: two 1x1 targets, the one written last, and the bind groups
/// over them and the depth view they were made with.
#[derive(Debug)]
struct View {
    key: [u32; 4],
    targets: [wgpu::TextureView; 2],
    current: usize,
    fresh: bool,
    params: wgpu::Buffer,
    /// Occlusion pass groups, writing target `i` and reading `1 - i`.
    occlusion_groups: [wgpu::BindGroup; 2],
    /// Flare pass groups reading target `i`.
    flare_groups: [wgpu::BindGroup; 2],
    depth: wgpu::TextureView,
}

/// The flare's pipelines, textures and per-view state.
#[derive(Debug)]
pub struct Pipeline {
    flare: wgpu::RenderPipeline,
    occlusion: wgpu::RenderPipeline,
    flare_layout: wgpu::BindGroupLayout,
    occlusion_layout: wgpu::BindGroupLayout,
    textures: [wgpu::TextureView; 3],
    mask: wgpu::TextureView,
    sampler: wgpu::Sampler,
    vertices: wgpu::Buffer,
    flare_params: wgpu::Buffer,
    mode: f32,
    stale: f32,
    scale: f32,
    views: std::cell::RefCell<Vec<View>>,
}

fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    atlas: &Atlas,
    format: wgpu::TextureFormat,
) -> Option<wgpu::TextureView> {
    let base = atlas.levels.first()?;
    if atlas.width == 0
        || atlas.height == 0
        || base.len() != (atlas.width * atlas.height * 4) as usize
    {
        return None;
    }
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: atlas.width,
                height: atlas.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        },
        wgpu::util::TextureDataOrder::MipMajor,
        base,
    );
    Some(texture.create_view(&wgpu::TextureViewDescriptor::default()))
}

fn entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    ty: wgpu::BindingType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    }
}

fn texture(multisampled: bool, filterable: bool) -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled,
    }
}

const UNIFORM: wgpu::BindingType = wgpu::BindingType::Buffer {
    ty: wgpu::BufferBindingType::Uniform,
    has_dynamic_offset: false,
    min_binding_size: None,
};

fn shader(
    device: &wgpu::Device,
    label: &str,
    source: &str,
    multisampled: bool,
) -> wgpu::ShaderModule {
    let source = if multisampled {
        source.replace(
            "var depth_tex: texture_2d<f32>;",
            "var depth_tex: texture_multisampled_2d<f32>;",
        )
    } else {
        source.to_owned()
    };
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

impl Pipeline {
    /// Builds the pipelines for a pass writing `format` with `store`; `multisampled` is whether
    /// the depth attachment it reads is. `None` for a texture that will not upload, or a cone
    /// whose mask does.
    #[must_use]
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        store: oag_gpu::formats::SceneStore,
        multisampled: bool,
        setup: &Setup,
    ) -> Option<Self> {
        let [atlas, rays, ray2] = &setup.textures;
        let textures = [
            upload(
                device,
                queue,
                "sun flare atlas",
                atlas,
                wgpu::TextureFormat::Rgba8Unorm,
            )?,
            upload(
                device,
                queue,
                "sun flare rays",
                rays,
                wgpu::TextureFormat::Rgba8Unorm,
            )?,
            upload(
                device,
                queue,
                "sun flare h ray",
                ray2,
                wgpu::TextureFormat::Rgba8Unorm,
            )?,
        ];
        let (mode, stale, scale, mask) = match &setup.occlusion {
            // The mask is BC7 sRGB: the hardware decodes it before the mean, which its
            // normaliser undoes (`lens-flare.md`, "Occlusion on Omega").
            Occlusion::Cone {
                stale, scale, mask, ..
            } => (
                0.0,
                *stale,
                *scale,
                upload(
                    device,
                    queue,
                    "sun mask",
                    mask,
                    wgpu::TextureFormat::Rgba8UnormSrgb,
                )?,
            ),
            Occlusion::Query { .. } => {
                let blank = Atlas {
                    width: 1,
                    height: 1,
                    levels: vec![vec![0; 4]],
                };
                (
                    1.0,
                    0.0,
                    0.0,
                    upload(
                        device,
                        queue,
                        "sun mask",
                        &blank,
                        wgpu::TextureFormat::Rgba8Unorm,
                    )?,
                )
            }
        };
        let vertex_fragment = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
        let flare_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sun flare"),
            entries: &[
                entry(0, vertex_fragment, UNIFORM),
                entry(1, wgpu::ShaderStages::FRAGMENT, texture(false, true)),
                entry(2, wgpu::ShaderStages::FRAGMENT, texture(false, true)),
                entry(3, wgpu::ShaderStages::FRAGMENT, texture(false, true)),
                entry(
                    4,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                entry(5, wgpu::ShaderStages::VERTEX, texture(false, false)),
                entry(
                    6,
                    wgpu::ShaderStages::FRAGMENT,
                    texture(multisampled, false),
                ),
            ],
        });
        let occlusion_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sun occlusion"),
            entries: &[
                entry(0, wgpu::ShaderStages::FRAGMENT, UNIFORM),
                entry(
                    1,
                    wgpu::ShaderStages::FRAGMENT,
                    texture(multisampled, false),
                ),
                entry(2, wgpu::ShaderStages::FRAGMENT, texture(false, false)),
                entry(3, wgpu::ShaderStages::FRAGMENT, texture(false, false)),
            ],
        });
        let flare_shader = shader(
            device,
            "sun flare",
            include_str!(concat!(env!("OUT_DIR"), "/sun_flare.wgsl")),
            multisampled,
        );
        let occlusion_shader = shader(
            device,
            "sun occlusion",
            include_str!(concat!(env!("OUT_DIR"), "/sun_occlusion.wgsl")),
            multisampled,
        );
        let layout = |label, group: &wgpu::BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(group)],
                immediate_size: 0,
            })
        };
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x2, 1 => Float32x2, 2 => Float32x2, 3 => Float32, 4 => Float32x3, 5 => Uint32x2
        ];
        let flare = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sun flare"),
            layout: Some(&layout("sun flare", &flare_layout)),
            vertex: wgpu::VertexState {
                module: &flare_shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: VERTEX_BYTES as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attributes,
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &flare_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    // Additive: every texel's alpha is 255 and every vertex alpha 1.0, so the
                    // source factor (2048's `SceGxmBlendInfo`, `0x8127df26`) does not change the sum.
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::REPLACE,
                    }),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
                compilation_options: fragment_options(format, store),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: oag_gpu::driver_cache::handle(device).as_ref(),
        });
        let occlusion = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sun occlusion"),
            layout: Some(&layout("sun occlusion", &occlusion_layout)),
            vertex: wgpu::VertexState {
                module: &occlusion_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &occlusion_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: OCCLUSION_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: oag_gpu::driver_cache::handle(device).as_ref(),
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sun flare"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sun flare"),
            size: (VERTICES * VERTEX_BYTES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let flare_params = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sun flare"),
            contents: bytemuck::cast_slice(&[mode, 0.0_f32, 0.0, 0.0]),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        Some(Self {
            flare,
            occlusion,
            flare_layout,
            occlusion_layout,
            textures,
            mask,
            sampler,
            vertices,
            flare_params,
            mode,
            stale,
            scale,
            views: std::cell::RefCell::new(Vec::new()),
        })
    }

    fn make_view(&self, device: &wgpu::Device, key: [u32; 4], depth: &wgpu::TextureView) -> View {
        let target = |label| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: OCCLUSION_FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let targets = [target("sun occlusion a"), target("sun occlusion b")];
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sun occlusion"),
            size: 48,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (occlusion_groups, flare_groups) = self.groups(device, &params, &targets, depth);
        View {
            key,
            targets,
            current: 0,
            fresh: true,
            params,
            occlusion_groups,
            flare_groups,
            depth: depth.clone(),
        }
    }

    fn groups(
        &self,
        device: &wgpu::Device,
        params: &wgpu::Buffer,
        targets: &[wgpu::TextureView; 2],
        depth: &wgpu::TextureView,
    ) -> ([wgpu::BindGroup; 2], [wgpu::BindGroup; 2]) {
        fn view(v: &wgpu::TextureView) -> wgpu::BindingResource<'_> {
            wgpu::BindingResource::TextureView(v)
        }
        let occlusion = |i: usize| {
            oag_gpu::perfprobe::bind_group(
                device,
                &wgpu::BindGroupDescriptor {
                    label: Some("sun occlusion"),
                    layout: &self.occlusion_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: params.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: view(depth),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: view(&self.mask),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: view(&targets[1 - i]),
                        },
                    ],
                },
            )
        };
        let flare = |i: usize| {
            oag_gpu::perfprobe::bind_group(
                device,
                &wgpu::BindGroupDescriptor {
                    label: Some("sun flare"),
                    layout: &self.flare_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: self.flare_params.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: view(&self.textures[0]),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: view(&self.textures[1]),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: view(&self.textures[2]),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 5,
                            resource: view(&targets[i]),
                        },
                        wgpu::BindGroupEntry {
                            binding: 6,
                            resource: view(depth),
                        },
                    ],
                },
            )
        };
        ([occlusion(0), occlusion(1)], [flare(0), flare(1)])
    }

    /// Records the occlusion pass and the flare of `placement` over `target`, reading `depth`.
    /// The flare pass is clipped to the placement's viewport. The vertex buffer is written
    /// through `queue`, kept between calls: a caller draws one view per submission.
    pub fn encode(
        &self,
        device: &wgpu::Device,
        queue: &dyn oag_gpu::writes::Writes,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        placement: &Placement,
    ) {
        let [x, y, w, h] = placement.viewport;
        let key = [x as u32, y as u32, w as u32, h as u32];
        let mut views = self.views.borrow_mut();
        let index = match views.iter().position(|v| v.key == key) {
            Some(i) => i,
            None => {
                views.push(self.make_view(device, key, depth));
                views.len() - 1
            }
        };
        let view = &mut views[index];
        if view.depth != *depth {
            let (o, f) = self.groups(device, &view.params, &view.targets, depth);
            view.occlusion_groups = o;
            view.flare_groups = f;
            view.depth = depth.clone();
        }
        let write = 1 - view.current;
        let probe = placement.probe;
        let params: [f32; 12] = [
            probe.centre[0],
            probe.centre[1],
            probe.radius,
            probe.depth,
            x,
            y,
            w,
            h,
            self.mode,
            self.stale,
            self.scale,
            if view.fresh { 1.0 } else { 0.0 },
        ];
        queue.write_buffer(&view.params, 0, bytemuck::cast_slice(&params));
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sun occlusion"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view.targets[write],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.occlusion);
            pass.set_bind_group(0, &view.occlusion_groups[write], &[]);
            pass.draw(0..3, 0..1);
        }
        view.current = write;
        view.fresh = false;

        let mut words = vec![0_u32; placement.quads.len() * 6 * VERTEX_FLOATS];
        for (quad, out) in placement
            .quads
            .iter()
            .take(MAX_QUADS)
            .zip(words.as_chunks_mut::<{ 6 * VERTEX_FLOATS }>().0)
        {
            // Two triangles: near-left, near-right, far-left; far-left, near-right, far-right.
            for (slot, corner) in [0_usize, 1, 2, 2, 1, 3].into_iter().enumerate() {
                let far = corner >= 2;
                let stretch = if far { quad.stretch } else { [0.0; 2] };
                let v = &mut out[slot * VERTEX_FLOATS..(slot + 1) * VERTEX_FLOATS];
                let floats = [
                    quad.corners[corner][0],
                    quad.corners[corner][1],
                    stretch[0],
                    stretch[1],
                    quad.uv[corner][0],
                    quad.uv[corner][1],
                    quad.split,
                    quad.rgb[0],
                    quad.rgb[1],
                    quad.rgb[2],
                ];
                for (dst, f) in v.iter_mut().zip(floats) {
                    *dst = f.to_bits();
                }
                v[10] = quad.kind as u32;
                v[11] = quad.texture as u32;
            }
        }
        let count = (placement.quads.len().min(MAX_QUADS) * 6) as u32;
        if count == 0 {
            return;
        }
        queue.write_buffer(&self.vertices, 0, bytemuck::cast_slice(&words));
        let stamp = oag_gpu::timing::stamp("sun flare");
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sun flare"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: stamp.as_ref().map(oag_gpu::timing::Stamp::render_writes),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        oag_gpu::perfprobe::marks::mark(&mut pass, "sun flare");
        pass.set_viewport(x, y, w, h, 0.0, 1.0);
        pass.set_scissor_rect(x as u32, y as u32, w as u32, h as u32);
        pass.set_pipeline(&self.flare);
        pass.set_bind_group(0, &view.flare_groups[write], &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.draw(0..count, 0..1);
        oag_gpu::perfprobe::marks::close(&mut pass);
    }
}
