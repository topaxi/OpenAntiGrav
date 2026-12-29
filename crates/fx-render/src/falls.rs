//! The waterfalls' draw (`oag_mesh::mesh::vex_falls`): the sheets in the race pass, each at
//! the place its authored draw has in the blended list, tested against the scene's depth and
//! writing none.

use std::sync::Arc;

use crate::pipeline::{self, PassShape, desc::*};
use oag_fx::exhaust::FlareTexture;
use oag_mesh::mesh::vex_falls::{FallVertex, Falls};
use oag_mesh::mesh::{
    Blend, BlendFactor, BlendTerm, BlendedView, DepthPoint, ModelTexture, Texels, draw_key,
};
use oag_mesh_render::mesh_render::{Velocity, linear_constants};

mod noise;

const PARAM_BYTES: u64 = 64 + 3 * 16;
const ROCK_BYTES: u64 = (oag_mesh::mesh::vex_falls::shape::ROCKS * 16) as u64;

/// What one view draws the falls with.
#[derive(Debug, Clone)]
pub struct Placement {
    pub view_projection: [f32; 16],
    pub eye: [f32; 3],
    /// The race's clock: the water's pose depends on nothing else.
    pub seconds: f32,
    /// Colour and `1.0` where the circuit fogs, then near and far.
    pub fog: [f32; 4],
    pub ramp: [f32; 2],
}

/// The sheets the last upload's view sees, as a value: a split screen records its views at
/// once, so each view keeps its own.
#[derive(Clone, Debug, Default)]
pub struct Drawn {
    pub sheets: Vec<usize>,
}

#[derive(Debug)]
struct Sheet {
    range: std::ops::Range<u32>,
    min: [f32; 3],
    max: [f32; 3],
    sections: u64,
    layer: u32,
    depth_point: Option<DepthPoint>,
    apron: bool,
    live: bool,
    laid: bool,
    texture: wgpu::BindGroup,
}

/// What [`Drawer::draw`] binds: handles no upload replaces.
#[derive(Clone, Debug)]
pub struct Drawer {
    /// [`APRON`], [`WATER`], [`LIVE`] and [`DETAIL`].
    pipelines: [wgpu::RenderPipeline; 4],
    group: wgpu::BindGroup,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    sheets: Arc<Vec<Sheet>>,
}

/// The falls of one circuit, uploaded, and their pipelines.
#[derive(Debug)]
pub struct Pipeline {
    drawer: Drawer,
    params: wgpu::Buffer,
    drawn: Drawn,
}

const ATTRIBUTES: [Attribute; 12] = packed([
    (0, AttributeFormat::Float32x3),
    (1, AttributeFormat::Float32x4),
    (2, AttributeFormat::Float32x2),
    (3, AttributeFormat::Float32x2),
    (4, AttributeFormat::Float32x2),
    (5, AttributeFormat::Float32),
    (6, AttributeFormat::Float32),
    (7, AttributeFormat::Float32),
    (8, AttributeFormat::Float32x3),
    (9, AttributeFormat::Float32x3),
    (10, AttributeFormat::Float32x2),
    (11, AttributeFormat::Float32x2),
]);

const APRON: usize = 0;
const WATER: usize = 1;
const LIVE: usize = 2;
const DETAIL: usize = 3;

/// How many copies a sheet is drawn as: its own, and a sparser one a little nearer the eye.
const LAYERS: u32 = 2;

/// The next level of a box-filtered chain.
fn halved(texels: &[u8], width: u32, height: u32) -> (Vec<u8>, u32, u32) {
    let (w, h) = ((width / 2).max(1), (height / 2).max(1));
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            for c in 0..4 {
                let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                    .iter()
                    .map(|&(dx, dy)| {
                        let sx = (x * 2 + dx).min(width - 1);
                        let sy = (y * 2 + dy).min(height - 1);
                        u32::from(texels[((sy * width + sx) * 4 + c) as usize])
                    })
                    .sum();
                out.push((sum / 4) as u8);
            }
        }
    }
    (out, w, h)
}

/// One RGBA8 picture with a box-filtered chain under it, `None` where the bytes are not the
/// picture's size.
fn chain(width: u32, height: u32, base: Vec<u8>) -> Option<FlareTexture> {
    if base.len() != (width * height * 4) as usize {
        return None;
    }
    let mut mips: Vec<Vec<u8>> = Vec::new();
    let (mut w, mut h) = (width, height);
    while w > 1 || h > 1 {
        let (next, nw, nh) = halved(mips.last().unwrap_or(&base), w, h);
        mips.push(next);
        (w, h) = (nw, nh);
    }
    Some(FlareTexture {
        width,
        height,
        rgba: base,
        mips,
        // Any bias binds the chain; the sampler here applies none.
        lod_bias: f32::MIN_POSITIVE,
    })
}

fn picture(texture: &ModelTexture) -> Option<FlareTexture> {
    let base = match &texture.texels {
        Texels::Rgba8(bytes) => bytes.to_vec(),
        Texels::Chain(levels) | Texels::Authored(levels) => levels.first()?.to_vec(),
        _ => return None,
    };
    chain(texture.width, texture.height, base)
}

impl Pipeline {
    /// Uploads `falls` and builds the pipelines for a race pass of `format` at `sample_count`.
    #[must_use]
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        // What the scene target stores - see `oag_display::scene_store::SceneStore`.
        store: oag_display::scene_store::SceneStore,
        sample_count: u32,
        velocity: Velocity,
        falls: &Falls,
    ) -> Self {
        let shader = crate::pipeline::shader(
            device,
            "falls",
            include_str!(concat!(env!("OUT_DIR"), "/falls.wgsl")),
        );
        let layout = pipeline::bind_group_layout(
            device,
            "falls",
            &[
                Binding::new(
                    0,
                    Stages::VertexFragment,
                    BindingKind::Uniform {
                        min_size: Some(PARAM_BYTES),
                    },
                ),
                // The fine sheet's vertices move by the same noise.
                Binding::new(
                    1,
                    Stages::VertexFragment,
                    BindingKind::Texture {
                        filterable: true,
                        multisampled: false,
                    },
                ),
                Binding::new(2, Stages::VertexFragment, BindingKind::Sampler),
            ],
        );
        let texture_layout = pipeline::bind_group_layout(
            device,
            "falls sheet",
            &[
                Binding::texture(0),
                Binding::sampler(1),
                Binding::new(
                    2,
                    Stages::VertexFragment,
                    BindingKind::Uniform {
                        min_size: Some(ROCK_BYTES),
                    },
                ),
            ],
        );
        let pipeline_layout =
            pipeline::pipeline_layout(device, "falls", &[&layout, &texture_layout]);
        let buffer = |label: &str, usage, contents: &[u8]| {
            oag_gpu::init_buffer::init(device, label, usage, contents)
        };
        let shape = PassShape {
            device,
            format,
            sample_count,
            velocity,
        };
        let buffers = [VertexBuffer {
            stride: std::mem::size_of::<FallVertex>() as u64,
            attributes: &ATTRIBUTES,
        }];
        let build =
            |label: &'static str, vertex: &'static str, fragment: &'static str, blend: Blend| {
                pipeline::lower(
                    shape,
                    &pipeline_layout,
                    &shader,
                    &Description {
                        label,
                        vertex,
                        fragment,
                        constants: linear_constants(format, store),
                        buffers: &buffers,
                        topology: Topology::TriangleList,
                        cull: Cull::None,
                        // A body is redrawn on the very triangles the circuit drew.
                        depth: Some(Depth {
                            test: Compare::LessEqual,
                            write: false,
                            bias: DepthBias {
                                constant: -2,
                                slope: -1.0,
                                clamp: 0.0,
                            },
                        }),
                        colour: Colour {
                            format: ColourFormat::Scene,
                            blend: Some(blend),
                            // The scene's alpha is the post chain's.
                            writes: Writes::Rgb,
                        },
                        velocity: pipeline::desc::Velocity::Masked,
                        multisampled: true,
                    },
                )
            };
        let term = |src, dst| BlendTerm { src, dst };
        let keeps_alpha = term(BlendFactor::One, BlendFactor::Zero);
        let over = Blend {
            colour: term(BlendFactor::One, BlendFactor::OneMinusSrcAlpha),
            alpha: keeps_alpha,
        };
        let apron = build("falls apron", "vs_main", "fs_apron", over);
        let water = build("falls water", "vs_main", "fs_water", over);
        let live = build("falls live", "vs_live", "fs_live", over);
        // Twice the product: a half leaves the scene as it is.
        let detail = build(
            "falls detail",
            "vs_main",
            "fs_detail",
            Blend {
                colour: term(BlendFactor::Dst, BlendFactor::Src),
                alpha: keeps_alpha,
            },
        );
        let repeat = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("falls sheet"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let upload = |picture: FlareTexture| {
            crate::texture::upload(&picture, device, queue, "falls sheet")
                .create_view(&Default::default())
        };
        let (side, texels) = noise::texels();
        let heights = upload(chain(side, side, texels).expect("a whole picture of heights"));
        let sheets = falls
            .sheets
            .iter()
            .filter_map(|sheet| {
                if sheet.range.is_empty() {
                    return None;
                }
                let view = upload(picture(&sheet.texture)?);
                let first = falls.indices[sheet.range.start as usize] as usize;
                Some(Sheet {
                    range: sheet.range.clone(),
                    min: sheet.min,
                    max: sheet.max,
                    sections: sheet.sections,
                    layer: sheet.layer,
                    depth_point: sheet.depth_point,
                    apron: matches!(falls.vertices[first].kind.round() as u32, 2 | 3 | 5),
                    live: falls.vertices[first].kind >= oag_mesh::mesh::vex_falls::live::SHEET,
                    laid: falls.vertices[first].style < 0.0,
                    texture: pipeline::bind_group(
                        device,
                        "falls sheet",
                        &texture_layout,
                        &[
                            wgpu::BindingResource::TextureView(&view),
                            wgpu::BindingResource::Sampler(&repeat),
                            buffer(
                                "falls rocks",
                                wgpu::BufferUsages::UNIFORM,
                                bytemuck::cast_slice(&sheet.rocks),
                            )
                            .as_entire_binding(),
                        ],
                    ),
                })
            })
            .collect();
        let params = buffer(
            "falls",
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            &[0; PARAM_BYTES as usize],
        );
        let group = pipeline::bind_group(
            device,
            "falls",
            &layout,
            &[
                params.as_entire_binding(),
                wgpu::BindingResource::TextureView(&heights),
                wgpu::BindingResource::Sampler(&repeat),
            ],
        );
        Self {
            drawer: Drawer {
                pipelines: [apron, water, live, detail],
                group,
                vertices: buffer(
                    "falls",
                    wgpu::BufferUsages::VERTEX,
                    bytemuck::cast_slice(&falls.vertices),
                ),
                indices: buffer(
                    "falls",
                    wgpu::BufferUsages::INDEX,
                    bytemuck::cast_slice(&falls.indices),
                ),
                sheets: Arc::new(sheets),
            },
            params,
            drawn: Drawn::default(),
        }
    }

    /// This view's camera, and the sheets it can see of those whose sections `allows`.
    pub fn upload(
        &mut self,
        queue: &dyn oag_gpu::writes::Writes,
        placement: &Placement,
        allows: impl Fn(u64) -> bool,
    ) {
        let view_projection = oag_core::math::Mat4::from_cols_array(&placement.view_projection);
        self.drawn.sheets.clear();
        for (at, sheet) in self.drawer.sheets.iter().enumerate() {
            if !allows(sheet.sections) {
                continue;
            }
            let corners: [[f32; 4]; 8] = std::array::from_fn(|i| {
                let pick = |a: usize| {
                    if i >> a & 1 == 0 {
                        sheet.min[a]
                    } else {
                        sheet.max[a]
                    }
                };
                (view_projection * oag_core::math::Vec4::new(pick(0), pick(1), pick(2), 1.0))
                    .to_array()
            });
            // Outside one side of the view with every corner is outside the view.
            let outside = |test: &dyn Fn(&[f32; 4]) -> bool| corners.iter().all(test);
            if outside(&|c| c[0] < -c[3])
                || outside(&|c| c[0] > c[3])
                || outside(&|c| c[1] < -c[3])
                || outside(&|c| c[1] > c[3])
                || outside(&|c| c[2] < 0.0)
                || outside(&|c| c[2] > c[3])
            {
                continue;
            }
            self.drawn.sheets.push(at);
        }
        if self.drawn.sheets.is_empty() {
            return;
        }
        let mut params = [0.0_f32; (PARAM_BYTES / 4) as usize];
        params[..16].copy_from_slice(&placement.view_projection);
        params[16..19].copy_from_slice(&placement.eye);
        params[19] = placement.seconds;
        params[20..24].copy_from_slice(&placement.fog);
        params[24..26].copy_from_slice(&placement.ramp);
        queue.write_buffer(&self.params, 0, bytemuck::cast_slice(&params));
    }

    /// What the last upload left to draw.
    #[must_use]
    pub fn drawn(&self) -> Drawn {
        self.drawn.clone()
    }

    /// The handles the race pass draws with.
    #[must_use]
    pub fn drawer(&self) -> &Drawer {
        &self.drawer
    }
}

impl Drawer {
    /// Where sheet `index` belongs in the blended list of `view`.
    #[must_use]
    pub fn key(&self, view: BlendedView, index: usize) -> u32 {
        let sheet = &self.sheets[index];
        draw_key(view, sheet.layer, sheet.depth_point)
    }

    /// Draws sheet `index` into a pass the caller opened.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, index: usize) {
        let Some(sheet) = self.sheets.get(index) else {
            return;
        };
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_bind_group(1, &sheet.texture, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        if sheet.laid {
            pass.set_pipeline(&self.pipelines[DETAIL]);
            pass.draw_indexed(sheet.range.clone(), 0, 0..1);
        }
        if sheet.live {
            pass.set_pipeline(&self.pipelines[LIVE]);
            pass.draw_indexed(sheet.range.clone(), 0, 0..1);
            return;
        }
        pass.set_pipeline(&self.pipelines[if sheet.apron { APRON } else { WATER }]);
        let copies = if sheet.apron { 1 } else { LAYERS };
        pass.draw_indexed(sheet.range.clone(), 0, 0..copies);
    }
}
