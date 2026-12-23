//! What the split-view tests of the chains that grade a picture share: a device, a scene
//! target painted with known grey, a frame to resolve into and its red bytes read back.

pub(crate) const SIZE: (u32, u32) = (64, 64);

pub(crate) fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let adapters = oag_gpu::test_adapter::ordered(&instance);
    let Some(adapter) = adapters.first() else {
        eprintln!("no GPU adapter: skipping");
        return None;
    };
    Some(
        pollster::block_on(adapter.request_device(&Default::default()))
            .expect("a device with no extra features"),
    )
}

/// Writes `level(x, y)` (linear grey, or the stored value on a target that stores encoded
/// values) into a scene target: half floats, or bytes into Wipeout HD's 8-bit one.
pub(crate) fn paint(queue: &wgpu::Queue, texture: &wgpu::Texture, level: impl Fn(u32, u32) -> f32) {
    let bytes = texture.format() == oag_gpu::formats::SCENE_FORMAT_8BIT;
    let mut texels = Vec::new();
    let size = texture.size();
    for y in 0..size.height {
        for x in 0..size.width {
            let value = level(x, y);
            if bytes {
                let v = (value.clamp(0.0, 1.0) * 255.0).round() as u8;
                texels.extend_from_slice(&[v, v, v, 0]);
            } else {
                for channel in [value, value, value, 0.0] {
                    texels.extend_from_slice(&half(channel).to_le_bytes());
                }
            }
        }
    }
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &texels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size.width * if bytes { 4 } else { 8 }),
            rows_per_image: Some(size.height),
        },
        size,
    );
}

/// An `f32` in `[0, 2)` or zero as the half float the scene target stores.
fn half(value: f32) -> u16 {
    if value == 0.0 {
        return 0;
    }
    let bits = value.to_bits();
    let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    ((exponent as u16) << 10) | ((bits >> 13) & 0x3ff) as u16
}

/// Reads the red bytes of the frame `view` was resolved into.
pub(crate) fn read_red(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    output: &wgpu::Texture,
) -> Vec<u8> {
    let size = output.size();
    let row = (size.width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("split test readback"),
        size: u64::from(row * size.height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: output,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        size,
    );
    queue.submit(Some(encoder.finish()));
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.expect("the readback maps"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU");
    let data = readback.slice(..).get_mapped_range().expect("mapped");
    let red = data
        .chunks(row as usize)
        .flat_map(|line| line[..(size.width * 4) as usize].iter().step_by(4).copied())
        .collect();
    drop(data);
    readback.unmap();
    red
}

pub(crate) fn frame(device: &wgpu::Device) -> wgpu::Texture {
    sized_frame(device, SIZE)
}

/// A frame of `size` to resolve into and read back.
pub(crate) fn sized_frame(device: &wgpu::Device, size: (u32, u32)) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("hd split test frame"),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// The mean of `red` over the rows `rows` of the frame.
pub(crate) fn mean(red: &[u8], rows: std::ops::Range<u32>) -> f64 {
    let (from, to) = (rows.start * SIZE.0, rows.end * SIZE.0);
    let slice = &red[from as usize..to as usize];
    slice.iter().map(|&v| f64::from(v)).sum::<f64>() / slice.len() as f64
}
