//! The line pass: the track's segments once, the craft's every frame, one colour.

use oag_core::math::{Mat4, Vec3};

use crate::wire::Segment;

/// The wire's colour and the clear colour, gamma-space as the target stores them.
pub const WIRE: [f32; 4] = [0.29, 0.55, 1.0, 1.0];
pub const BACKGROUND: wgpu::Color = wgpu::Color {
    r: 0.059,
    g: 0.071,
    b: 0.094,
    a: 1.0,
};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    view_projection: [[f32; 4]; 4],
    colour: [f32; 4],
    eye: [f32; 4],
    viewport: [f32; 4],
    fade: [f32; 4],
}

/// What one frame draws with.
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    pub view_projection: Mat4,
    pub eye: Vec3,
    pub width: u32,
    pub height: u32,
    /// Line width in pixels.
    pub line: f32,
    /// Distance at which a line has faded to its floor; 0 for none.
    pub fade: f32,
    /// Also draw the track's fine grid, faded out by this distance; 0 for none.
    pub fine: f32,
    /// Draw the track at all.
    pub track: bool,
}

/// The pipeline and the two segment buffers.
#[derive(Debug)]
pub struct Wire {
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    track: wgpu::Buffer,
    track_count: u32,
    fine: wgpu::Buffer,
    fine_count: u32,
    fine_uniforms: wgpu::Buffer,
    fine_bind_group: wgpu::BindGroup,
    use_fine: bool,
    use_track: bool,
    craft: wgpu::Buffer,
    craft_count: u32,
}

/// The alpha a line keeps once faded with distance (`Frame::fade`).
const FADE_FLOOR: f32 = 0.12;

const CRAFT_CAPACITY: u64 = 4096;

impl Wire {
    /// Builds the pass for a `format` target, with the track's lines and its fine grid's
    /// extra lines uploaded once.
    #[must_use]
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        track: &[Segment],
        fine: &[Segment],
    ) -> Self {
        use wgpu::util::DeviceExt;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("site wire"),
            source: wgpu::ShaderSource::Wgsl(include_str!("wire.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("site wire"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("site wire"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let additive = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("site wire"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Segment>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: additive,
                        alpha: additive,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let uniforms_and_group = |label| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: std::mem::size_of::<Uniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                }],
            });
            (buffer, group)
        };
        let (uniforms, bind_group) = uniforms_and_group("site wire uniforms");
        let (fine_uniforms, fine_bind_group) = uniforms_and_group("site wire fine uniforms");
        let track_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("site track"),
            contents: bytemuck::cast_slice(track),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let fine_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("site track fine"),
            contents: bytemuck::cast_slice(fine),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let craft = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("site craft"),
            size: CRAFT_CAPACITY * std::mem::size_of::<Segment>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            uniforms,
            bind_group,
            track: track_buffer,
            track_count: track.len() as u32,
            fine: fine_buffer,
            fine_count: fine.len() as u32,
            fine_uniforms,
            fine_bind_group,
            use_fine: false,
            use_track: true,
            craft,
            craft_count: 0,
        }
    }

    /// Uploads this frame's camera and craft.
    pub fn prepare(&mut self, queue: &wgpu::Queue, frame: &Frame, craft: &[Segment]) {
        let u = Uniforms {
            view_projection: frame.view_projection.to_cols_array_2d(),
            colour: WIRE,
            eye: [frame.eye.x, frame.eye.y, frame.eye.z, 1.0],
            viewport: [
                frame.width as f32,
                frame.height as f32,
                frame.line,
                frame.fade,
            ],
            fade: [FADE_FLOOR, 0.0, 0.0, 0.0],
        };
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&u));
        // The fine grid fades out entirely, so far off only the collision mesh's lines stay.
        let fine = Uniforms {
            viewport: [u.viewport[0], u.viewport[1], u.viewport[2], frame.fine],
            fade: [0.0; 4],
            ..u
        };
        queue.write_buffer(&self.fine_uniforms, 0, bytemuck::bytes_of(&fine));
        let craft = &craft[..craft.len().min(CRAFT_CAPACITY as usize)];
        queue.write_buffer(&self.craft, 0, bytemuck::cast_slice(craft));
        self.craft_count = craft.len() as u32;
        self.use_fine = frame.fine > 0.0;
        self.use_track = frame.track;
    }

    /// Clears `view` and draws the track and the craft into it.
    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("site wire"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(BACKGROUND),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        if self.use_track {
            pass.set_vertex_buffer(0, self.track.slice(..));
            pass.draw(0..6, 0..self.track_count);
            if self.use_fine {
                pass.set_bind_group(0, &self.fine_bind_group, &[]);
                pass.set_vertex_buffer(0, self.fine.slice(..));
                pass.draw(0..6, 0..self.fine_count);
                pass.set_bind_group(0, &self.bind_group, &[]);
            }
        }
        if self.craft_count > 0 {
            // Twice: additive, so the craft read brighter than the road in the one colour.
            pass.set_vertex_buffer(0, self.craft.slice(..));
            pass.draw(0..6, 0..self.craft_count);
            pass.draw(0..6, 0..self.craft_count);
        }
    }
}
