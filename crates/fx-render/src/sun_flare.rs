//! The 2048-lineage flare's draw: an occlusion pass into a 1x1 float target per view, then the
//! quads in a pass of their own over the scene target, no depth attachment.
//!
//! The occlusion value never comes back to the CPU: the flare's vertex stage loads the texel, as
//! Omega's fragment program samples its own 1x1 target. 2048's smoothing reads the view's
//! previous value from the other target of a pair, so each view (a split's included) keeps its
//! own history, and so does each stereo eye.

use crate::pipeline::{self, PassShape, desc::*};
use oag_fx::sun_flare::{
    Atlas, Kind, MAX_QUADS, MAX_SPRITES, Occlusion, Placement, Setup, Texture,
};
use oag_mesh::mesh::{Blend, BlendFactor, BlendTerm};
use oag_mesh_render::mesh_render::linear_constants;
use wgpu::util::DeviceExt;

/// Floats per vertex: position, stretch, uv, split, rgb, then kind and texture as bits.
const VERTEX_FLOATS: usize = 12;
const VERTEX_BYTES: usize = VERTEX_FLOATS * 4;
const VERTICES: usize = (MAX_QUADS + MAX_SPRITES) * 6;
/// Texels of the occlusion target: the sun's, then one per sprite slot.
const OCCLUSION_WIDTH: u32 = 1 + MAX_SPRITES as u32;
/// The occlusion pass's uniform: the sun's 12 floats, the projection's 8, then each sprite slot's
/// sphere and each one's bounds.
const OCCLUSION_PARAM_BYTES: u64 = 48 + 32 + MAX_SPRITES as u64 * 32;
/// The flare pass's uniform: the mode, the sprite matrix and axes, and the sprite law.
const FLARE_PARAM_BYTES: u64 = 16 + 64 + 16 * 4;
const OCCLUSION_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;

/// One view's occlusion history: two 1x1 targets, the one written last, and the bind groups
/// over them and the depth view they were made with.
#[derive(Debug)]
struct View {
    /// The viewport's `x, y, width, height`, then 1 for the right stereo eye.
    key: [u32; 5],
    /// Whether the occlusion pass has written both targets, so the one not current holds the
    /// value the current one was smoothed from.
    stepped: bool,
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
    sprite_texture: wgpu::TextureView,
    sprite_lod_bias: f32,
    mask: wgpu::TextureView,
    sampler: wgpu::Sampler,
    vertices: wgpu::Buffer,
    flare_params: wgpu::Buffer,
    mode: f32,
    stale: f32,
    scale: f32,
    views: std::cell::RefCell<Vec<View>>,
}

/// What every flare texture is stored as.
const TEXTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    atlas: &Atlas,
    format: wgpu::TextureFormat,
    chain: bool,
) -> Option<wgpu::TextureView> {
    let base = atlas.levels.first()?;
    if atlas.width == 0
        || atlas.height == 0
        || base.len() != (atlas.width * atlas.height * 4) as usize
    {
        return None;
    }
    // The levels in `atlas.levels` each at their stored size, stopping at the first that is not.
    let levels = if chain {
        (0..atlas.levels.len())
            .take_while(|&n| {
                let (w, h) = ((atlas.width >> n).max(1), (atlas.height >> n).max(1));
                atlas.levels[n].len() == (w * h * 4) as usize
            })
            .count()
            .max(1)
    } else {
        1
    };
    let data: Vec<u8> = atlas.levels[..levels].concat();
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: atlas.width,
                height: atlas.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        },
        wgpu::util::TextureDataOrder::MipMajor,
        &data,
    );
    Some(texture.create_view(&wgpu::TextureViewDescriptor::default()))
}

const ATTRIBUTES: [Attribute; 6] = packed([
    (0, AttributeFormat::Float32x2),
    (1, AttributeFormat::Float32x2),
    (2, AttributeFormat::Float32x2),
    (3, AttributeFormat::Float32),
    (4, AttributeFormat::Float32x3),
    (5, AttributeFormat::Uint32x2),
]);

const fn texture(multisampled: bool, filterable: bool) -> BindingKind {
    BindingKind::Texture {
        filterable,
        multisampled,
    }
}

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
        store: oag_display::scene_store::SceneStore,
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
                TEXTURE_FORMAT,
                false,
            )?,
            upload(device, queue, "sun flare rays", rays, TEXTURE_FORMAT, false)?,
            upload(
                device,
                queue,
                "sun flare h ray",
                ray2,
                TEXTURE_FORMAT,
                false,
            )?,
        ];
        let blank = Atlas {
            width: 1,
            height: 1,
            levels: vec![vec![0; 4]],
        };
        let sprite_texture = upload(
            device,
            queue,
            "sprite flare",
            setup.sprite_texture.as_ref().unwrap_or(&blank),
            TEXTURE_FORMAT,
            true,
        )?;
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
                    false,
                )?,
            ),
            Occlusion::Query { .. } => (
                1.0,
                0.0,
                0.0,
                upload(device, queue, "sun mask", &blank, TEXTURE_FORMAT, false)?,
            ),
        };
        let flare_layout = pipeline::bind_group_layout(
            device,
            "sun flare",
            &[
                Binding::uniform(0, Stages::VertexFragment),
                Binding::texture(1),
                Binding::texture(2),
                Binding::texture(3),
                Binding::sampler(4),
                Binding::new(5, Stages::Vertex, texture(false, false)),
                Binding::new(6, Stages::Fragment, texture(multisampled, false)),
                Binding::texture(7),
            ],
        );
        let occlusion_layout = pipeline::bind_group_layout(
            device,
            "sun occlusion",
            &[
                Binding::uniform(0, Stages::Fragment),
                Binding::new(1, Stages::Fragment, texture(multisampled, false)),
                Binding::new(2, Stages::Fragment, texture(false, false)),
                Binding::new(3, Stages::Fragment, texture(false, false)),
            ],
        );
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
        let linear = linear_constants(format, store);
        let flare = pipeline::lower(
            PassShape::single(device, format),
            &pipeline::pipeline_layout(device, "sun flare", &[&flare_layout]),
            &flare_shader,
            &Description {
                label: "sun flare",
                vertex: "vs_main",
                fragment: "fs_main",
                constants: linear,
                buffers: &[VertexBuffer {
                    stride: VERTEX_BYTES as u64,
                    attributes: &ATTRIBUTES,
                }],
                topology: Topology::TriangleList,
                cull: Cull::None,
                depth: None,
                colour: Colour {
                    format: ColourFormat::Scene,
                    // Additive: every texel's alpha is 255 and every vertex alpha
                    // 1.0, so the source factor (2048's `SceGxmBlendInfo`,
                    // `0x8127df26`) does not change the sum.
                    blend: Some(Blend {
                        colour: BlendTerm {
                            src: BlendFactor::One,
                            dst: BlendFactor::One,
                        },
                        alpha: BlendTerm {
                            src: BlendFactor::One,
                            dst: BlendFactor::Zero,
                        },
                    }),
                    writes: Writes::Rgb,
                },
                velocity: pipeline::desc::Velocity::Absent,
                multisampled: false,
            },
        );
        let occlusion = pipeline::lower(
            PassShape::single(device, format),
            &pipeline::pipeline_layout(device, "sun occlusion", &[&occlusion_layout]),
            &occlusion_shader,
            &Description {
                label: "sun occlusion",
                vertex: "vs_main",
                fragment: "fs_main",
                constants: &[],
                buffers: &[],
                topology: Topology::TriangleList,
                cull: Cull::None,
                depth: None,
                colour: Colour {
                    format: ColourFormat::R32Float,
                    blend: None,
                    writes: Writes::Rgba,
                },
                velocity: pipeline::desc::Velocity::Absent,
                multisampled: false,
            },
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sun flare"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sun flare"),
            size: (VERTICES * VERTEX_BYTES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let flare_params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sun flare"),
            size: FLARE_PARAM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Some(Self {
            flare,
            occlusion,
            flare_layout,
            occlusion_layout,
            textures,
            sprite_texture,
            sprite_lod_bias: setup.sprite_lod_bias,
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

    fn make_view(&self, device: &wgpu::Device, key: [u32; 5], depth: &wgpu::TextureView) -> View {
        let target = |label| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: OCCLUSION_WIDTH,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: OCCLUSION_FORMAT,
                    // Copied from one eye's history to the other's, and read by a test.
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_SRC
                        | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let targets = [target("sun occlusion a"), target("sun occlusion b")];
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sun occlusion"),
            size: OCCLUSION_PARAM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (occlusion_groups, flare_groups) = self.groups(device, &params, &targets, depth);
        View {
            key,
            stepped: false,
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
                        wgpu::BindGroupEntry {
                            binding: 7,
                            resource: view(&self.sprite_texture),
                        },
                    ],
                },
            )
        };
        ([occlusion(0), occlusion(1)], [flare(0), flare(1)])
    }

    /// Starts the right eye's history from the value the left one was smoothed from in this
    /// frame, so two eyes that see the same stay equal. The left eye is drawn first. With no
    /// earlier value there, `right` stays fresh, as the left was.
    fn take_history(encoder: &mut wgpu::CommandEncoder, views: &[View], right: &mut View) {
        let [x, y, w, h, _] = right.key;
        let Some(left) = views.iter().find(|v| v.key == [x, y, w, h, 0] && v.stepped) else {
            return;
        };
        encoder.copy_texture_to_texture(
            left.targets[1 - left.current].texture().as_image_copy(),
            right.targets[right.current].texture().as_image_copy(),
            wgpu::Extent3d {
                width: OCCLUSION_WIDTH,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        right.fresh = false;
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
        let right = u32::from(placement.eye == Some(true));
        let key = [x as u32, y as u32, w as u32, h as u32, right];
        let mut views = self.views.borrow_mut();
        if placement.eye.is_none() {
            // A mono frame moves the left eye's history alone; the right starts from it again.
            views.retain(|v| v.key[4] == 0);
        }
        let index = match views.iter().position(|v| v.key == key) {
            Some(i) => i,
            None => {
                let mut view = self.make_view(device, key, depth);
                if right == 1 {
                    Self::take_history(encoder, &views, &mut view);
                }
                views.push(view);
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
        let mut params = vec![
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
        let projection = placement.projection;
        params.extend([
            projection.x_axis.x,
            projection.y_axis.y,
            projection.z_axis.x,
            projection.z_axis.y,
            projection.z_axis.z,
            projection.w_axis.z,
            placement.squeeze,
            0.0,
        ]);
        for probe in placement.sprite_probes {
            params.extend(probe.centre);
            params.push(probe.radius);
        }
        for probe in placement.sprite_probes {
            params.extend(probe.bounds);
        }
        queue.write_buffer(&view.params, 0, bytemuck::cast_slice(&params));
        let mut flare_params = vec![self.mode, self.sprite_lod_bias, 0.0, 0.0];
        if let Some((law, view_projection, right, up)) = placement.sprite_view {
            flare_params.extend(view_projection.to_cols_array());
            flare_params.extend([right.x, right.y, right.z, 0.0, up.x, up.y, up.z, 0.0]);
            flare_params.extend([law.radius_min, law.radius, law.jitter_span, law.opacity_max]);
            flare_params.extend([law.size_clamp, law.scale, law.aspect, law.cutoff]);
        }
        flare_params.resize((FLARE_PARAM_BYTES / 4) as usize, 0.0);
        queue.write_buffer(&self.flare_params, 0, bytemuck::cast_slice(&flare_params));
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
        view.stepped = !view.fresh;
        view.current = write;
        view.fresh = false;

        let quad_count = placement.quads.len().min(MAX_QUADS);
        let sprite_count = placement.sprites.len().min(MAX_SPRITES);
        let mut words = vec![0_u32; (quad_count + sprite_count) * 6 * VERTEX_FLOATS];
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
        for (sprite, out) in placement
            .sprites
            .iter()
            .take(MAX_SPRITES)
            .zip(words.as_chunks_mut::<{ 6 * VERTEX_FLOATS }>().0[quad_count..].iter_mut())
        {
            // The quad's six corners as `Exhaust`'s `quad` winds them: bl, br, tl, br, tr, tl.
            let corners = [
                (-1.0, -1.0),
                (1.0, -1.0),
                (-1.0, 1.0),
                (1.0, -1.0),
                (1.0, 1.0),
                (-1.0, 1.0),
            ];
            for (v, (sx, sy)) in out
                .as_chunks_mut::<VERTEX_FLOATS>()
                .0
                .iter_mut()
                .zip(corners)
            {
                let floats = [
                    sx,
                    sy,
                    sprite.base,
                    sprite.jitter,
                    (sx + 1.0) / 2.0,
                    (1.0 - sy) / 2.0,
                    sprite.slot as f32,
                    sprite.centre.x,
                    sprite.centre.y,
                    sprite.centre.z,
                ];
                for (dst, f) in v.iter_mut().zip(floats) {
                    *dst = f.to_bits();
                }
                v[10] = Kind::Sprite as u32;
                v[11] = Texture::Sprite as u32;
            }
        }
        let count = ((quad_count + sprite_count) * 6) as u32;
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

#[cfg(test)]
mod tests;
