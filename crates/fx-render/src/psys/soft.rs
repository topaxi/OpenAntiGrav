//! Particles that a surface does not cut in a hard line, for the effects a track file places.
//!
//! A particle is a flat quad, so a big one near a road or a wall ends where it runs into it. This
//! draws after the scene instead, reads the scene's depth, and fades each quad out over half its
//! own shorter edge where it lies behind the surface. In front of every surface it draws exactly
//! what [`super::Pipeline::draw`] does.

use crate::pipeline::{self, PassShape, desc::*};
use oag_fx::psys::{BLEND, BLEND_ALPHA_OVER};
use oag_mesh::mesh::GpuVertex;
use wgpu::util::DeviceExt;

/// Vertices of a particle's quad.
const QUAD: usize = 6;
/// The shader's uniform block: a view projection and a model matrix.
const PARAM_BYTES: u64 = 128;

/// What one view draws.
#[derive(Debug, Clone, Default)]
pub struct Placement {
    pub additive: Vec<GpuVertex>,
    pub alpha_over: Vec<GpuVertex>,
    pub view_projection: [[f32; 4]; 4],
    /// The projection's depth offset, its fourth column's `z`.
    pub depth_offset: f32,
    /// How far between the last two ticks the frame draws, `1.0` at a tick.
    pub draw_alpha: f32,
    /// The view's rectangle in the target.
    pub viewport: (f32, f32, f32, f32),
}

impl Placement {
    /// Whether there is a particle to draw.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.additive.is_empty() && self.alpha_over.is_empty()
    }
}

/// The pipelines, over the sheet of the [`super::Pipeline`] they are built beside.
#[derive(Debug)]
pub struct Pipeline {
    additive: wgpu::RenderPipeline,
    alpha_over: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sheet: wgpu::TextureView,
    sampler: wgpu::Sampler,
}

/// How far behind a surface each vertex's quad still shows: half its shorter edge.
fn reaches(vertices: &[GpuVertex]) -> Vec<f32> {
    let edge = |a: &GpuVertex, b: &GpuVertex| {
        (0..3)
            .map(|i| (a.position[i] - b.position[i]).powi(2))
            .sum::<f32>()
            .sqrt()
    };
    vertices
        .chunks(QUAD)
        .flat_map(|quad| {
            let reach = match quad {
                [a, b, c, ..] => (0.5 * edge(a, b).min(edge(a, c))).max(1e-3),
                _ => 1e-3,
            };
            std::iter::repeat_n(reach, quad.len())
        })
        .collect()
}

impl Pipeline {
    /// Builds the pair for a single-sampled scene target of `format` and a depth of
    /// `sample_count`. `sheet` and `sampler` are the sprite sheet's.
    pub(super) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        store: oag_display::scene_store::SceneStore,
        sample_count: u32,
        lod_bias: f32,
        (sheet, sampler): (wgpu::TextureView, wgpu::Sampler),
    ) -> Self {
        let source = include_str!(concat!(env!("OUT_DIR"), "/psys.wgsl"));
        let source = if sample_count > 1 {
            source
                .replace(
                    "var depth_tex: texture_2d<f32>;",
                    "var depth_tex: texture_multisampled_2d<f32>;",
                )
                .replace(
                    "const SAMPLES: i32 = 1;",
                    &format!("const SAMPLES: i32 = {sample_count};"),
                )
        } else {
            // One sample is level 0 of a plain texture, which is what the loop's index reads.
            source.to_owned()
        };
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("psys soft"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let layout = pipeline::bind_group_layout(
            device,
            "psys soft",
            &[
                Binding::uniform(0, Stages::Vertex),
                Binding::texture(1),
                Binding::sampler(2),
                Binding::new(
                    3,
                    Stages::Fragment,
                    BindingKind::Texture {
                        filterable: false,
                        multisampled: sample_count > 1,
                    },
                ),
            ],
        );
        let pipeline_layout = pipeline::pipeline_layout(device, "psys soft", &[&layout]);
        let constants = [
            oag_mesh_render::mesh_render::linear_constants(format, store),
            &[("disc_lod_bias", f64::from(lod_bias))],
        ]
        .concat();
        let attributes: Vec<_> = MESH_ATTRIBUTES
            .into_iter()
            .chain(super::SHIFT_ATTRIBUTES)
            .collect();
        let reach = [Attribute {
            location: 7,
            format: AttributeFormat::Float32,
            offset: 0,
        }];
        let build = |label: &'static str, blend| {
            pipeline::lower(
                PassShape::single(device, format),
                &pipeline_layout,
                &shader,
                &Description {
                    label,
                    vertex: "vs_soft",
                    fragment: "fs_soft",
                    constants: &constants,
                    buffers: &[
                        VertexBuffer {
                            stride: std::mem::size_of::<GpuVertex>() as u64,
                            attributes: &attributes,
                        },
                        VertexBuffer {
                            stride: 4,
                            attributes: &reach,
                        },
                    ],
                    topology: Topology::TriangleList,
                    cull: Cull::None,
                    depth: None,
                    colour: Colour {
                        format: ColourFormat::Scene,
                        blend: Some(blend),
                        writes: Writes::Rgb,
                    },
                    velocity: pipeline::desc::Velocity::Absent,
                    multisampled: false,
                },
            )
        };
        Self {
            additive: build("psys soft additive", BLEND),
            alpha_over: build("psys soft alpha-over", BLEND_ALPHA_OVER),
            layout,
            sheet,
            sampler,
        }
    }

    /// Draws `placement` into `scene`, which is single-sampled, reading `depth`.
    ///
    /// Its buffers are made here: bursts are short and small, and a split screen records its
    /// views at once.
    pub fn encode(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        scene: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        placement: &Placement,
    ) {
        if placement.is_empty() {
            return;
        }
        let mut block = [[0.0_f32; 4]; (PARAM_BYTES / 16) as usize];
        block[..4].copy_from_slice(&placement.view_projection);
        block[4][3] = placement.draw_alpha - 1.0;
        block[5][3] = placement.depth_offset;
        let buffer = |contents: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("psys soft"),
                contents,
                usage,
            })
        };
        let uniforms = buffer(bytemuck::cast_slice(&block), wgpu::BufferUsages::UNIFORM);
        let vertices = [&placement.alpha_over[..], &placement.additive[..]].concat();
        let reaches = buffer(
            bytemuck::cast_slice(&reaches(&vertices)),
            wgpu::BufferUsages::VERTEX,
        );
        let split = placement.alpha_over.len() as u32;
        let end = vertices.len() as u32;
        let vertices = buffer(bytemuck::cast_slice(&vertices), wgpu::BufferUsages::VERTEX);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("psys soft"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&self.sheet),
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
        let stamp = oag_gpu::timing::stamp("psys soft");
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("psys soft"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: scene,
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
        oag_gpu::perfprobe::marks::mark(&mut pass, "psys soft");
        let (x, y, width, height) = placement.viewport;
        pass.set_viewport(x, y, width, height, 0.0, 1.0);
        pass.set_scissor_rect(x as u32, y as u32, width as u32, height as u32);
        pass.set_bind_group(0, &group, &[]);
        pass.set_vertex_buffer(0, vertices.slice(..));
        pass.set_vertex_buffer(1, reaches.slice(..));
        for (pipeline, range) in [(&self.alpha_over, 0..split), (&self.additive, split..end)] {
            if !range.is_empty() {
                pass.set_pipeline(pipeline);
                pass.draw(range, 0..1);
            }
        }
        oag_gpu::perfprobe::marks::close(&mut pass);
    }
}
