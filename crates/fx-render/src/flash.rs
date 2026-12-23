//! The flash's draw: one full-screen quad, additive, colour only.

use crate::pipeline::{self, PassShape, desc::*};
use oag_mesh_render::mesh_render::Velocity;
use oag_mesh_render::mesh_render::linear_constants;

/// What the last upload left to draw, as a value: a split screen records its views at once, so
/// each view keeps its own while a later view's upload refills the pipeline. `draw` draws it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Drawn {
    visible: bool,
}

/// What [`Pipeline::draw`] binds, cloned into a view's recording (`crate::exhaust::Drawer`).
#[derive(Clone, Debug)]
pub struct Drawer {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
}

/// The flash pipeline and its one-colour uniform.
#[derive(Debug)]
pub struct Pipeline {
    drawer: Drawer,
    uniforms: wgpu::Buffer,
    /// Whether the last [`Pipeline::upload`] had anything to draw.
    visible: bool,
}

impl Pipeline {
    /// Builds the pipeline for a pass writing `format` at `sample_count`,
    /// with the race's velocity target when `velocity` says so.
    #[must_use]
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        // What the scene target stores - see `oag_display::scene_store::SceneStore`.
        store: oag_display::scene_store::SceneStore,
        sample_count: u32,
        velocity: Velocity,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("screen flash"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!(concat!(env!("OUT_DIR"), "/flash.wgsl")).into(),
            ),
        });
        let layout = pipeline::bind_group_layout(
            device,
            "screen flash",
            &[Binding::uniform(0, Stages::Fragment)],
        );
        let pipeline = pipeline::lower(
            PassShape {
                device,
                format,
                sample_count,
                velocity,
            },
            &pipeline::pipeline_layout(device, "screen flash", &[&layout]),
            &shader,
            &Description {
                label: "screen flash",
                vertex: "vs_main",
                fragment: "fs_main",
                constants: linear_constants(format, store),
                buffers: &[],
                topology: Topology::TriangleList,
                cull: Cull::None,
                // Depth test off, as `ScreenFlash_Draw` sets it; the attachment
                // is still bound, so the state names it.
                depth: Some(Depth::read(Compare::Always)),
                colour: Colour {
                    format: ColourFormat::Scene,
                    // `BlendFunc(ADD, SRC_ALPHA, FIX 0xffffff)`, the same factors
                    // as the particles' additive class.
                    blend: Some(oag_fx::psys::BLEND),
                    // `ScreenFlash_Draw` clears the bloom's glow-mask write first.
                    writes: Writes::Rgb,
                },
                velocity: pipeline::desc::Velocity::Masked,
                multisampled: true,
            },
        );
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screen flash"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("screen flash"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        Self {
            drawer: Drawer {
                pipeline,
                bind_group,
            },
            uniforms,
            visible: false,
        }
    }

    /// This frame's colour, [`oag_fx::flash::ScreenFlash::colour`]; `None` draws
    /// nothing.
    pub fn upload(&mut self, queue: &dyn oag_gpu::writes::Writes, colour: Option<[f32; 4]>) {
        self.visible = colour.is_some();
        if let Some(colour) = colour {
            queue.write_buffer(&self.uniforms, 0, bytemuck::cast_slice(&colour));
        }
    }

    /// What the last upload left to draw, for [`Self::draw`].
    #[must_use]
    pub fn drawn(&self) -> Drawn {
        Drawn {
            visible: self.visible,
        }
    }

    /// Draws the quad: [`Drawer::draw`].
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
    /// Draws the quad into a pass the caller opened, after everything the
    /// flash should wash over.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, drawn: Drawn) {
        if !drawn.visible {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}
