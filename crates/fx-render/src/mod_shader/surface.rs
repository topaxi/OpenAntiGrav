//! A track surface a mod's shader draws: the mesh's own vertices, over the material the circuit
//! drew for them. Built once, when the race's [`Stage`] is, and drawn in every view.

use oag_mesh::mesh::GpuVertex;
use oag_mesh_render::mesh_render::linear_constants;
use wgpu::util::DeviceExt;

use super::Stage;
use super::pipeline::{bind, state};
use crate::pipeline::{self, PassShape, desc::*};

/// What [`Stage::set_surfaces`] is given per mesh.
#[derive(Debug)]
pub struct TrackSurface<'a> {
    /// The place of its shader in [`Stage::new`]'s list.
    pub shader: usize,
    /// A triangle list.
    pub vertices: &'a [GpuVertex],
    /// The material is single sided, so the shader is too.
    pub culled: bool,
    /// A cut-out material's alpha-test reference.
    pub cutout: Option<f32>,
    /// The material's texture as `(width, height, rgba)`, what `surface_texture` reads.
    pub texture: Option<(u32, u32, &'a [u8])>,
}

#[derive(Debug)]
pub(super) struct Surface {
    pub(super) shader: usize,
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    vertices: wgpu::Buffer,
    count: u32,
}

impl Surface {
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.draw(0..self.count, 0..1);
    }
}

/// Toward the eye by this much, so the surface does not fight the material it lies on: the two
/// are transformed by different shader code.
const BIAS: DepthBias = DepthBias {
    constant: -2,
    slope: -1.0,
    clamp: 0.0,
};

/// A surface's vertex, the attributes `vs_mesh` reads.
const ATTRIBUTES: [Attribute; 3] = [
    crate::psys::SURFACE_ATTRIBUTES[0],
    crate::psys::SURFACE_ATTRIBUTES[1],
    crate::psys::SURFACE_ATTRIBUTES[2],
];

/// The material's texture with its box-filtered chain.
fn mipped(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    (width, height, rgba): (u32, u32, &[u8]),
) -> wgpu::TextureView {
    let mips: Vec<Vec<u8>> = oag_mesh::mesh::mip_chain(width, height, rgba)
        .into_iter()
        .skip(1)
        .map(|(_, _, texels)| texels)
        .collect();
    let size = (width, height);
    oag_gpu::texture::upload_rgba8_chain(device, queue, "mod track surface", size, rgba, &mips)
        .create_view(&Default::default())
}

impl Stage {
    /// Builds the track's surfaces, replacing what was built. A surface whose shader did not
    /// load is left out, so the material alone shows; one the device refuses joins
    /// [`Self::failures`].
    pub fn set_surfaces(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surfaces: &[TrackSurface<'_>],
    ) {
        if surfaces.is_empty() {
            return;
        }
        let pipeline_layout = pipeline::pipeline_layout(device, "mod surface", &[&self.layout]);
        let target = PassShape {
            device,
            format: self.format,
            sample_count: self.sample_count,
            velocity: self.velocity,
        };
        let mut pipelines: std::collections::BTreeMap<(usize, bool, u32), wgpu::RenderPipeline> =
            std::collections::BTreeMap::new();
        let mut built = Vec::new();
        for surface in surfaces {
            let (Some(Some(slot)), Some(Some((module, blend)))) = (
                self.slots.get(surface.shader),
                self.modules.get(surface.shader),
            ) else {
                continue;
            };
            if surface.vertices.is_empty() {
                continue;
            }
            // No reference is a negative one: the fragment stage discards nothing.
            let cutout = surface.cutout.unwrap_or(-1.0);
            let key = (surface.shader, surface.culled, cutout.to_bits());
            let mut constants = linear_constants(target.format, self.store).to_vec();
            constants.push(("oag_cutout", f64::from(cutout)));
            let pipeline = match pipelines.get(&key) {
                Some(pipeline) => pipeline.clone(),
                None => {
                    let made = oag_gpu::shader_file::scoped(device, || {
                        pipeline::lower(
                            target,
                            &pipeline_layout,
                            module,
                            &Description {
                                label: "mod shader track surface",
                                vertex: "vs_mesh",
                                fragment: "fs_mesh",
                                constants: &constants,
                                buffers: &[VertexBuffer {
                                    stride: size_of::<GpuVertex>() as u64,
                                    attributes: &ATTRIBUTES,
                                }],
                                topology: Topology::TriangleList,
                                cull: if surface.culled {
                                    Cull::Back
                                } else {
                                    Cull::None
                                },
                                depth: Some(Depth {
                                    test: Compare::LessEqual,
                                    write: false,
                                    bias: BIAS,
                                }),
                                colour: Colour {
                                    format: ColourFormat::Scene,
                                    blend: Some(state(*blend)),
                                    writes: Writes::Rgb,
                                },
                                velocity: pipeline::desc::Velocity::Masked,
                                multisampled: true,
                            },
                        )
                    });
                    match made {
                        Ok(pipeline) => {
                            pipelines.insert(key, pipeline.clone());
                            pipeline
                        }
                        Err(why) => {
                            self.failures.push(format!(
                                "shader {} left off the track: {why}; the material draws alone",
                                surface.shader
                            ));
                            continue;
                        }
                    }
                }
            };
            let own = surface.texture.map(|t| mipped(device, queue, t));
            let bind_group = bind(
                device,
                &self.layout,
                &self.sampler,
                slot,
                &self.fallback,
                own.as_ref().unwrap_or(&self.white),
            );
            let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("mod shader track surface"),
                contents: bytemuck::cast_slice(surface.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
            built.push(Surface {
                shader: surface.shader,
                pipeline,
                bind_group,
                vertices,
                count: surface.vertices.len() as u32,
            });
        }
        self.drawer.surfaces = built.into();
    }

    /// How many surfaces are built.
    #[must_use]
    pub fn surface_count(&self) -> usize {
        self.drawer.surfaces.len()
    }
}
