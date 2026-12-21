//! The second map a Wipeout HD craft carries: the track around it, drawn from
//! the sun as its own baked sun-occlusion mask, which the hull's sun term is
//! gated by.
//!
//! # What the original does
//!
//! `Job RenderShips` opens with `Shadow_RenderShipSunOcclusionMaps`: for each
//! ship it clears a small per-ship colour map to black, projects with the
//! **same** sun-view box `Shadow_RenderModelShadowMaps` fits to that ship,
//! and compiles every track chunk whose bounding sphere is within 10 units
//! of the ship through its `SunOcclusionLightmap` or `SunOcclusionVertex`
//! technique - a fragment program that writes nothing but the chunk's
//! `lightmap.a` or its colour set's fourth byte. No depth test, blue channel
//! only. The hull's `ShadowMap` variant then samples it projectively and
//! multiplies the sun's `N.L` by it. Read on
//! [`ship-sun-occlusion.md`](../../../../docs/ghidra/functions/ps3-hdfury-eu/ship-sun-occlusion.md);
//! the design is on [`shadows.md`](../../../../docs/rendering/shadows.md).
//!
//! # What is the original's and what is ours
//!
//! **The original's**: the mechanism - the road's own mask re-sampled along
//! the sun through the craft - the 10-unit cull radius ([`RADIUS`]), the
//! black clear, the two carriers, that the sun term alone is gated, and that
//! **HD writes the mask sRGB-encoded** (a lightmap alpha of 12 is stored as
//! 61, read off RPCS3 on Talon's Junction) and reads it raw in the hull; 2048 stores and reads
//! it linear ([`MaskLaw`]).
//!
//! **Ours**: the map's size (the original's slot-0 map is 256 texels and the
//! rest smaller, by a slot assignment not read - every layer here is
//! [`SIZE`]), HD's fit (the original's box is fitted to the ship's bbox
//! from 70 units up the sun; this one is [`super::map::Fit`], centred on the
//! craft; 2048's is the original's, [`BoxFit::CraftCube`]), and that the clear value is data per circuit
//! ([`Maps::set_clear`]): white on the six track names and in Zone, black elsewhere. The six
//! names are three circuits both ways - `17_Track`/`18_Track` Talon's Junction,
//! `23_Track`/`24_Track` Tech De Ra, `07_Track`/`15_Track` Sol 2 (`DATA00`'s
//! `definition.xml`) - and the clear only shows where a chunk covers part of a craft's box and
//! not the rest: a layer nothing drew into is left unnamed, so the hull reads full sun there.
//! On HD it also draws every chunk in reach, where the original draws only the two
//! carrier families and skips the flat-ambient one. On 2048 it draws the original's own
//! set in its order ([`select`]).
//!
//! The other factor of the original's gate - the craft's own depth map, its
//! self-shadow - is [`super::self_shadow`], owned by [`Maps`] so the two are
//! rendered through one matrix per layer.
//!
//! # Shape
//!
//! One `R8Unorm` array texture of [`OCCLUSION_LAYERS`] layers rather than eight
//! textures, because the hull pipeline reads it through the shared scene
//! bind group (group 2) with a per-drawable layer index - a fifth bind group
//! is not available on the downlevel limit `mesh_render` already sits at.

use oag_core::math::{Mat4, Vec2, Vec3, camera};

use super::layer_uniforms::LayerUniforms;
use super::map::{CIRCUIT_SHADE_HALF_EXTENT, Caster, Fit};
use super::self_shadow;
use oag_mesh::mesh::sun_occlusion::SunOcclusionChunk;
use oag_mesh::mesh::{DrawCall, GpuVertex};
use oag_mesh_render::mesh_render::{OCCLUSION_FORMAT, OCCLUSION_LAYERS};
use std::f32::consts::SQRT_2;

/// How a title's occlusion map is stored and what draws into it.
///
/// Wipeout HD writes the road's mask sRGB-encoded from both its carriers (read off RPCS3,
/// `docs/rendering/shadows.md`). 2048 stores it linear (colour surface and texture gamma 0, read
/// live on Vita3K, confidence 80) and its caster draws only lightmapped surfaces
/// (`docs/ghidra/functions/vita-2048-eu-v104/ship-shadows.md`, "What the caster pass writes").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MaskLaw {
    /// HD's: the mask encoded, both carriers drawn.
    #[default]
    SrgbEncoded,
    /// 2048's: the mask as is, lightmapped surfaces only.
    LinearLightmapOnly,
}

impl MaskLaw {
    /// The pipeline constant `occlusion.wesl` reads.
    const fn constant(self) -> f64 {
        match self {
            Self::SrgbEncoded => 0.0,
            Self::LinearLightmapOnly => 1.0,
        }
    }
}

/// How a craft's box is fitted around it: the title's `oag_title::shadow::OcclusionBox`,
/// mapped by the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoxFit {
    /// [`Fit::craft_matrix`]: a square fixed to the sun's line.
    #[default]
    Square,
    /// [`craft_cube_matrix`]: 2048's own fit.
    CraftCube,
}

/// Half the side of the cube 2048 fits each craft's box to, in the craft's own frame: the
/// two guarded statics `ShipSunOcclusion_BuildMatrices` (`0x81040136`) fills with `-6.0` and
/// `6.0` (`docs/ghidra/functions/vita-2048-eu-v104/ship-shadows.md`, "The box the atlas is
/// fitted to").
pub const CRAFT_CUBE_HALF_SIDE: f32 = 6.0;

/// How far up the sun 2048's eye sits from the craft, and the box's near and far planes from
/// that eye, in world units (same function: `70.0`, `1.0`, `140.0`).
const CRAFT_CUBE_EYE: f32 = 70.0;
const CRAFT_CUBE_NEAR: f32 = 1.0;
const CRAFT_CUBE_FAR: f32 = 140.0;

/// World to a craft's occlusion clip space, fitted the way 2048 fits it: the eye
/// [`CRAFT_CUBE_EYE`] up the sun from the craft, the view's up hint the craft's own Z axis
/// (so the box turns with the craft about the sun's line), and the box across the sun the
/// light-space x and y extent of the eight corners of a cube of half-side
/// [`CRAFT_CUBE_HALF_SIDE`] in the craft's frame, put through `model`. Near 1, far 140.
///
/// `model` is the craft's model-to-world matrix and `towards_light` points at the sun.
#[must_use]
pub fn craft_cube_matrix(model: Mat4, towards_light: Vec3) -> Mat4 {
    let sun = towards_light.normalize_or_zero();
    let sun = if sun.length_squared() < 0.5 {
        Vec3::Y
    } else {
        sun
    };
    let centre = model.w_axis.truncate();
    let eye = centre + sun * CRAFT_CUBE_EYE;
    let forward = model.z_axis.truncate();
    let up = if forward.cross(sun).length_squared() > 1e-6 {
        forward
    } else if sun.y.abs() > 0.99 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let view = camera::look_at(eye, centre, up);
    let to_view = view * model;
    let mut low = Vec2::splat(f32::INFINITY);
    let mut high = Vec2::splat(f32::NEG_INFINITY);
    for corner in 0..8_u8 {
        let side = |bit: u8| {
            if corner & bit == 0 {
                -CRAFT_CUBE_HALF_SIDE
            } else {
                CRAFT_CUBE_HALF_SIDE
            }
        };
        let point = to_view.transform_point3(Vec3::new(side(1), side(2), side(4)));
        low = low.min(point.truncate());
        high = high.max(point.truncate());
    }
    camera::orthographic(
        low.x,
        high.x,
        low.y,
        high.y,
        CRAFT_CUBE_NEAR,
        CRAFT_CUBE_FAR,
    ) * view
}

/// The colour a pass clears a layer to: `value` in every channel.
fn clear_colour(value: f32) -> wgpu::Color {
    let value = f64::from(value);
    wgpu::Color {
        r: value,
        g: value,
        b: value,
        a: value,
    }
}

/// Each layer's resolution, square.
///
/// **The original's largest**: `g_ShipMapSizes` gives slot 0 a 256-texel
/// occlusion map and the seven others 128 down to 32. Which craft gets which
/// slot is unread, so every layer here gets the largest - 512 KiB for the
/// whole array.
pub const SIZE: u32 = 256;

/// How far from the **sun's line through the craft** a track chunk's
/// bounding sphere may sit and still be drawn into its map, in world units.
///
/// **The original's**: `Shadow_CompileSunOcclusionTrackRedraw` is called with
/// `10.0` (`fRam008b7e98`), squares it, and tests each chunk's
/// `|cross(centre - craft, sun)|^2` - the squared distance of the chunk's
/// centre from the sun ray through the craft - against
/// `chunk_radius^2 + 100`. A cylinder along the sun, not a sphere around the
/// craft: what lands near the craft's texels from the sun's view is drawn,
/// however far along the ray it sits, and the box's own depth
/// ([`super::map::CRAFT_REACH`], 70 units either side) is the only bound that
/// way. Deep enough that an overhead deck is in the box - and, with no depth
/// test, whichever of the deck and the road under it draws later is what the
/// hull reads. 2048's order is read ([`select`]); HD's is not, and there this pass
/// draws in the model's own draw order.
pub const RADIUS: f32 = 10.0;

/// Bytes per layer uniform: one `mat4x4`, padded to the dynamic-offset
/// alignment every backend accepts.
const UNIFORM_STRIDE: u64 = 256;

/// The track as this pass draws it: its buffers, and every opaque draw call
/// with the material bind group it draws through.
///
/// Borrowed rather than owned, for the reason [`super::map::Caster`] is: the
/// geometry and the bind groups already exist for the main pass.
#[derive(Debug, Clone, Copy)]
pub struct Track<'a> {
    /// The track's vertex buffers, in [`GpuVertex`] layout.
    pub geometry: &'a oag_mesh_render::mesh_render::Geometry,
    /// Its index buffer, `u32`.
    pub indices: &'a wgpu::Buffer,
    /// The opaque draw calls, and separately the cutout and the transparent
    /// ones - together every surface that carries a baked mask.
    pub draws: &'a [DrawCall],
    /// The cutout draw calls, drawn exactly like [`Self::draws`] - the mask
    /// is per texel of the lightmap, not of the coverage, so a fence's holes
    /// carry the fence's shadow, as the original's technique has it.
    pub cutouts: &'a [DrawCall],
    /// The transparent draw calls, drawn the same way. **Not left out**: the
    /// original's compiler keys on the chunk's lighting family (lightmapped
    /// or vertex-lit), never on its blend, and Talon's Junction's glass floor
    /// is a lightmapped transparent surface - leaving it out left the map
    /// black under a craft on a lit glass road, which reads as no sun.
    pub transparent: &'a [DrawCall],
    /// The material bind groups, in `mesh_render`'s "albedo" layout, indexed
    /// by `DrawCall::texture + 1` exactly as the main pass indexes them.
    pub materials: &'a [wgpu::BindGroup],
    /// Model to world. The identity for a circuit.
    pub model: Mat4,
    /// The mesh objects the file authors as this pass's casters, in the original's order
    /// (`oag_mesh::mesh::Model::sun_occlusion_chunks`). Empty (every title but 2048): each draw
    /// is tested on its own bounds and drawn in slice order ([`select`]).
    pub chunks: &'a [SunOcclusionChunk],
}

/// The maps, their pipeline, and the per-layer uniforms.
#[derive(Debug)]
pub struct Maps {
    texture: wgpu::Texture,
    array_view: wgpu::TextureView,
    layer_views: Vec<wgpu::TextureView>,
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    binds: Vec<wgpu::BindGroup>,
    /// Each layer's matrix, staged for [`Self::write_uniforms`].
    staged: LayerUniforms,
    /// The projection each layer was last rendered with, for the receiver.
    matrices: [Mat4; OCCLUSION_LAYERS as usize],
    /// How many draw calls each layer's last pass drew - a cleared layer and
    /// a never-rendered one look identical otherwise.
    drawn: [usize; OCCLUSION_LAYERS as usize],
    /// What a pass clears its layer to before the road is drawn: `0.0` (no sun) or `1.0`
    /// (full sun), by circuit ([`Self::set_clear`]).
    clear: f32,
    /// How each layer's box is fitted ([`Self::set_box_fit`]).
    box_fit: BoxFit,
    /// The craft's own depth map per layer, rendered through the same
    /// matrix as its occlusion layer - see [`Self::render_self_shadow`].
    self_shadow: self_shadow::Maps,
}

impl Maps {
    /// Builds the array and the pass's pipeline.
    ///
    /// `material_layout` is `mesh_render`'s own "albedo" bind group layout,
    /// so the track drawable's material bind groups can be set on this
    /// pipeline directly - see [`oag_mesh_render::mesh_render::material_bind_group_layout`].
    #[must_use]
    pub fn new(
        device: &wgpu::Device,
        material_layout: &wgpu::BindGroupLayout,
        law: MaskLaw,
    ) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sun occlusion maps"),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: OCCLUSION_LAYERS,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OCCLUSION_FORMAT,
            // `COPY_SRC` so a test can read a layer back: the map's only
            // other observable is a sampler inside the hull's shader.
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let array_view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("sun occlusion maps"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let layer_views = (0..OCCLUSION_LAYERS)
            .map(|layer| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    label: Some("sun occlusion map layer"),
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sun occlusion"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!(concat!(env!("OUT_DIR"), "/occlusion.wgsl")).into(),
            ),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sun occlusion"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sun occlusion"),
            bind_group_layouts: &[Some(&layout), Some(material_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sun occlusion"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<GpuVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    // The mesh pipeline's own attribute list, so the track's
                    // buffer binds unchanged; the shader reads four of them.
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x2,
                        4 => Float32, 5 => Uint32, 6 => Float32x2, 7 => Uint32, 8 => Float32,
                        9 => Uint32, 10 => Float32
                    ],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: OCCLUSION_FORMAT,
                    // No blend: the original writes each chunk's mask over
                    // whatever was there, in chunk order, with no depth test.
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &[("linear_lightmap_only", law.constant())],
                    ..Default::default()
                },
            }),
            primitive: wgpu::PrimitiveState {
                // The original's own pass sets `SET_CULL_FACE` to back while
                // this map draws; a road seen from the sun is front-facing.
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            // **No depth attachment**, as the original: `Rsx_SetDepthMask(0)`
            // and depth test off. What is nearest the sun is not the question;
            // what the road under the craft says is.
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: oag_gpu::driver_cache::handle(device).as_ref(),
        });

        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sun occlusion uniforms"),
            size: UNIFORM_STRIDE * u64::from(OCCLUSION_LAYERS),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let binds = (0..OCCLUSION_LAYERS)
            .map(|layer| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("sun occlusion"),
                    layout: &layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &uniforms,
                            offset: UNIFORM_STRIDE * u64::from(layer),
                            size: std::num::NonZeroU64::new(64),
                        }),
                    }],
                })
            })
            .collect();

        Self {
            texture,
            array_view,
            layer_views,
            pipeline,
            uniforms,
            binds,
            staged: LayerUniforms::new(UNIFORM_STRIDE, OCCLUSION_LAYERS),
            matrices: [Mat4::IDENTITY; OCCLUSION_LAYERS as usize],
            drawn: [0; OCCLUSION_LAYERS as usize],
            clear: 0.0,
            box_fit: BoxFit::Square,
            self_shadow: self_shadow::Maps::new(device),
        }
    }

    /// Clears `layer` to black and draws into it every draw call of `track`
    /// whose bounds come within [`RADIUS`] of `fit.centre`, projected through the box
    /// [`Self::set_box_fit`] names: `fit`'s square, or the cube around `model`, the craft's
    /// model-to-world matrix ([`craft_cube_matrix`]).
    ///
    /// Returns how many draw calls it drew. Zero is a real answer - a craft
    /// off the track over nothing - and it leaves the layer black, which the
    /// hull reads as no sun, exactly as the original's black clear does.
    ///
    /// **Black, every frame.** The original clears per ship per frame; a
    /// stale layer would drag last frame's road under a craft that has moved.
    ///
    /// The layer's matrix is staged, not written: [`Self::write_uniforms`] writes the
    /// frame's layers in one go, before the submission that draws them.
    pub fn render(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        layer: usize,
        fit: &Fit,
        model: Mat4,
        track: &Track<'_>,
    ) -> usize {
        let Some(view) = self.layer_views.get(layer) else {
            return 0;
        };
        let matrix = match self.box_fit {
            BoxFit::Square => fit.craft_matrix(),
            BoxFit::CraftCube => craft_cube_matrix(model, fit.towards_light),
        };
        self.matrices[layer] = matrix;
        self.staged.stage(layer, matrix * track.model);
        let sun = fit.towards_light.normalize_or_zero();

        let stamp = oag_gpu::timing::stamp("shadow occlusion");
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sun occlusion map"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear_colour(self.clear)),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: stamp.as_ref().map(oag_gpu::timing::Stamp::render_writes),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        oag_gpu::perfprobe::marks::mark(&mut pass, "sun occlusion");
        // The pass runs whatever is near, so the clear lands; the pipeline and buffers
        // are set on the first draw within reach, as a pass with none sets nothing.
        let mut near = 0;
        let mut cursor = None;
        for draw in select(track, fit.centre, sun) {
            if near == 0 {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.binds[layer], &[]);
                cursor = Some(track.geometry.cursor(&mut pass));
                pass.set_index_buffer(track.indices.slice(..), wgpu::IndexFormat::Uint32);
            }
            near += 1;
            let slot = draw.texture.map_or(0, |index| index + 1);
            let Some(material) = track.materials.get(slot) else {
                continue;
            };
            pass.set_bind_group(1, material, &[]);
            if let Some(cursor) = &mut cursor {
                cursor.draw(&mut pass, &draw.range);
            }
        }
        oag_gpu::perfprobe::marks::close(&mut pass);
        drop(pass);
        self.drawn[layer] = near;
        near
    }

    /// Renders `caster` - the craft itself, its opaque ranges - into
    /// `layer`'s self-shadow depth map through the matrix the last
    /// [`Self::render`] of that layer projected with, so the hull's one
    /// projective coordinate lands on the same texel of both maps. Call it
    /// after `render`; a layer since cleared projects through the identity
    /// and holds nothing useful, which is harmless because no hull names a
    /// cleared layer.
    ///
    /// Returns how many index ranges it drew.
    pub fn render_self_shadow(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        layer: usize,
        caster: &Caster<'_>,
    ) -> usize {
        let matrix = self.matrix(layer);
        self.self_shadow.render(encoder, layer, matrix, caster)
    }

    /// Renders Omega's circuit-shade map into `layer`'s self-shadow depth map:
    /// every opaque and cutout draw call of `track` that can reach the box
    /// (`casts_circuit_shade`), and `caster`, through one matrix
    /// ([`self_shadow::Maps::render_with_circuit`]). In place of
    /// [`Self::render`] and [`Self::render_self_shadow`]: the colour mask is
    /// not drawn, and the hull reads the depth map alone.
    ///
    /// Returns how many draws it made, and marks the layer drawn with that
    /// count, so a hull names the layer by [`Self::drawn`].
    ///
    /// The box is [`CIRCUIT_SHADE_HALF_EXTENT`] across the sun, its near plane
    /// `reach` units up the sun from the craft
    /// ([`track-shadow.md`](../../../../docs/ghidra/functions/ps4-omega-eu/track-shadow.md),
    /// "The map of an instance, read live": 377 on Modesto). **The far plane
    /// [`CIRCUIT_SHADE_HALF_EXTENT`] past the craft is chosen, not measured**:
    /// the original's far plane is at the craft, and its exact offset is
    /// unread; the half-extent keeps the craft's own far side in the map.
    pub fn render_circuit_shade(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        layer: usize,
        fit: &Fit,
        reach: f32,
        track: &Track<'_>,
        caster: &Caster<'_>,
    ) -> usize {
        if layer >= self.matrices.len() {
            return 0;
        }
        let matrix = Fit {
            radius: CIRCUIT_SHADE_HALF_EXTENT,
            ..*fit
        }
        .matrix_spanning(reach, CIRCUIT_SHADE_HALF_EXTENT);
        self.matrices[layer] = matrix;
        let sun = fit.towards_light.normalize_or_zero();
        let drawn = self.self_shadow.render_with_circuit(
            encoder,
            layer,
            matrix,
            track,
            |draw| casts_circuit_shade(draw, fit.centre, sun),
            caster,
        );
        self.drawn[layer] = drawn;
        drawn
    }

    /// Writes the matrices every [`Self::render`], [`Self::render_self_shadow`] and
    /// [`Self::render_circuit_shade`] staged since the last call: one write for each buffer,
    /// however many craft drew. Call it once the frame's layers are recorded and before their
    /// submission; a layer drawn without it reads the matrix of the last frame that wrote one.
    pub fn write_uniforms(&mut self, queue: &dyn oag_gpu::writes::Writes) {
        self.staged.write(queue, &self.uniforms);
        self.self_shadow.write_uniforms(queue);
    }

    /// Clears `layer` to black without drawing, so a craft that is not
    /// active this frame reads no sun rather than last frame's road. Its
    /// self-shadow layer clears to far with it.
    ///
    /// A caller that skips this while [`Self::drawn`] is zero (as the frame
    /// does) may leave a self-shadow layer stale - which is unobservable
    /// only as long as a hull names its layer by the *occlusion* count, the
    /// invariant `oag-game`'s `sun_occlusion_layer` keeps. Gate a layer on
    /// this count, never on the self-shadow's own.
    pub fn clear(&mut self, encoder: &mut wgpu::CommandEncoder, layer: usize) {
        let Some(view) = self.layer_views.get(layer) else {
            return;
        };
        self.drawn[layer] = 0;
        self.matrices[layer] = Mat4::IDENTITY;
        self.self_shadow.clear(encoder, layer);
        let stamp = oag_gpu::timing::stamp("shadow occlusion");
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sun occlusion map clear"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear_colour(self.clear)),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: stamp.as_ref().map(oag_gpu::timing::Stamp::render_writes),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        oag_gpu::perfprobe::marks::mark(&mut pass, "sun occlusion clear");
        oag_gpu::perfprobe::marks::close(&mut pass);
    }

    /// Sets what every later pass clears a layer to: `1.0` where no road under the craft means
    /// full sun (the circuits and mode the title's `OcclusionClear` names),
    /// `0.0` otherwise. A layer already cleared keeps its old value until it is next drawn.
    pub fn set_clear(&mut self, value: f32) {
        self.clear = value.clamp(0.0, 1.0);
    }

    /// Sets how every later pass fits a craft's box: the title's own fit.
    pub fn set_box_fit(&mut self, fit: BoxFit) {
        self.box_fit = fit;
    }

    /// What a pass clears a layer to ([`Self::set_clear`]).
    #[must_use]
    pub fn clear_value(&self) -> f32 {
        self.clear
    }

    /// The array view the hull pipelines sample, through the scene group.
    #[must_use]
    pub fn view(&self) -> &wgpu::TextureView {
        &self.array_view
    }

    /// The self-shadow depth maps [`Self::render_self_shadow`] fills: their
    /// array view for the scene group, and their readback.
    #[must_use]
    pub fn self_shadow(&self) -> &self_shadow::Maps {
        &self.self_shadow
    }

    /// The projection `layer` was last rendered with, for the receiver's own
    /// uniform. The identity for a layer never rendered or since cleared.
    #[must_use]
    pub fn matrix(&self, layer: usize) -> Mat4 {
        self.matrices.get(layer).copied().unwrap_or(Mat4::IDENTITY)
    }

    /// How many draw calls `layer`'s last pass drew.
    #[must_use]
    pub fn drawn(&self, layer: usize) -> usize {
        self.drawn.get(layer).copied().unwrap_or(0)
    }

    /// The texture behind [`Self::view`], for a reader that wants a layer
    /// back - the headless checks do.
    #[must_use]
    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }

    /// Reads `layer` back as one byte per texel, row-major from the top -
    /// [`SIZE`] squared of them - blocking on the GPU. For a headless check
    /// or a dump; the frame never calls this.
    #[must_use]
    pub fn read_back(&self, device: &wgpu::Device, queue: &wgpu::Queue, layer: u32) -> Vec<u8> {
        let row = SIZE.div_ceil(256) * 256;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sun occlusion readback"),
            size: u64::from(row * SIZE),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: layer.min(OCCLUSION_LAYERS - 1),
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(SIZE),
                },
            },
            wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("draining the queue");
        let view = slice.get_mapped_range().expect("mapping the readback");
        let mut out = vec![0u8; (SIZE * SIZE) as usize];
        for y in 0..SIZE as usize {
            let start = y * row as usize;
            out[y * SIZE as usize..(y + 1) * SIZE as usize]
                .copy_from_slice(&view[start..start + SIZE as usize]);
        }
        drop(view);
        buffer.unmap();
        out
    }
}

/// Whether `draw`'s bounding sphere comes within [`RADIUS`] of the line
/// through `centre` along `sun` - the original's own chunk test:
/// `|cross(chunk - craft, sun)|^2 <= chunk_radius^2 + RADIUS^2`, `sun` a
/// unit vector.
///
/// A draw whose bounds cannot be trusted (`moving`) is left out rather than
/// drawn everywhere: the main pass draws it unculled because the error there
/// has to point towards drawing too much, but here drawing too much means a
/// moving object's rest-pose mask painted under every craft on the circuit.
#[must_use]
pub fn within(draw: &DrawCall, centre: Vec3, sun: Vec3) -> bool {
    if draw.moving {
        return false;
    }
    let offset = Vec3::from_array(draw.bounds.centre) - centre;
    let radius = draw.bounds.radius;
    offset.cross(sun).length_squared() <= radius * radius + RADIUS * RADIUS
}

/// The draw calls of `track` a craft at `centre` takes into its layer under `sun` (a unit
/// vector), in the order they are drawn: with no depth test the last one over a texel wins.
///
/// Where the track authors its casters ([`Track::chunks`], 2048), the original's own walk
/// (`ShipSunOcclusion_RenderForShip`, `0x8102d748`): each listed mesh object, in table order,
/// whose authored sphere is within [`RADIUS`] of the sun's line through the craft, then that
/// object's submeshes in their own order (their index ranges were written in it), whatever their
/// blend. Moa Therma's grid frame draws 612, 348, 1692, 444, 120, 60 and 60 indices there, as the
/// original's capture does (`docs/ghidra/functions/vita-2048-eu-v104/ship-shadows.md`, "Which
/// sub-meshes the pass draws"). A draw that is not lightmapped is in the list and draws nothing
/// (`occlusion.wesl` discards it under [`MaskLaw::LinearLightmapOnly`]).
///
/// Otherwise every opaque, cutout and transparent draw that is [`within`] reach, in that order.
#[must_use]
pub fn select<'t>(track: &Track<'t>, centre: Vec3, sun: Vec3) -> Vec<&'t DrawCall> {
    select_draws(
        [track.draws, track.cutouts, track.transparent],
        track.chunks,
        centre,
        sun,
    )
}

/// [`select`] over the track's three draw lists (opaque, cutout, transparent) and its
/// [`Track::chunks`], with no GPU object, for a test over a built model.
#[must_use]
pub fn select_draws<'t>(
    lists: [&'t [DrawCall]; 3],
    chunks: &[SunOcclusionChunk],
    centre: Vec3,
    sun: Vec3,
) -> Vec<&'t DrawCall> {
    let all = || lists.into_iter().flatten();
    if chunks.is_empty() {
        return all().filter(|draw| within(draw, centre, sun)).collect();
    }
    // `(chunk index, place in the list)` of the objects in reach, sorted by index for the lookup.
    let mut near: Vec<(u32, usize)> = chunks
        .iter()
        .enumerate()
        .filter(|(_, chunk)| {
            let offset = Vec3::from_array(chunk.centre) - centre;
            offset.cross(sun).length_squared() <= chunk.radius * chunk.radius + RADIUS * RADIUS
        })
        .map(|(place, chunk)| (chunk.chunk, place))
        .collect();
    near.sort_unstable();
    let mut picked: Vec<(usize, u32, &'t DrawCall)> = all()
        .filter(|draw| !draw.moving)
        .filter_map(|draw| {
            let chunk = draw.chunk?;
            let at = near
                .binary_search_by_key(&chunk, |&(index, _)| index)
                .ok()?;
            Some((near[at].1, draw.range.start, draw))
        })
        .collect();
    picked.sort_by_key(|&(place, start, _)| (place, start));
    picked.into_iter().map(|(_, _, draw)| draw).collect()
}

/// Whether `draw` casts into the circuit-shade map: it is not `moving`, and
/// its bounding sphere comes within the box's half-diagonal across the sun
/// (`CIRCUIT_SHADE_HALF_EXTENT * sqrt(2)`) of the line through `centre` along
/// `sun`, `sun` a unit vector.
///
/// Not [`within`]: that test is HD's measured mask rule, and it drops a long
/// piece whose end crosses the box while its centre sits off the line.
/// **Chosen, not measured**: the original's own node query for this pass is
/// unread, so this is a geometric cover of the box.
fn casts_circuit_shade(draw: &DrawCall, centre: Vec3, sun: Vec3) -> bool {
    if draw.moving {
        return false;
    }
    let offset = Vec3::from_array(draw.bounds.centre) - centre;
    offset.cross(sun).length() <= draw.bounds.radius + CIRCUIT_SHADE_HALF_EXTENT * SQRT_2
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_mesh::mesh::Bounds;

    fn draw(centre: [f32; 3], radius: f32, moving: bool) -> DrawCall {
        DrawCall {
            look: Default::default(),
            range: 0..3,
            texture: None,
            bounds: Bounds { centre, radius },
            moving,
            culled: false,
            blend: None,
            blend_state: None,
            depth_point: None,
            layer: 0,
            alpha_test_ref: None,
            writes_depth: false,
            node: None,
            chunk: None,
        }
    }

    #[test]
    fn the_cull_is_a_cylinder_along_the_sun_not_a_sphere_around_the_craft() {
        let craft = Vec3::new(0.0, 4.0, 0.0);
        let sun = Vec3::Y;
        // The road under the craft.
        assert!(within(&draw([0.0, 0.0, 0.0], 5.0, false), craft, sun));
        // A deck sixty units overhead, straight up the sun: in the cylinder,
        // however far along the ray it sits.
        assert!(within(&draw([0.0, 64.0, 0.0], 2.0, false), craft, sun));
        // A chunk twelve units to the side with a two-unit sphere:
        // 144 > 4 + 100, out.
        assert!(!within(&draw([12.0, 4.0, 0.0], 2.0, false), craft, sun));
        // The same centre with a sphere big enough to reach: 144 <= 49 + 100.
        assert!(within(&draw([12.0, 4.0, 0.0], 7.0, false), craft, sun));
    }

    #[test]
    fn a_long_piece_casts_into_the_circuit_shade_while_its_sphere_reaches_the_box() {
        let craft = Vec3::ZERO;
        let sun = Vec3::Y;
        // The half-diagonal is 7 * sqrt(2) = 9.9, so a radius-100 sphere
        // reaches the box out to 109.9 from the sun's line.
        assert!(casts_circuit_shade(
            &draw([105.0, 0.0, 0.0], 100.0, false),
            craft,
            sun
        ));
        assert!(!casts_circuit_shade(
            &draw([111.0, 0.0, 0.0], 100.0, false),
            craft,
            sun
        ));
        assert!(!casts_circuit_shade(
            &draw([0.0, 0.0, 0.0], 5.0, true),
            craft,
            sun
        ));
    }

    #[test]
    fn a_moving_chunk_is_never_drawn() {
        let craft = Vec3::ZERO;
        assert!(!within(&draw([0.0, 0.0, 0.0], 5.0, true), craft, Vec3::Y));
    }

    /// A submesh of mesh object `chunk` whose indices start at `start`, with bounds that
    /// would fail the per-draw test: only the object's own sphere may decide.
    fn piece(chunk: u32, start: u32) -> DrawCall {
        DrawCall {
            range: start..start + 3,
            chunk: Some(chunk),
            ..draw([500.0, 0.0, 0.0], 1.0, false)
        }
    }

    #[test]
    fn listed_objects_draw_in_list_order_then_index_order_whatever_their_blend() {
        let object = |chunk, x| SunOcclusionChunk {
            chunk,
            centre: [x, 0.0, 0.0],
            radius: 5.0,
        };
        // Objects 2 and 5 are in reach of a craft at the origin under an overhead sun; 7 is not.
        let chunks = [object(2, 0.0), object(5, 3.0), object(7, 100.0)];
        let opaque = [piece(5, 10), piece(2, 20), piece(7, 30), piece(9, 40)];
        let transparent = [piece(2, 0)];
        let order: Vec<(Option<u32>, u32)> =
            select_draws([&opaque, &[], &transparent], &chunks, Vec3::ZERO, Vec3::Y)
                .into_iter()
                .map(|d| (d.chunk, d.range.start))
                .collect();
        // Object 2's transparent submesh comes before its opaque one (index order), and both
        // before object 5; object 7 is out of reach and object 9 is not listed.
        assert_eq!(order, [(Some(2), 0), (Some(2), 20), (Some(5), 10)]);
    }

    /// Where `world` lands in a box's clip space, x and y.
    fn clip(matrix: Mat4, world: Vec3) -> (f32, f32) {
        let p = matrix.project_point3(world);
        (p.x, p.y)
    }

    /// 2048's box is the cube of half-side 6 in the craft's frame, so a craft level under an
    /// overhead sun fills it edge to edge: a point 6 units out sits on the box's edge, one 7 out
    /// is past it. HD's square (12 each way) puts the same points well inside.
    #[test]
    fn the_2048_box_is_the_craft_cube_and_not_the_square() {
        let craft = Mat4::from_translation(Vec3::new(10.0, 2.0, -5.0));
        let sun = Vec3::Y;
        let cube = craft_cube_matrix(craft, sun);
        for offset in [Vec3::X, Vec3::Z] {
            let (x, y) = clip(cube, Vec3::new(10.0, 2.0, -5.0) + offset * 6.0);
            assert!(
                (x.abs().max(y.abs()) - 1.0).abs() < 1e-4,
                "{offset}: {x} {y}"
            );
            let (x, y) = clip(cube, Vec3::new(10.0, 2.0, -5.0) + offset * 7.0);
            assert!(x.abs().max(y.abs()) > 1.1, "{offset}: {x} {y}");
        }
        let square = Fit::craft(Vec3::new(10.0, 2.0, -5.0), sun).craft_matrix();
        let (x, y) = clip(square, Vec3::new(16.0, 2.0, -5.0));
        assert!(x.abs().max(y.abs()) < 0.6, "{x} {y}");
    }

    /// The box turns with the craft about the sun's line: yawed 45 degrees under an overhead
    /// sun, the craft's nose 6 units out is still on an edge of the box, and a point 6 units out
    /// along the world X axis, between the craft's axes, is inside it. Its depth runs 1 to 140
    /// from an eye 70 up the sun.
    #[test]
    fn the_2048_box_turns_with_the_craft_about_the_sun() {
        let yaw = Mat4::from_rotation_y(std::f32::consts::FRAC_PI_4);
        let craft = Mat4::from_translation(Vec3::new(0.0, 3.0, 0.0)) * yaw;
        let cube = craft_cube_matrix(craft, Vec3::Y);
        let nose = craft.transform_point3(Vec3::new(0.0, 0.0, 6.0));
        let (x, y) = clip(cube, nose);
        assert!((x.abs().max(y.abs()) - 1.0).abs() < 1e-4, "nose: {x} {y}");
        let (x, y) = clip(cube, Vec3::new(6.0, 3.0, 0.0));
        assert!(x.abs().max(y.abs()) < 0.99, "world x: {x} {y}");
        let near = cube.project_point3(Vec3::new(0.0, 3.0 + 69.0, 0.0)).z;
        let far = cube.project_point3(Vec3::new(0.0, 3.0 - 70.0, 0.0)).z;
        assert!(
            near.abs() < 1e-4 && (far - 1.0).abs() < 1e-4,
            "{near} {far}"
        );
    }
}
