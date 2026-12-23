//! A ring through the pass on a real device, against HD's two programs' arithmetic.

use super::*;
use crate::split_fixture::{SIZE, device, paint, read_red};
use oag_core::math::camera;

const NEAR: f32 = 1.0;
const FAR: f32 = 100.0;
/// How far ahead of the eye the ring is.
const AHEAD: f32 = 10.0;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// `1 - z / w` at the ring, of a depth from -1 to 1.
fn nearness() -> f32 {
    2.0 - 2.0 * FAR / (FAR - NEAR) * (1.0 - NEAR / AHEAD)
}

/// A ring dead ahead whose middle band spans 3 to 5 units, both samples from the same place.
fn ring(colour: f32, alpha: f32) -> Ring {
    Ring {
        centre: [0.0, 0.0, -AHEAD],
        radii: [0.0, 3.0, 5.0, 8.0],
        colour: [colour; 3],
        alpha,
        ..Ring::default()
    }
}

/// The red of the target after `rings` drew over a flat scene of `main` at `depth`, over
/// `rect` of it, with `projected` the shape the projection is built for.
fn drawn(
    main: f32,
    depth: f32,
    rings: &[Ring],
    rect: (u32, u32, u32, u32),
    projected: f32,
) -> Option<Vec<u8>> {
    drawn_over(|_| main, depth, rings, rect, projected)
}

/// [`drawn`] over a scene whose level goes by the column.
fn drawn_over(
    main: impl Fn(u32) -> f32,
    depth: f32,
    rings: &[Ring],
    rect: (u32, u32, u32, u32),
    projected: f32,
) -> Option<Vec<u8>> {
    let (device, queue) = device()?;
    let texture = |label, format, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: SIZE.0,
                height: SIZE.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    let scene = texture(
        "scene",
        FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
    );
    paint(&queue, &scene, |x, _| main(x));
    let depths = texture(
        "depth",
        wgpu::TextureFormat::R32Float,
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    );
    queue.write_texture(
        depths.as_image_copy(),
        bytemuck::cast_slice(&vec![depth; (SIZE.0 * SIZE.1) as usize]),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(SIZE.0 * 4),
            rows_per_image: None,
        },
        depths.size(),
    );
    let mut pass = Pass::new(&device, FORMAT, false);
    let mut encoder = device.create_command_encoder(&Default::default());
    pass.draw(
        &device,
        &queue,
        &mut encoder,
        (&scene, &scene.create_view(&Default::default())),
        rect,
        &Rings {
            rings: rings.to_vec(),
            projection: camera::perspective(std::f32::consts::FRAC_PI_2, projected, NEAR, FAR),
            depth: depths.create_view(&Default::default()),
        },
    );
    queue.submit([encoder.finish()]);
    Some(read_red(&device, &queue, &scene))
}

const WHOLE: (u32, u32, u32, u32) = (0, 0, SIZE.0, SIZE.1);
/// Four units right of the centre, in the middle band.
const MIDDLE: (u32, u32) = (44, 33);

fn at(red: &[u8], x: u32, y: u32) -> i32 {
    i32::from(red[(y * SIZE.0 + x) as usize])
}

fn level(value: f32) -> i32 {
    (value * 255.0).round() as i32
}

#[test]
fn a_ring_blends_its_clamped_samples_over_the_scene_by_its_alpha() {
    let Some(red) = drawn(0.6, 1.0, &[ring(1.0, 0.5)], WHOLE, 1.0) else {
        return;
    };
    // Two samples of 0.6 clamp at 1 before the alpha: 0.5 + 0.5 * 0.6, where 2048's
    // premultiplied form would give 0.6 * 2 * 0.5 + 0.5 * 0.6.
    let want = level(0.5 + 0.5 * 0.6);
    let got = at(&red, MIDDLE.0, MIDDLE.1);
    assert!((got - want).abs() <= 1, "drew {got}, want {want}");
    assert_eq!(at(&red, 62, MIDDLE.1), level(0.6), "outside the ring");
}

#[test]
fn a_ring_behind_its_scene_is_hidden_and_an_empty_list_draws_nothing() {
    let edge = 1.0 - nearness();
    let Some(hidden) = drawn(0.3, edge - 0.01, &[ring(1.0, 0.5)], WHOLE, 1.0) else {
        return;
    };
    assert!(hidden.iter().all(|&red| i32::from(red) == level(0.3)));
    let empty = drawn(0.3, 1.0, &[], WHOLE, 1.0).expect("a device");
    assert_eq!(empty, hidden);
}

/// A rectangle half as wide as its picture, as a packed stereo eye's: a sample pushed by a
/// share of the picture's width is taken from that share of the rectangle, not twice as far.
#[test]
fn a_packed_eye_pushes_its_samples_by_the_picture_s_shape() {
    const PUSH: f32 = 0.25;
    let mut pushed = ring(1.0, 1.0);
    pushed.dist = [PUSH / nearness(); 2];
    let half = (0, 0, SIZE.0 / 2, SIZE.1);
    // Pixel 22 of the 32 columns samples at 0.45 of the view with the push, at 0.2 with twice it.
    let stripe = |x: u32| if (12..18).contains(&x) { 0.45 } else { 0.1 };
    let Some(red) = drawn_over(stripe, 1.0, &[pushed], half, 1.0) else {
        return;
    };
    let got = at(&red, 22, SIZE.1 / 2);
    assert!((got - level(0.9)).abs() <= 3, "drew {got}");
}
