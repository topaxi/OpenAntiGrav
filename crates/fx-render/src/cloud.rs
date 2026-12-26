//! The cloud field's pipeline, over [`oag_fx::cloud`]'s sprites.

use crate::pipeline::{self, PassShape, desc::*};
use oag_fx::cloud::{BLEND, GLOW_ERASING_BLEND, MAX_VERTICES};
use oag_fx::exhaust::FlareTexture;
use oag_mesh::mesh::GpuVertex;

/// What the last upload left to draw, as a value: a split screen records its views at once, so
/// each view keeps its own while a later view's upload refills the pipeline. `draw` draws it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Drawn {
    count: u32,
}

/// What [`Pipeline::draw`] binds: handles no upload replaces, cloned into a view's
/// recording so a later view's upload can run beside it (`crate::exhaust::Drawer`).
#[derive(Clone, Debug)]
pub struct Drawer {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    texture: wgpu::BindGroup,
    vertices: wgpu::Buffer,
}

/// The cloud draw pipeline: one texture, one blend class, in `psys::Pipeline`'s
/// shape rather than `exhaust::Pipeline`'s - there is no ribbon and no HD
/// variant here.
#[derive(Debug)]
pub struct Pipeline {
    drawer: Drawer,
    uniforms: wgpu::Buffer,
    /// Vertices actually uploaded by the last [`Pipeline::upload`].
    count: u32,
}

impl Pipeline {
    /// Builds the pipeline and uploads the cloud texture.
    ///
    /// `texture` is RGBA8, normally
    /// The title's cloud atlas, decoded. `format` must match the caller's render pass
    /// and `sample_count` its multisample state - see `mesh_render::build`.
    #[must_use]
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        // What the scene target stores - see `oag_display::scene_store::SceneStore`.
        store: oag_display::scene_store::SceneStore,
        texture: &FlareTexture,
        sample_count: u32,
        look: &oag_title::clouds::CloudLook,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cloud"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!(concat!(env!("OUT_DIR"), "/cloud.wgsl")).into(),
            ),
        });

        let mut constants = oag_mesh_render::mesh_render::linear_constants(format, store).to_vec();
        if look.linear_vertex_colour {
            constants.push(("linear_vertex_colour", 1.0));
        }

        let uniform_layout = pipeline::bind_group_layout(
            device,
            "cloud uniforms",
            &[Binding::uniform(0, Stages::Vertex)],
        );
        let texture_layout = pipeline::bind_group_layout(
            device,
            "cloud texture",
            &[Binding::texture(0), Binding::sampler(1)],
        );
        let pipeline = pipeline::lower(
            PassShape {
                device,
                format,
                sample_count,
                velocity: oag_mesh_render::mesh_render::Velocity::Write,
            },
            &pipeline::pipeline_layout(device, "cloud", &[&uniform_layout, &texture_layout]),
            &shader,
            &Description {
                label: "cloud",
                vertex: "vs_main",
                fragment: "fs_main",
                constants: &constants,
                buffers: &[VertexBuffer {
                    stride: std::mem::size_of::<GpuVertex>() as u64,
                    attributes: &MESH_ATTRIBUTES,
                }],
                topology: Topology::TriangleList,
                // A camera-facing quad has no meaningful winding - measured
                // off (`Gu_Disable(GU_CULL_FACE)`) as well as structurally
                // necessary.
                cull: Cull::None,
                depth: Some(Depth::read(Compare::Less)),
                colour: Colour {
                    format: ColourFormat::Scene,
                    blend: Some(if look.erases_glow_mask {
                        GLOW_ERASING_BLEND
                    } else {
                        BLEND
                    }),
                    // The PSP masks the alpha channel out of every write; HD's
                    // draw scales it, and it is the bloom's glow mask there.
                    writes: if look.erases_glow_mask {
                        Writes::Rgba
                    } else {
                        Writes::Rgb
                    },
                },
                velocity: pipeline::desc::Velocity::Masked,
                multisampled: true,
            },
        );
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cloud uniforms"),
            size: oag_mesh_render::mesh_render::UNIFORMS_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cloud uniforms"),
            layout: &uniform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });

        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cloud vertices"),
            size: (MAX_VERTICES * std::mem::size_of::<GpuVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let texture = bind_texture(device, queue, &texture_layout, texture);

        Self {
            drawer: Drawer {
                pipeline,
                bind_group,
                texture,
                vertices,
            },
            uniforms,
            count: 0,
        }
    }

    /// Uploads this frame's camera matrix and geometry.
    pub fn upload(
        &mut self,
        queue: &dyn oag_gpu::writes::Writes,
        view_projection: &[[f32; 4]; 4],
        vertices: &[GpuVertex],
    ) {
        let mut block = [[0.0f32; 4]; 8];
        block[..4].copy_from_slice(view_projection);
        block[4] = [1.0, 0.0, 0.0, 0.0];
        block[5] = [0.0, 1.0, 0.0, 0.0];
        block[6] = [0.0, 0.0, 1.0, 0.0];
        block[7] = [0.0, 0.0, 0.0, 1.0];
        queue.write_buffer(&self.uniforms, 0, bytemuck::cast_slice(&block));

        let n = vertices.len().min(MAX_VERTICES);
        queue.write_buffer(
            &self.drawer.vertices,
            0,
            bytemuck::cast_slice(&vertices[..n]),
        );
        self.count = n as u32;
    }

    /// What the last upload left to draw, for [`Self::draw`].
    #[must_use]
    pub fn drawn(&self) -> Drawn {
        Drawn { count: self.count }
    }

    /// Draws into a pass the caller already opened: [`Drawer::draw`].
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, drawn: Drawn) {
        self.drawer.draw(pass, drawn);
    }

    /// The handles [`Self::draw`] binds.
    #[must_use]
    pub fn drawer(&self) -> &Drawer {
        &self.drawer
    }
}

impl Drawer {
    /// Draws into a pass the caller already opened.
    ///
    /// Must be issued after the opaque geometry, for the same depth-write-off
    /// reason `exhaust::Pipeline::draw` documents. Drawn after the sky and
    /// before the track's own transparent surfaces is closest to the
    /// original's own distance-sorted submission, though this project does
    /// not reproduce that sort - see `race::Scene`.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, drawn: Drawn) {
        if drawn.count == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_bind_group(1, &self.texture, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.draw(0..drawn.count, 0..1);
    }
}

/// Uploads `texture` and builds the two-entry bind group `Pipeline::new`
/// wants.
///
/// Not `exhaust::FlareTexture::bind`: that method's bind group always has a
/// **third** entry (the ribbon's second texture, HD-only), which this
/// pipeline's layout has no matching slot for. `FlareTexture`'s fields are
/// public for exactly this - a second consumer with a different bind-group
/// shape uploads them itself rather than fighting the first consumer's
/// layout.
fn bind_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    texture: &FlareTexture,
) -> wgpu::BindGroup {
    let gpu_texture = crate::texture::upload(texture, device, queue, "cloud texture");
    let view = gpu_texture.create_view(&wgpu::TextureViewDescriptor::default());
    // The shared texture is sampled `0..1` per sprite corner - see
    // `quad` - so clamping rather than repeating matches how the flare's
    // own single-texture sampler is built.
    let sampler = oag_gpu::texture::clamp_linear_sampler(device, "cloud texture");
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("cloud texture"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    })
}
