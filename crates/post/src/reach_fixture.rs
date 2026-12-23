//! What the glow-reach tests of the chains share: a picture with one bright spot, drawn whole or
//! squeezed into a packed eye's columns or rows, and how far the glow reaches from it in the
//! whole picture's pixels.

/// Half the spot's side in the whole picture's pixels.
const SPOT: f32 = 8.0;

/// The share of the picture's columns and rows each way of drawing it has.
pub(crate) const PACKINGS: [(&str, (f32, f32)); 2] =
    [("side by side", (0.5, 1.0)), ("top and bottom", (1.0, 0.5))];

/// The target's size for `picture` drawn with `share` of its columns and rows.
pub(crate) fn drawn_size(picture: (u32, u32), share: (f32, f32)) -> (u32, u32) {
    (
        (picture.0 as f32 * share.0) as u32,
        (picture.1 as f32 * share.1) as u32,
    )
}

/// Writes a black scene with the spot at its middle, at `level`, into the half-float `texture`.
pub(crate) fn paint_spot(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    share: (f32, f32),
    level: f32,
) {
    let size = texture.size();
    let lit = |at: u32, side: u32, share: f32| {
        ((at as f32 + 0.5) - side as f32 / 2.0).abs() < SPOT * share
    };
    let mut bytes = Vec::new();
    for y in 0..size.height {
        for x in 0..size.width {
            let on = lit(x, size.width, share.0) && lit(y, size.height, share.1);
            let v = if on { level } else { 0.0 };
            for channel in [v, v, v, 0.0] {
                bytes.extend_from_slice(&half_float(channel).to_le_bytes());
            }
        }
    }
    queue.write_texture(
        texture.as_image_copy(),
        &bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size.width * 8),
            rows_per_image: None,
        },
        size,
    );
}

/// An `f32` in `[0, 2)` or zero as the half float the scene target stores.
fn half_float(v: f32) -> u16 {
    if v == 0.0 {
        return 0;
    }
    let bits = v.to_bits();
    let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    ((exponent as u16) << 10) | ((bits >> 13) & 0x3ff) as u16
}

/// A frame of `size` to resolve into and read back.
pub(crate) fn output(device: &wgpu::Device, size: (u32, u32)) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("glow reach frame"),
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

fn read_red(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) -> Vec<f32> {
    let size = texture.size();
    let row = (size.width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("glow reach readback"),
        size: u64::from(row * size.height),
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
    let mut red = Vec::new();
    for line in data.chunks(row as usize) {
        red.extend(
            line[..(size.width * 4) as usize]
                .iter()
                .step_by(4)
                .map(|&v| f32::from(v)),
        );
    }
    red
}

/// How far from the middle, in the whole picture's pixels, the glow round the spot falls to half
/// of what it is just outside it: `[across, down]`.
pub(crate) fn half_widths(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    frame: &wgpu::Texture,
    share: (f32, f32),
) -> [f32; 2] {
    let red = read_red(device, queue, frame);
    let size = frame.size();
    let (width, height) = (size.width as usize, size.height as usize);
    let black = red[0];
    let at = |x: usize, y: usize| red[y * width + x] - black;
    let along = |length: usize, share: f32, texel: &dyn Fn(usize) -> f32| {
        // Pixel centres past the middle, as distances in the whole picture.
        let samples: Vec<(f32, f32)> = (length / 2..length)
            .map(|i| (((i - length / 2) as f32 + 0.5) / share, texel(i)))
            .collect();
        let value = |distance: f32| {
            let next = samples.partition_point(|s| s.0 < distance);
            let (a, b) = (samples[next - 1], samples[next]);
            a.1 + (b.1 - a.1) * (distance - a.0) / (b.0 - a.0)
        };
        let start = SPOT + 4.0;
        let half = value(start) / 2.0;
        assert!(half > 2.0, "the spot has no glow to measure: {half}");
        let beyond = samples
            .iter()
            .position(|s| s.0 > start && s.1 <= half)
            .expect("the glow ends inside the picture");
        let (a, b) = (samples[beyond - 1], samples[beyond]);
        a.0 + (b.0 - a.0) * (a.1 - half) / (a.1 - b.1).max(1e-3)
    };
    [
        along(width, share.0, &|x| {
            (at(x, height / 2 - 1) + at(x, height / 2)) / 2.0
        }),
        along(height, share.1, &|y| {
            (at(width / 2 - 1, y) + at(width / 2, y)) / 2.0
        }),
    ]
}
