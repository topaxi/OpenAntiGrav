//! A stereo frame resolves each eye alone and only then lays them together: with FXAA, SMAA and
//! FSR 1 each on, the anaglyph is the mix of the left eye resolved by itself and the right eye's.
//! A filter run on the laid picture would detect edges on a luma that mixes both.

use super::test_gpu::{self, device};
use super::*;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SCENE: (u32, u32) = (64, 32);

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

/// Draws a `SCENE`-sized picture into the scene target `view`, through the blit.
fn draw_picture(
    framebuffer: &Framebuffer,
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    view: &wgpu::TextureView,
    pixels: &[u8],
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
        pixels,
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
    gpu: (&wgpu::Device, &wgpu::Queue),
    encoder: wgpu::CommandEncoder,
) -> Vec<u8> {
    test_gpu::read_back(gpu, encoder, framebuffer.output_texture())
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
    draw_picture(&framebuffer, gpu, framebuffer.view(), &pattern(right));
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
    read_output(&framebuffer, (device, queue), encoder)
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
    draw_picture(&framebuffer, gpu, framebuffer.view(), &pattern(false));
    let right_view = framebuffer.right_eye_view(&device).expect("the right eye");
    draw_picture(&framebuffer, gpu, &right_view, &pattern(true));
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
    let laid = read_output(&framebuffer, (&device, &queue), encoder);

    for (i, pixel) in laid.as_chunks::<4>().0.iter().enumerate() {
        // Both pictures are grey, so each channel of the mix is a weighting of the two greys.
        let (l, r) = (linear(left[i * 4]), linear(right[i * 4]));
        for (channel, weight) in MIXED_GREY.iter().enumerate() {
            let expected = encoded(weight * l + (1.0 - weight) * r);
            assert!(
                pixel[channel].abs_diff(expected) <= 1,
                "{reconstruction:?}: pixel {i} channel {channel}: {} for {expected}",
                pixel[channel]
            );
        }
    }
}

/// How much of each channel of the anaglyph the left eye's grey is: the sums of Dubois' left
/// rows.
const MIXED_GREY: [f32; 3] = [1.132_965, -0.093_666, -0.041_282];

fn linear(byte: u8) -> f32 {
    let v = f32::from(byte) / 255.0;
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn encoded(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let v = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (v * 255.0).round() as u8
}

/// What the two eyes see of an anaglyph pixel through ideal filters, red left and cyan right.
fn through_the_glasses(rgb: [u8; 3]) -> (f32, f32) {
    let [r, g, b] = rgb.map(linear);
    (0.2126 * r, 0.7152 * g + 0.0722 * b)
}

/// A saturated colour reaches both eyes through the glasses, where a channel split gives one of
/// them nothing, and a grey stays grey (`docs/rendering/stereo.md`, "Outputs").
#[test]
fn a_saturated_colour_is_not_left_to_one_eye() {
    let Some((device, queue)) = device() else {
        return;
    };
    // The anaglyph of one colour shown to both eyes.
    let anaglyph_of = |colour: [u8; 3]| {
        let gpu = (&device, &queue);
        let [r, g, b] = colour;
        let pixels = [r, g, b, 255].repeat((SCENE.0 * SCENE.1) as usize);
        let mut framebuffer = Framebuffer::new(&device, FORMAT, SCENE).expect("a framebuffer");
        framebuffer.resize_output(&device, SCENE);
        draw_picture(&framebuffer, gpu, framebuffer.view(), &pixels);
        let right = framebuffer.right_eye_view(&device).expect("the right eye");
        draw_picture(&framebuffer, gpu, &right, &pixels);
        let mut encoder = device.create_command_encoder(&Default::default());
        let rect = (0.0, 0.0, SCENE.0 as f32, SCENE.1 as f32);
        framebuffer.resolve_eyes(
            &device,
            &queue,
            &mut encoder,
            rect,
            &presentation(Reconstruction::Off),
        );
        framebuffer.lay_anaglyph(&device, &mut encoder, false);
        let laid = read_output(&framebuffer, gpu, encoder);
        [laid[0], laid[1], laid[2]]
    };
    for (name, colour, expected) in [
        ("red", [255, 0, 0], [172, 157, 0]),
        ("green", [0, 255, 0], [172, 217, 0]),
        ("blue", [0, 0, 255], [116, 0, 255]),
        ("yellow", [255, 255, 0], [234, 255, 0]),
        ("cyan", [0, 255, 255], [202, 212, 255]),
        ("magenta", [255, 0, 255], [202, 150, 255]),
        ("white", [255, 255, 255], [255, 255, 255]),
        ("grey", [128, 128, 128], [128, 128, 128]),
    ] {
        let mixed = anaglyph_of(colour);
        for channel in 0..3 {
            assert!(
                mixed[channel].abs_diff(expected[channel]) <= 1,
                "{name}: {mixed:?}, not {expected:?}"
            );
        }
        // The split kept each channel, so the two eyes saw the colour's own two parts.
        let (before, after) = (through_the_glasses(colour), through_the_glasses(mixed));
        println!(
            "{name}: left {:.3} -> {:.3}, right {:.3} -> {:.3}",
            before.0, after.0, before.1, after.1
        );
        if before.0 == 0.0 || before.1 == 0.0 {
            assert!(after.0 > 0.02 && after.1 > 0.02, "{name}: {after:?}");
        }
    }
}

/// With the eyes swapped the second eye's picture is mixed as the left one.
#[test]
fn swapped_eyes_trade_places_in_the_anaglyph() {
    let Some((device, queue)) = device() else {
        return;
    };
    let gpu = (&device, &queue);
    let laid = |first: [u8; 3], second: [u8; 3], swapped: bool| {
        let solid = |[r, g, b]: [u8; 3]| [r, g, b, 255].repeat((SCENE.0 * SCENE.1) as usize);
        let mut framebuffer = Framebuffer::new(&device, FORMAT, SCENE).expect("a framebuffer");
        framebuffer.resize_output(&device, SCENE);
        draw_picture(&framebuffer, gpu, framebuffer.view(), &solid(first));
        let right = framebuffer.right_eye_view(&device).expect("the right eye");
        draw_picture(&framebuffer, gpu, &right, &solid(second));
        let mut encoder = device.create_command_encoder(&Default::default());
        let rect = (0.0, 0.0, SCENE.0 as f32, SCENE.1 as f32);
        framebuffer.resolve_eyes(
            &device,
            &queue,
            &mut encoder,
            rect,
            &presentation(Reconstruction::Off),
        );
        framebuffer.lay_anaglyph(&device, &mut encoder, swapped);
        read_output(&framebuffer, gpu, encoder)
    };
    let (red, teal) = ([200, 40, 30], [20, 150, 170]);
    let swapped = laid(red, teal, true);
    assert_eq!(swapped, laid(teal, red, false));
    assert_ne!(
        swapped,
        laid(red, teal, false),
        "the order made no difference"
    );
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
