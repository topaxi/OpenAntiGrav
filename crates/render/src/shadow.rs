//! The `blob` shadow tier: one ground-aligned quad per craft.
//!
//! Step 3 of [`docs/rendering/shadows.md`](../../../docs/rendering/shadows.md)'s
//! plan, and only that tier. `original` - Pulse's `Dynamic Shadow Occluder`
//! hulls, HD's shadow-map jobs - is step 5 and nothing here is it.
//!
//! # What is the disc's and what is ours
//!
//! **The shape is the disc's on Wipeout HD.** Nine `ambient_shadow.gtf`, one
//! per team, 128x64, single-channel, decoded already
//! ([`gtf.md`](../../../docs/formats/gtf.md)); read in Morton order each is
//! that team's craft in soft silhouette. This module samples that texture and
//! nothing else on a title that ships one.
//!
//! **The falloff is ours, and only where a title ships no such asset**, which
//! is every title but HD. That is the narrow case `CLAUDE.md`'s never-invent
//! rule allows - a substitute for the missing asset alone. It is never an
//! override: a title *with* the asset never sees it, and the whole tier is
//! off by default.
//!
//! **Also ours, and each says so where it is written**: the height fade
//! ([`fade`]), the lift off the surface ([`LIFT`]), and where in the frame the
//! quad is drawn. No title in the lineage draws a blob at all - `blob` `0x3e0`
//! and `textureBlob` `0x3df` are authored zero times across all 415 `.vex`
//! files on the Pulse disc - so there is no original behaviour to be faithful
//! to here, and none is claimed.
//!
//! # Two halves, deliberately
//!
//! [`quad`] and [`fade`] are pure arithmetic with tests, the same split
//! [`oag_fx::exhaust`] and `oag_fx::shield` use: the placement can be wrong in
//! a way a screenshot does not show, so the part that decides where a shadow
//! goes is testable on a machine with no graphics driver.

use oag_mesh::craft_shadow::{LIFT, Placement};
use oag_mesh::mesh::GpuVertex;

/// The largest number of quads [`Pipeline`] holds: one per grid slot.
///
/// Eight, matching `oag_gameplay::MAX_SHIPS`. Stated as a literal rather than
/// imported because this crate depends on no gameplay crate and must not - see
/// `just check-deps`.
pub const MAX_QUADS: usize = 8;

/// Six vertices per quad, two triangles, as [`quad`] builds them.
pub const MAX_QUAD_VERTICES: usize = MAX_QUADS * 6;

/// The longest ring on the Pulse disc, rounded up.
///
/// Measured: a hull's silhouette ring runs 3 to 39 vertices across all 129
/// hulls and six directions (`shadow_occluder_records.rs`).
const MAX_RING: usize = 40;

/// At most two rings per craft - `Data.wad#597` `shadow_lodShape` is the one
/// hull that gives two, and nothing on the disc gives three.
const MAX_RINGS_PER_CRAFT: usize = 2;

/// Room for every craft's projected hull: a ring fans into one triangle per
/// edge.
pub const MAX_HULL_VERTICES: usize = MAX_QUADS * MAX_RINGS_PER_CRAFT * MAX_RING * 3;

/// What [`Pipeline`]'s one vertex buffer holds: the quads, then the hulls.
pub const MAX_VERTICES: usize = MAX_QUAD_VERTICES + MAX_HULL_VERTICES;

/// Two triangles laid on the surface under one craft.
///
/// The quad's axes come from the *surface*, not the camera: `forward` is
/// projected into the hit plane and the cross product completes the basis, so
/// a craft on a banked corner casts a shadow that lies in the road rather than
/// standing up out of it.
///
/// **The texture is mapped to the hull's own footprint**, whatever aspect that
/// is. On Wipeout HD that stretches a 128x64 image over a rectangle whose
/// length/width ratio is the craft's `<Misc>` dimensions and not 2:1 - a
/// deliberate choice rather than an oversight: the silhouette was authored for
/// the hull it belongs to, so the hull's own numbers are what it should cover.
/// Fitting the quad to the texture's aspect instead would size a craft's
/// shadow from an image dimension, which is not a fact about the craft.
///
/// A degenerate basis - `forward` parallel to `normal`, which a craft standing
/// exactly on its nose would give - falls back to any perpendicular axis
/// rather than producing NaNs.
#[must_use]
pub fn quad(placement: &Placement) -> [GpuVertex; 6] {
    let normal = placement.normal.normalize_or_zero();
    let projected = placement.forward - normal * placement.forward.dot(normal);
    let forward = if projected.length_squared() > 1e-8 {
        projected.normalize()
    } else {
        // Any axis in the plane will do: with the craft pointing straight into
        // the ground there is no meaningful heading to align to, and a NaN
        // basis would put the whole quad at the origin.
        normal.any_orthonormal_vector()
    };
    let right = forward.cross(normal).normalize_or_zero();
    let centre = placement.contact + normal * LIFT;
    let long = forward * placement.half_length;
    let across = right * placement.half_width;

    let corner = |sx: f32, sy: f32, u: f32, v: f32| GpuVertex {
        position: (centre + across * sx + long * sy).to_array(),
        normal: normal.to_array(),
        // Black, with the fade in the alpha: the shader returns black and the
        // alpha-over blend turns it into `dst * (1 - a)`. Only the alpha is
        // read - see `shadow.wesl`.
        colour: [0.0, 0.0, 0.0, placement.strength],
        texcoord: [u, v],
        // Not lit by the mesh rig: a shadow is not a surface.
        lit: 0.0,
        ..bytemuck::Zeroable::zeroed()
    };
    // `v` runs with the craft's forward axis, so the silhouette's nose points
    // where the craft does - the textures are authored nose-up.
    let bl = corner(-1.0, -1.0, 0.0, 1.0);
    let br = corner(1.0, -1.0, 1.0, 1.0);
    let tl = corner(-1.0, 1.0, 0.0, 0.0);
    let tr = corner(1.0, 1.0, 1.0, 0.0);
    [bl, br, tl, br, tr, tl]
}

/// The alpha-over blend a shadow darkens with.
///
/// [`oag_fx::psys::BLEND_ALPHA_OVER`] by another name, and deliberately that
/// one rather than a second copy of the same equation: `src.a * src.rgb +
/// (1 - src.a) * dst.rgb` with `src.rgb` black is exactly `dst * (1 - a)`.
pub const BLEND: wgpu::BlendState =
    oag_mesh_render::mesh_render::lower_blend_state(oag_fx::psys::BLEND_ALPHA_OVER);

/// One craft's silhouette, as pixels.
///
/// Coverage is in the **red** channel - high is shadow - which is the shape
/// Wipeout HD's own `ambient_shadow.gtf` decodes to: a single-channel `B8`
/// texture whose `remap` broadcasts the stored byte across rgb and forces
/// alpha opaque. [`Silhouette::falloff`] matches that convention so both paths
/// sample the same channel.
#[derive(Debug, Clone)]
pub struct Silhouette {
    /// Width in texels.
    pub width: u32,
    /// Height in texels.
    pub height: u32,
    /// `width * height * 4` bytes, RGBA8.
    pub rgba: Vec<u8>,
    /// Whether this project made the image ([`Self::falloff`]) rather than
    /// the disc shipping it. What lets the renderer say so the moment a
    /// player's tier makes it visible.
    pub generated: bool,
}

impl Silhouette {
    /// A one-texel image that is coverage everywhere.
    ///
    /// What the `original` tier's projected hulls sample: their shape is the
    /// polygon, so the texture has to contribute nothing. A one-texel bind is
    /// cheaper than a shader branch and keeps both tiers on one pipeline.
    #[must_use]
    pub fn solid() -> Self {
        Self {
            width: 1,
            height: 1,
            rgba: vec![0xff; 4],
            generated: false,
        }
    }

    /// A soft elliptical falloff, for a title that ships no silhouette of its
    /// own.
    ///
    /// **Ours, and a substitute for a missing asset only.** Every title but
    /// Wipeout HD is in this case: `blob` `0x3e0` and `textureBlob` `0x3df`
    /// are authored zero times on the Pulse disc, so there is nothing to play
    /// instead of this. It is never drawn on a title that ships the real
    /// thing, and the whole tier is off by default.
    ///
    /// Square, because the quad's own rectangle carries the hull's shape - see
    /// [`quad`] - and a squared falloff so the edge reaches zero rather than
    /// clipping, the same curve `exhaust::FlareTexture::placeholder` uses.
    #[must_use]
    pub fn falloff(size: u32) -> Self {
        let size = size.max(1);
        let mut rgba = Vec::with_capacity((size * size * 4) as usize);
        let centre = (size as f32 - 1.0) / 2.0;
        for y in 0..size {
            for x in 0..size {
                let dx = (x as f32 - centre) / centre.max(1.0);
                let dy = (y as f32 - centre) / centre.max(1.0);
                let d = (dx * dx + dy * dy).sqrt().min(1.0);
                let coverage = ((1.0 - d) * (1.0 - d) * 255.0) as u8;
                // Broadcast across rgb with opaque alpha, which is what HD's
                // own remap produces - so `shadow.wesl` reads one channel for
                // both paths rather than branching on where the pixels came
                // from.
                rgba.extend_from_slice(&[coverage, coverage, coverage, 0xff]);
            }
        }
        Self {
            width: size,
            height: size,
            rgba,
            generated: true,
        }
    }

    /// Uploads this image as its own bind group.
    fn bind(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        label: &str,
    ) -> wgpu::BindGroup {
        let texture = oag_gpu::texture::upload_rgba8(
            device,
            queue,
            label,
            (self.width, self.height),
            &self.rgba,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        // Clamped, not repeated: the quad is exactly the silhouette's extent,
        // and a sample that ran off the edge under repeat would put the nose
        // of one shadow at the tail of the next.
        let sampler = oag_gpu::texture::clamp_linear_sampler(device, label);
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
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
}

/// One draw of [`Pipeline::draw`]: a silhouette's bind group and the vertices drawn with it.
pub type Run = (usize, u32, u32);

/// What [`Pipeline::draw`] binds: handles no upload replaces, cloned into a view's recording
/// so a later view's upload can run beside it (a split's overlapped recording).
#[derive(Clone, Debug)]
pub struct Drawer {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    /// One per distinct silhouette, indexed by [`Placement::silhouette`], with
    /// [`Silhouette::solid`] appended at the end for the hull path. Shared, so a clone is one
    /// count.
    silhouettes: std::sync::Arc<[wgpu::BindGroup]>,
    vertices: wgpu::Buffer,
}

/// The blob pass: one pipeline, one vertex buffer, one bind group per
/// silhouette.
///
/// Depth-tested and **not** depth-writing, the same state the exhaust and the
/// particles draw with and for the same reason: a shadow is blended, so a
/// depth write would let it occlude the very geometry it is meant to sit on.
#[derive(Debug)]
pub struct Pipeline {
    drawer: Drawer,
    uniforms: wgpu::Buffer,
    /// Where the appended solid silhouette sits in [`Drawer`]'s list.
    solid: usize,
    /// The last [`Pipeline::upload`]'s vertices and runs, refilled in place.
    batch: Batch,
}

/// One upload's vertices and the runs they draw in, kept between frames.
///
/// A frame's shadow is a few dozen vertices against room for [`MAX_VERTICES`] (192 KiB), so
/// the list is reserved once and refilled, never allocated per view per frame.
#[derive(Debug)]
struct Batch {
    vertices: Vec<GpuVertex>,
    /// `(silhouette, first vertex, count)` per run.
    runs: Vec<Run>,
}

impl Batch {
    fn new() -> Self {
        Self {
            vertices: Vec::with_capacity(MAX_VERTICES),
            runs: Vec::new(),
        }
    }

    /// Replaces the batch with `placements`' quads and `hulls`' triangles.
    ///
    /// The blob quads first, grouped so each texture is one draw; then the `original`
    /// tier's polygons, which all sample the solid texel (`solid`) and are therefore one
    /// draw however many craft cast one.
    fn refill(&mut self, solid: usize, placements: &[Placement], hulls: &[GpuVertex]) {
        let Self { vertices, runs } = self;
        vertices.clear();
        runs.clear();
        for index in 0..solid {
            let first = vertices.len() as u32;
            for placement in placements
                .iter()
                .filter(|p| p.silhouette == index && p.strength > 0.0)
                .take(MAX_QUADS.saturating_sub(vertices.len() / 6))
                .take(MAX_QUAD_VERTICES / 6)
            {
                vertices.extend(quad(placement));
            }
            let count = vertices.len() as u32 - first;
            if count > 0 {
                runs.push((index, first, count));
            }
        }
        let first = vertices.len() as u32;
        let room = MAX_VERTICES - vertices.len();
        // Truncated at a whole triangle: a partial one is a stray wedge across
        // the road, which is worse than a shadow that stops.
        let kept = hulls.len().min(room) / 3 * 3;
        vertices.extend_from_slice(&hulls[..kept]);
        if kept > 0 {
            runs.push((solid, first, kept as u32));
        }
    }
}

impl Pipeline {
    /// Builds the pipeline and uploads every silhouette.
    ///
    /// `format` must be the target the caller's render pass writes and
    /// `sample_count` must match its multisample state - see
    /// `mesh_render::build`. An empty `silhouettes` builds a pipeline that
    /// draws nothing, which is what a title with no shadow texture and no
    /// fallback gets.
    #[must_use]
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        silhouettes: &[Silhouette],
        sample_count: u32,
        velocity: oag_mesh_render::mesh_render::Velocity,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shadow"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!(concat!(env!("OUT_DIR"), "/shadow.wgsl")).into(),
            ),
        });

        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow uniforms"),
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

        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow silhouette"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow"),
            bind_group_layouts: &[Some(&layout), Some(&texture_layout)],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<GpuVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x2,
                        4 => Float32
                    ],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                // The velocity target, where the race has one, rides along
                // write-masked empty: the quad is rebuilt from scratch every
                // frame with no vertex correspondence to reproject, and it
                // writes no depth - so the velocity at its pixels stays the
                // road's behind it. The same reasoning `exhaust::Pipeline`
                // gives for its own.
                targets: &{
                    let mut targets = vec![Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(BLEND),
                        // Colour only: the bloom's glow mask lives in the
                        // alpha channel, and a shadow has no business
                        // brightening anything. See `mesh_render::GlowMask`.
                        write_mask: wgpu::ColorWrites::COLOR,
                    })];
                    targets.extend(velocity.target(true));
                    targets
                },
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                // Two-sided: the quad's winding follows a basis built from the
                // surface normal and the craft's heading, which flips as a
                // craft rolls through a loop. The alternative is a shadow that
                // disappears upside down.
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: oag_mesh_render::mesh_render::DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: sample_count,
                ..Default::default()
            },
            multiview_mask: None,
            cache: oag_gpu::driver_cache::handle(device).as_ref(),
        });

        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shadow uniforms"),
            size: oag_mesh_render::mesh_render::UNIFORMS_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow uniforms"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });

        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shadow vertices"),
            size: (MAX_VERTICES * std::mem::size_of::<GpuVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // The caller's, then one appended solid texel: the `original` tier's
        // polygons carry their own shape and need the sampler to contribute
        // nothing. Appended rather than prepended so a `Placement`'s index
        // still means what the caller passed.
        let solid = silhouettes.len();
        let silhouettes = silhouettes
            .iter()
            .chain(std::iter::once(&Silhouette::solid()))
            .enumerate()
            .map(|(index, image)| {
                image.bind(
                    device,
                    queue,
                    &texture_layout,
                    &format!("shadow silhouette {index}"),
                )
            })
            .collect();

        Self {
            drawer: Drawer {
                pipeline,
                bind_group,
                silhouettes,
                vertices,
            },
            uniforms,
            solid,
            batch: Batch::new(),
        }
    }

    /// Uploads this frame's camera matrix and quads.
    ///
    /// Placements are grouped by [`Placement::silhouette`] so each texture is
    /// one draw call - eight craft on a grid of eight teams is eight draws of
    /// six vertices, and a field sharing one livery is one draw. A placement
    /// naming a silhouette this pipeline was not built with, or one faded to
    /// nothing, is **dropped rather than substituted**: a shadow wearing
    /// another team's outline is worse than no shadow.
    pub fn upload(
        &mut self,
        queue: &dyn oag_gpu::writes::Writes,
        view_projection: &[[f32; 4]; 4],
        placements: &[Placement],
        hulls: &[GpuVertex],
    ) {
        let mut block = [[0.0f32; 4]; 8];
        block[..4].copy_from_slice(view_projection);
        block[4] = [1.0, 0.0, 0.0, 0.0];
        block[5] = [0.0, 1.0, 0.0, 0.0];
        block[6] = [0.0, 0.0, 1.0, 0.0];
        block[7] = [0.0, 0.0, 0.0, 1.0];
        queue.write_buffer(&self.uniforms, 0, bytemuck::cast_slice(&block));

        self.batch.refill(self.solid, placements, hulls);
        if !self.batch.vertices.is_empty() {
            queue.write_buffer(
                &self.drawer.vertices,
                0,
                bytemuck::cast_slice(&self.batch.vertices),
            );
        }
    }

    /// Draws into a pass the caller already opened: [`Drawer::draw`].
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, runs: &[Run]) {
        self.drawer.draw(pass, runs);
    }

    /// The handles [`Self::draw`] binds.
    #[must_use]
    pub fn drawer(&self) -> &Drawer {
        &self.drawer
    }

    /// What the last [`Pipeline::upload`] left to draw, for [`Self::draw`].
    #[must_use]
    pub fn runs(&self) -> &[Run] {
        &self.batch.runs
    }

    /// How many blob quads the last [`Pipeline::upload`] kept.
    ///
    /// An observable for the tests and the loader report: a pass that uploads
    /// nothing and a pass that draws nothing produce the same picture, so the
    /// difference needs something to read.
    #[must_use]
    pub fn quads(&self) -> usize {
        self.batch
            .runs
            .iter()
            .filter(|(index, _, _)| *index != self.solid)
            .map(|(_, _, count)| *count as usize / 6)
            .sum()
    }

    /// How many hull triangles it kept, the same way.
    #[must_use]
    pub fn hull_triangles(&self) -> usize {
        self.batch
            .runs
            .iter()
            .filter(|(index, _, _)| *index == self.solid)
            .map(|(_, _, count)| *count as usize / 3)
            .sum()
    }
}

impl Drawer {
    /// Draws into a pass the caller already opened.
    ///
    /// **After the track and before the hulls.** After, because the road's
    /// depth has to be in the buffer for the quad's depth test to keep it off
    /// the geometry behind; before, because the hulls are opaque and write
    /// depth, so a craft drawn afterwards covers its own shadow where it
    /// overlaps it rather than the shadow drawing over the craft.
    ///
    /// `runs` is what the upload of the view being drawn left ([`Self::runs`]), kept by the view:
    /// a split screen records its views at once, while a later view's upload refills this.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, runs: &[Run]) {
        if runs.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        for (silhouette, first, count) in runs {
            pass.set_bind_group(1, &self.silhouettes[*silhouette], &[]);
            pass.draw(*first..*first + *count, 0..1);
        }
    }
}

mod caster_rig;
pub mod lamp;
mod layer_uniforms;
pub mod map;
pub mod occlusion;
pub mod self_shadow;

#[cfg(test)]
mod tests;
