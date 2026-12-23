//! What the draw tests share: a device, a small scene to draw into, and its pixels back.

use oag_mesh_render::mesh_render::DEPTH_FORMAT;

/// A device with `features` that panics on a validation error; `None` where no adapter has them.
pub fn device_with(features: wgpu::Features) -> Option<(wgpu::Device, wgpu::Queue)> {
    let adapter = oag_gpu::test_adapter::request(&wgpu::Instance::default())?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: features,
        ..Default::default()
    }))
    .ok()?;
    device.on_uncaptured_error(std::sync::Arc::new(|e| panic!("wgpu validation: {e}")));
    Some((device, queue))
}

pub fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    device_with(wgpu::Features::empty())
}

/// A single-sampled colour target and its depth.
pub struct Target {
    colour: wgpu::Texture,
    pub colour_view: wgpu::TextureView,
    pub depth_view: wgpu::TextureView,
}

impl Target {
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        (width, height): (u32, u32),
    ) -> Self {
        let texture = |format, also| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("draw test"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | also,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let colour = texture(format, wgpu::TextureUsages::COPY_SRC);
        let depth = texture(DEPTH_FORMAT, wgpu::TextureUsages::empty());
        Self {
            colour_view: colour.create_view(&Default::default()),
            depth_view: depth.create_view(&Default::default()),
            colour,
        }
    }

    /// Clears the colour to `behind` and the depth to `depth`, then runs `draw` in the pass.
    pub fn draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        behind: [f64; 3],
        depth: f32,
        draw: impl FnOnce(&mut wgpu::RenderPass<'_>),
    ) {
        let [r, g, b] = behind;
        draw(&mut encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("draw test"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.colour_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a: 1.0 }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(depth),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        }));
    }

    /// Submits `encoder` and returns the colour's bytes, its rows tightly packed.
    pub fn read(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: wgpu::CommandEncoder,
    ) -> Vec<u8> {
        queue.submit([encoder.finish()]);
        read_texture(device, queue, &self.colour)
    }
}

/// The bytes of `texture`'s first mip, its rows tightly packed.
pub fn read_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
) -> Vec<u8> {
    let size = texture.size();
    let texel = texture
        .format()
        .block_copy_size(None)
        .expect("a colour format");
    let row = size.width * texel;
    let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("draw test readback"),
        size: u64::from(padded * size.height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: None,
            },
        },
        size,
    );
    queue.submit([encoder.finish()]);
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.expect("mapped"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the readback completes");
    let bytes = readback.slice(..).get_mapped_range().expect("mapped");
    bytes
        .chunks(padded as usize)
        .flat_map(|line| line[..row as usize].iter().copied())
        .collect()
}
