//! The wall on a real device, read back. **Skips when there is no adapter.**

use super::*;

const SIZE: (u32, u32) = (960, 540);

/// The wall's texture bytes after a camera's picture, white above and dark below, was laid on it.
fn shown(camera: Camera) -> Option<Vec<u8>> {
    let instance = wgpu::Instance::default();
    let adapter = oag_gpu::test_adapter::request(&instance)?;
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let texture = |size: (u32, u32), usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: LedWall::FORMAT,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    use wgpu::TextureUsages as Usage;
    let picture = texture((2, 2), Usage::TEXTURE_BINDING | Usage::COPY_DST);
    let half = [[128u8, 128, 128, 255]; 2].concat();
    let dark = [[0u8, 0, 0, 255]; 2].concat();
    let rows = |height| wgpu::Extent3d {
        width: 2,
        height,
        depth_or_array_layers: 1,
    };
    queue.write_texture(
        picture.as_image_copy(),
        &[half, dark].concat(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(8),
            rows_per_image: None,
        },
        rows(2),
    );
    let wall = LedWall::new(&device, SIZE, camera);
    wall.show_camera(&device, &queue, &picture.create_view(&Default::default()));

    // The wall is only ever sampled, so a copy pass of its own reads it.
    let out = texture(SIZE, Usage::RENDER_ATTACHMENT | Usage::COPY_SRC);
    let plain = read_group(&device, &wall.layout, wall.view(), &wall.sampler);
    let mut encoder = device.create_command_encoder(&Default::default());
    crate::pass::draw(
        &mut encoder,
        "led wall",
        &wall.halve,
        &[&plain],
        &out.create_view(&Default::default()),
        (0.0, 0.0),
        SIZE,
    );
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: u64::from(SIZE.0 * SIZE.1 * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        out.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIZE.0 * 4),
                rows_per_image: None,
            },
        },
        out.size(),
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the readback completes");
    let bytes = buffer.slice(..).get_mapped_range().expect("the range");
    Some(bytes.to_vec())
}

fn red(bytes: &[u8], x: u32, y: u32) -> u8 {
    bytes[((y * SIZE.0 + x) * 4) as usize]
}

#[test]
fn a_picture_lies_on_the_wall_as_lamps_with_dark_seams_between_them() {
    let camera = Camera {
        decodes: false,
        v_up: false,
    };
    let Some(bytes) = shown(camera) else {
        return;
    };
    // A lamp is three pixels: its middle one is brighter than the row at its seam.
    let (lamp, seam) = (red(&bytes, 481, 121), red(&bytes, 481, 120));
    assert!(lamp > 150, "the lit half is lit: {lamp}");
    assert!(seam < lamp - 20, "a seam between two rows: {seam}, {lamp}");
    assert!(red(&bytes, 481, 421) < 10, "the dark half stays dark");
}

#[test]
fn a_mesh_that_runs_upwards_gets_the_picture_the_other_way_up() {
    let camera = Camera {
        decodes: false,
        v_up: true,
    };
    let Some(bytes) = shown(camera) else {
        return;
    };
    assert!(red(&bytes, 481, 121) < 10 && red(&bytes, 481, 421) > 150);
}

#[test]
fn a_linear_source_reads_as_its_encoded_picture() {
    let of = |decodes| {
        shown(Camera {
            decodes,
            v_up: false,
        })
    };
    let (Some(plain), Some(linear)) = (of(false), of(true)) else {
        return;
    };
    // 0.5 taken as linear light is 0.74 encoded.
    assert!(red(&linear, 481, 121) > red(&plain, 481, 121) + 10);
}
