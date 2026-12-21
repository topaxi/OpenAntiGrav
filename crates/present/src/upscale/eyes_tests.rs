//! A stereo frame resolves each eye alone and only then lays them together: with FXAA, SMAA and
//! FSR 1 each on, the anaglyph's red is the left eye resolved by itself and its green and blue the
//! right eye's. A filter run on the laid picture would detect edges on a luma that mixes both.

use super::*;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SCENE: (u32, u32) = (64, 32);

fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let adapter = oag_gpu::test_adapter::request(&instance)?;
    pollster::block_on(adapter.request_device(&Default::default())).ok()
}

/// A hard diagonal edge, a different one for each eye, grey levels so every channel carries it.
fn pattern(right: bool) -> Vec<u8> {
    let (w, h) = SCENE;
    (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            let lit = if right { x + y * 3 < 70 } else { x > y * 2 };
            let v = if lit { 230 } else { 20 };
            [v, v, v, 255]
        })
        .collect()
}

/// Draws `eye`'s pattern into the scene target `view`, through the blit.
fn draw_pattern(
    framebuffer: &Framebuffer,
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    view: &wgpu::TextureView,
    right: bool,
) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("pattern"),
        size: wgpu::Extent3d {
            width: SCENE.0,
            height: SCENE.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    queue.write_texture(
        texture.as_image_copy(),
        &pattern(right),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(SCENE.0 * 4),
            rows_per_image: Some(SCENE.1),
        },
        texture.size(),
    );
    let bind = framebuffer.source(device, &texture.create_view(&Default::default()));
    let mut encoder = device.create_command_encoder(&Default::default());
    let rect = (0.0, 0.0, SCENE.0 as f32, SCENE.1 as f32);
    framebuffer.present(&mut encoder, view, rect, Some(&bind));
    queue.submit(Some(encoder.finish()));
}

fn read_output(
    framebuffer: &Framebuffer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    mut encoder: wgpu::CommandEncoder,
) -> Vec<u8> {
    let (w, h) = framebuffer.output_size();
    let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: u64::from(row * h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        framebuffer.output_texture().as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(h),
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU");
    let mapped = slice.get_mapped_range().expect("the readback");
    mapped
        .chunks_exact(row as usize)
        .flat_map(|line| line[..(w * 4) as usize].to_vec())
        .collect()
}

fn presentation(reconstruction: Reconstruction) -> Presentation {
    Presentation {
        reconstruction,
        sharpness: 0.2,
        brightness: Brightness::NEUTRAL,
        gamma: Gamma::NEUTRAL,
    }
}

/// One eye's picture resolved on a framebuffer of its own.
fn alone(
    gpu: (&wgpu::Device, &wgpu::Queue),
    output: (u32, u32),
    reconstruction: Reconstruction,
    right: bool,
) -> Vec<u8> {
    let (device, queue) = gpu;
    let mut framebuffer = Framebuffer::new(device, FORMAT, SCENE).expect("a framebuffer");
    framebuffer.resize_output(device, output);
    draw_pattern(&framebuffer, gpu, framebuffer.view(), right);
    let mut encoder = device.create_command_encoder(&Default::default());
    let rect = (0.0, 0.0, output.0 as f32, output.1 as f32);
    let _ = framebuffer.resolve_scene(
        device,
        queue,
        &mut encoder,
        rect,
        &presentation(reconstruction),
        None,
        None,
    );
    read_output(&framebuffer, device, queue, encoder)
}

fn each_eye_is_resolved_alone(reconstruction: Reconstruction, output: (u32, u32)) {
    let Some((device, queue)) = device() else {
        return;
    };
    let gpu = (&device, &queue);
    let left = alone(gpu, output, reconstruction, false);
    let right = alone(gpu, output, reconstruction, true);
    // A filter that did nothing would make every comparison below vacuous.
    assert_ne!(
        left,
        alone(gpu, output, Reconstruction::Off, false),
        "{reconstruction:?} changed nothing"
    );

    let mut framebuffer = Framebuffer::new(&device, FORMAT, SCENE).expect("a framebuffer");
    framebuffer.resize_output(&device, output);
    draw_pattern(&framebuffer, gpu, framebuffer.view(), false);
    let right_view = framebuffer.right_eye_view(&device).expect("the right eye");
    draw_pattern(&framebuffer, gpu, &right_view, true);
    let mut encoder = device.create_command_encoder(&Default::default());
    let rect = (0.0, 0.0, output.0 as f32, output.1 as f32);
    framebuffer.resolve_eyes(
        &device,
        &queue,
        &mut encoder,
        rect,
        &presentation(reconstruction),
    );
    framebuffer.lay_anaglyph(&device, &mut encoder, false);
    let laid = read_output(&framebuffer, &device, &queue, encoder);

    for (i, pixel) in laid.as_chunks::<4>().0.iter().enumerate() {
        let (l, r) = (&left[i * 4..i * 4 + 4], &right[i * 4..i * 4 + 4]);
        assert_eq!(
            [pixel[0], pixel[1], pixel[2]],
            [l[0], r[1], r[2]],
            "{reconstruction:?}: pixel {i}"
        );
    }
}

#[test]
fn fxaa_sees_one_eye_at_a_time() {
    each_eye_is_resolved_alone(Reconstruction::Fxaa, SCENE);
}

#[test]
fn smaa_sees_one_eye_at_a_time() {
    each_eye_is_resolved_alone(Reconstruction::Smaa, SCENE);
}

#[test]
fn fsr1_sees_one_eye_at_a_time() {
    each_eye_is_resolved_alone(Reconstruction::Fsr1, (SCENE.0 * 2, SCENE.1 * 2));
}
