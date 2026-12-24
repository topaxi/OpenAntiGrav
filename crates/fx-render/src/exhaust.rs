//! The exhaust's pipeline: the flare sprites and the ribbon, over the state in [`oag_fx::exhaust`].

use crate::pipeline::{self, PassShape, desc::*};
use oag_core::math::Vec3;
use oag_fx::exhaust::{BLEND, FlareTexture, MAX_TRAIL_VERTICES, MAX_VERTICES, TrailVertex};
use oag_mesh::mesh::{Blend, GpuVertex};

pub mod wake;

mod drawn;
pub use drawn::Drawn;

#[cfg(test)]
mod tests;

/// What [`Pipeline::draw`] binds: handles no upload replaces, so a view's recording can hold a
/// clone while a later view's upload runs beside it (a split's overlapped recording).
#[derive(Clone, Debug)]
pub struct Drawer {
    pipeline: wgpu::RenderPipeline,
    /// The ribbon's own pipeline: identical but for [`oag_fx::exhaust::TRAIL_BLEND`], because
    /// the original's trail display list sets a different blend than the
    /// flare's (`GU_FIX`/`GU_FIX` against `GU_SRC_ALPHA`/`GU_FIX`).
    trail_pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    texture: wgpu::BindGroup,
    vertices: wgpu::Buffer,
    /// `Data\Tex\engineFlare\Engine_noise.mip`, the ribbon's own texture.
    ///
    /// The original binds one of three slots per layer
    /// (`g_engine_noise_textures[...]`); all three hold the same handle, so one
    /// bind group covers it.
    noise: wgpu::BindGroup,
    trail_vertices: wgpu::Buffer,
}

/// The flare's draw pipeline: the first blended, depth-tested pipeline in this
/// crate.
///
/// # Why depth write is off
///
/// Not a stylistic choice. The original resolves its own transparency ordering
/// with a 20-bit back-to-front sort key spanning 3,000 world units
/// (`ExhaustFlare_Submit`, and `Gfx_FlushRenderManager` is what sorts it), so it
/// never depends on writing depth for a transparent. Depth *test* stays on, so
/// the hull still occludes the flare correctly; depth *write* is off so the flare
/// cannot occlude anything drawn after it, including another ship's flare.
///
/// Everything else matches `mesh_render`'s pipeline exactly, because the exhaust
/// is a third `set_pipeline` inside that pass rather than a pass of its own:
/// same target format, same [`oag_mesh_render::mesh_render::DEPTH_FORMAT`], sample count 1,
/// and the same 128-byte uniform block so
/// [`oag_mesh_render::mesh_render::UNIFORMS_SIZE`] describes both.
#[derive(Debug)]
pub struct Pipeline {
    drawer: Drawer,
    uniforms: wgpu::Buffer,
    /// Vertices actually uploaded by the last [`Pipeline::upload`].
    count: u32,
    trail_count: u32,
    flare_count: u32,
}

impl Pipeline {
    /// Builds the pipeline and uploads the flare texture.
    ///
    /// `flare` is RGBA8, normally
    /// `Data\Tex\EngineFlare\grabbedEngineFlare128x64x8.mip` decoded by
    /// `oag_texture::texture`. `format` must match the caller's render pass and
    /// `sample_count` its multisample state - see `mesh_render::build`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        // What the scene target stores - see `oag_display::scene_store::SceneStore`.
        store: oag_display::scene_store::SceneStore,
        flare: &FlareTexture,
        noise: &FlareTexture,
        trail_shape: Option<&FlareTexture>,
        trail_blend: Blend,
        sample_count: u32,
        velocity: oag_mesh_render::mesh_render::Velocity,
        trail_stamps_mask: bool,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("exhaust"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!(concat!(env!("OUT_DIR"), "/exhaust.wgsl")).into(),
            ),
        });

        let layout = pipeline::bind_group_layout(
            device,
            "exhaust uniforms",
            &[Binding::uniform(0, Stages::Vertex)],
        );
        let texture_layout = pipeline::bind_group_layout(
            device,
            "exhaust flare",
            &[
                Binding::texture(0),
                Binding::sampler(1),
                Binding::texture(2),
            ],
        );
        let pipeline_layout =
            pipeline::pipeline_layout(device, "exhaust", &[&layout, &texture_layout]);
        let target = PassShape {
            device,
            format,
            sample_count,
            velocity,
        };

        // **The ribbon's second texture is a pipeline constant, not a uniform.**
        // Only a title that authors its ribbon supplies one, and whether the
        // shader reads slot 2 is a property of that title's asset rather than
        // of the frame - the same shape as `linear_out` beside it. A pipeline
        // built without one never samples the view bound there.
        // `FlareTexture::lod_bias` of what each pipeline binds.
        let linear = oag_mesh_render::mesh_render::linear_constants(format, store);
        let flare_constants = [linear, &[("disc_lod_bias", f64::from(flare.lod_bias))]].concat();
        let mut trail_constants =
            [linear, &[("disc_lod_bias", f64::from(noise.lod_bias))]].concat();
        if trail_shape.is_some() {
            trail_constants.push(("trail_shape", 1.0));
        }
        let build_pipeline = |label: &'static str,
                              stride: usize,
                              blend: Blend,
                              writes: Writes,
                              constants: &[(&str, f64)]| {
            // HD's tube only; other titles keep the write-masked velocity.
            let hd_tube = constants.iter().any(|(name, _)| *name == "trail_shape");
            pipeline::lower(
                target,
                &pipeline_layout,
                &shader,
                &Description {
                    label,
                    vertex: "vs_main",
                    fragment: "fs_main",
                    constants,
                    buffers: &[VertexBuffer {
                        stride: stride as u64,
                        attributes: &MESH_ATTRIBUTES,
                    }],
                    topology: Topology::TriangleList,
                    // A camera-facing quad has no meaningful winding: the basis
                    // it is built from flips as the camera orbits. The original
                    // disables cull for both the flare and the ribbon.
                    cull: Cull::None,
                    depth: Some(Depth::read(Compare::Less)),
                    colour: Colour {
                        format: ColourFormat::Scene,
                        blend: Some(blend),
                        writes,
                    },
                    // Zero motion weighted by coverage rather than the surface
                    // behind: no previous vertices to difference, and that
                    // surface's motion smears the glow. Chosen, not measured.
                    velocity: if hd_tube {
                        pipeline::desc::Velocity::Coverage {
                            entry: "fs_main_velocity",
                        }
                    } else {
                        pipeline::desc::Velocity::Masked
                    },
                    multisampled: true,
                },
            )
        };
        // **The flare writes colour only, and that is a deliberate limit on the
        // evidence rather than an oversight.** The ribbon's write to the bloom's
        // glow mask is explicit and recovered - `Trail_BuildStateList` opens the
        // channel and stamps a value through `sceGuStencilOp(..., REPLACE)`.
        // `ExhaustFlare_BuildDisplayList` only calls `Gu_PixelMask(0)`, which
        // opens every channel but is also just the default state, so "the flare
        // opts into the mask" is an inference from a state reset, not a read of
        // a write. Acting on it makes the flare's own alpha accumulate under
        // `BLEND` (`SrcAlpha`/`One`) across a quad that is `6.5` world units
        // wide during a boost, saturating the mask over most of the lower frame
        // and blowing the whole picture out. **Now read:
        // the flare writes no mask.** Its list disables the stencil test, and
        // the GE writes alpha only through a stencil op - see
        // `docs/rendering/glow-mask.md`. Only the ribbon feeds the bloom.
        let pipeline = build_pipeline(
            "exhaust",
            std::mem::size_of::<GpuVertex>(),
            BLEND,
            Writes::Rgb,
            &flare_constants,
        );
        // The caller's, not [`oag_fx::exhaust::TRAIL_BLEND`]: a title that authors its ribbon
        // passes its material's own pair - `race::Loaded::trail_blend`.
        // The PSP's ribbon stamps its ramp, the PS2's is in no mask.
        let trail_writes = if trail_stamps_mask {
            Writes::Rgba
        } else {
            Writes::Rgb
        };
        let trail_pipeline = build_pipeline(
            "exhaust trail",
            std::mem::size_of::<TrailVertex>(),
            trail_blend,
            trail_writes,
            &trail_constants,
        );

        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("exhaust uniforms"),
            size: oag_mesh_render::mesh_render::UNIFORMS_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("exhaust uniforms"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });

        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("exhaust vertices"),
            size: (MAX_VERTICES * std::mem::size_of::<GpuVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let trail_vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("exhaust trail vertices"),
            size: (MAX_TRAIL_VERTICES * std::mem::size_of::<TrailVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let texture = crate::texture::bind(
            flare,
            device,
            queue,
            &texture_layout,
            "engine flare",
            false,
            None,
        );
        let noise = crate::texture::bind(
            noise,
            device,
            queue,
            &texture_layout,
            "engine noise",
            true,
            trail_shape,
        );

        Self {
            drawer: Drawer {
                pipeline,
                trail_pipeline,
                bind_group,
                texture,
                vertices,
                noise,
                trail_vertices,
            },
            uniforms,
            count: 0,
            trail_count: 0,
            flare_count: 0,
        }
    }

    /// Uploads this frame's camera matrix and geometry.
    ///
    /// Takes `&mut self` only for the vertex count. Both writes go through
    /// `queue`, which is why the caller's `render` can stay `&self` - the state
    /// the flare animates lives on the game side and is advanced on the
    /// simulation tick, not here.
    pub fn upload(
        &mut self,
        queue: &dyn oag_gpu::writes::Writes,
        view_projection: &[[f32; 4]; 4],
        camera: Vec3,
        vertices: &[GpuVertex],
        flares: &[GpuVertex],
        trail: &[TrailVertex],
    ) {
        // The vertex shader reads only `model`'s fourth column, which carries
        // the camera's world position for the HD ribbon's facing fade - its
        // program interpolates `eyePositionWorldSpace - position`. The rest of
        // the matrix stays identity so the shared block is well-defined.
        let mut block = [[0.0f32; 4]; 8];
        block[..4].copy_from_slice(view_projection);
        block[4] = [1.0, 0.0, 0.0, 0.0];
        block[5] = [0.0, 1.0, 0.0, 0.0];
        block[6] = [0.0, 0.0, 1.0, 0.0];
        block[7] = [camera.x, camera.y, camera.z, 1.0];
        queue.write_buffer(&self.uniforms, 0, bytemuck::cast_slice(&block));

        let n = vertices.len().min(MAX_VERTICES);
        queue.write_buffer(
            &self.drawer.vertices,
            0,
            bytemuck::cast_slice(&vertices[..n]),
        );
        self.count = n as u32;
        // The flare quads follow the sprites in the same buffer, so [`Drawer::draw`]'s sprite
        // range leaves them out and [`Drawer::draw_flare`] picks them one by one.
        let f = flares.len().min(MAX_VERTICES - n) / 6 * 6;
        if f > 0 {
            queue.write_buffer(
                &self.drawer.vertices,
                (n * std::mem::size_of::<GpuVertex>()) as u64,
                bytemuck::cast_slice(&flares[..f]),
            );
        }
        self.flare_count = f as u32;

        let t = trail.len().min(MAX_TRAIL_VERTICES);
        if t > 0 {
            queue.write_buffer(
                &self.drawer.trail_vertices,
                0,
                bytemuck::cast_slice(&trail[..t]),
            );
        }
        self.trail_count = t as u32;
    }

    /// What the last upload left to draw, for [`Self::draw`].
    #[must_use]
    pub fn drawn(&self) -> Drawn {
        Drawn {
            count: self.count,
            trail_count: self.trail_count,
            flare_count: self.flare_count,
        }
    }

    /// Draws into a pass the caller already opened: [`Drawer::draw`].
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, drawn: Drawn) {
        self.drawer.draw(pass, drawn);
    }

    /// The handles [`Self::draw`] binds, for a recording that runs beside the next upload.
    #[must_use]
    pub fn drawer(&self) -> &Drawer {
        &self.drawer
    }
}

impl Drawer {
    /// Draws into a pass the caller already opened.
    ///
    /// Must be issued **after** the opaque geometry: with depth write off, the
    /// flare relies on the hull's depth already being present to be occluded by
    /// it.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, drawn: Drawn) {
        if drawn.count == 0 && drawn.trail_count == 0 {
            return;
        }
        pass.set_bind_group(0, &self.bind_group, &[]);

        // Ribbon first, nozzle sprite second. Both blends are additive so the
        // order does not change the result, but drawing the large translucent
        // thing before the small bright one matches how the original's depth
        // sort orders them and keeps the sprite reading as the hottest part of
        // the plume. The ribbon uses its own pipeline: its recovered blend is
        // `dst + src`, not the flare's alpha-weighted one.
        if drawn.trail_count > 0 {
            pass.set_pipeline(&self.trail_pipeline);
            pass.set_bind_group(1, &self.noise, &[]);
            pass.set_vertex_buffer(0, self.trail_vertices.slice(..));
            pass.draw(0..drawn.trail_count, 0..1);
        }
        if drawn.count > 0 {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(1, &self.texture, &[]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.draw(0..drawn.count, 0..1);
        }
    }
}

impl Drawer {
    /// Draws flare quad `index` of the `flares` the last upload took, over whatever the pass
    /// has drawn. Binds the pipeline, the texture and the buffer it needs and leaves them
    /// bound: a caller drawing a mesh next re-binds its own.
    pub fn draw_flare(&self, pass: &mut wgpu::RenderPass<'_>, drawn: Drawn, index: usize) {
        let first = drawn.count + (index * 6) as u32;
        if index >= drawn.flares() {
            return;
        }
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.texture, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.draw(first..first + 6, 0..1);
    }
}
