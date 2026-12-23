//! A ring through the whole chain on a real device, against the two programs' arithmetic.

use super::super::{Chain, Exposure, Params, View, law};
use super::*;
use crate::split_fixture::{SIZE, device, frame, paint, read_red};
use oag_core::math::camera;

const NEAR: f32 = 1.0;
const FAR: f32 = 100.0;
/// How far ahead of the eye the ring is.
const AHEAD: f32 = 10.0;

/// No bloom, and an exposure that stands still.
const PARAMS: Params = Params {
    exposure_scale: 0.4,
    exposure_max: 12.0,
    exposure_speed: 0.1,
    bloom_factor: 0.0,
    bloom_gate: 10.0,
    exposure: Exposure::Held(1.0),
};

/// `1 - z / w` at the ring, of a depth from -1 to 1.
fn nearness() -> f32 {
    2.0 - 2.0 * FAR / (FAR - NEAR) * (1.0 - NEAR / AHEAD)
}

/// A ring dead ahead whose middle band spans 3 to 5 units, its second sample pushed inward by
/// `push` of the view's width.
fn ring(push: f32, depth_bias: f32) -> Ring {
    Ring {
        centre: [0.0, 0.0, -AHEAD],
        depth_bias,
        radii: [0.0, 3.0, 5.0, 8.0],
        colour: [0.8; 3],
        alpha: 0.5,
        dist: [0.0, push / nearness()],
        ..Ring::default()
    }
}

/// A bright stripe right of the centre, dark elsewhere.
fn stripe(x: u32, _y: u32) -> f32 {
    if (32..40).contains(&x) { 0.5 } else { 0.25 }
}

struct Bench {
    device: wgpu::Device,
    queue: wgpu::Queue,
    chain: Chain,
    depth: Target,
}

impl Bench {
    fn new() -> Option<Self> {
        let (device, queue) = device()?;
        let chain = Chain::new(&device, FORMAT, SIZE, PARAMS).expect("pipelines build");
        chain.attach_rings(&device, true, false);
        paint(&queue, chain.scene_texture(), stripe);
        let depth = Target::new(&device, "depth", wgpu::TextureFormat::R32Float, SIZE);
        Some(Self {
            device,
            queue,
            chain,
            depth,
        })
    }

    /// Runs the chain over `views` with `rings` in each, over a scene at `depth`.
    fn draw(&self, rings: &[Ring], depth: f32, views: &[(u32, u32, u32, u32)]) -> Vec<u8> {
        let texels = vec![depth; (SIZE.0 * SIZE.1) as usize];
        self.queue.write_texture(
            self.depth.texture.as_image_copy(),
            bytemuck::cast_slice(&texels),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIZE.0 * 4),
                rows_per_image: None,
            },
            self.depth.texture.size(),
        );
        let output = frame(&self.device);
        let target = output.create_view(&Default::default());
        for (seat, &rect) in views.iter().enumerate() {
            let aspect = rect.2 as f32 / rect.3 as f32;
            self.chain.set_rings(Some(Rings {
                rings: rings.to_vec(),
                projection: camera::perspective(std::f32::consts::FRAC_PI_2, aspect, NEAR, FAR),
                depth: self.depth.view.clone(),
            }));
            let mut encoder = self.device.create_command_encoder(&Default::default());
            self.chain.run_view(
                &self.device,
                &self.queue,
                &mut encoder,
                &target,
                View {
                    seat,
                    right: false,
                    reach: (1.0, 1.0),
                    rect,
                    first: seat == 0,
                },
            );
            self.queue.submit([encoder.finish()]);
        }
        read_red(&self.device, &self.queue, &output)
    }
}

const WHOLE: [(u32, u32, u32, u32); 1] = [(0, 0, SIZE.0, SIZE.1)];

fn at(red: &[u8], x: u32, y: u32) -> i32 {
    i32::from(red[(y * SIZE.0 + x) as usize])
}

/// What the composite makes of a red, green and blue of `main`.
fn composed(main: f32) -> i32 {
    (law::composite([main; 3], [0.0; 3], 1.0, 0.0)[0] * 255.0).round() as i32
}

/// Four units right of the centre is pixel 44.8, on the dark; 8.8 pixels inward is the stripe.
const MIDDLE: (u32, u32) = (44, 33);
const PUSH: f32 = 8.8 / 64.0;

#[test]
fn a_ring_lays_the_scene_from_further_in_over_itself() {
    let Some(bench) = Bench::new() else { return };
    let plain = bench.draw(&[], 1.0, &WHOLE);
    assert_eq!(at(&plain, MIDDLE.0, MIDDLE.1), composed(0.25));
    let drawn = bench.draw(&[ring(PUSH, 0.0)], 1.0, &WHOLE);
    // (the scene here + the scene 8.8 pixels in) * colour * alpha, over what the alpha leaves.
    let want = composed((0.25 + 0.5) * 0.8 * 0.5 + 0.25 * 0.5);
    let got = at(&drawn, MIDDLE.0, MIDDLE.1);
    assert!(
        (got - want).abs() <= 2,
        "drew {got}, the program says {want}"
    );
    // Left of the centre the same push reads the dark on the other side of the stripe.
    let want = composed((0.25 + 0.25) * 0.8 * 0.5 + 0.25 * 0.5);
    let got = at(&drawn, SIZE.0 - 1 - MIDDLE.0, MIDDLE.1);
    assert!(
        (got - want).abs() <= 2,
        "drew {got}, the program says {want}"
    );
    // Outside the outermost circle, and on the next frame, the picture is the plain one.
    assert_eq!(at(&drawn, 62, MIDDLE.1), at(&plain, 62, MIDDLE.1));
    assert_eq!(bench.draw(&[], 1.0, &WHOLE), plain);
}

/// The stored depth runs 0 to 1 and the ring's -1 to 1, so a ring with no bias shows over a scene
/// whose depth is past `1 - nearness`, and a bias of `-1` brings it nearer by that much again.
#[test]
fn a_ring_shows_where_the_scene_is_past_its_biased_depth() {
    let Some(bench) = Bench::new() else { return };
    let plain = bench.draw(&[], 1.0, &WHOLE);
    let edge = 1.0 - nearness();
    for (bias, depth, shown) in [
        (0.0, edge + 0.01, true),
        (0.0, edge - 0.01, false),
        (-1.0, edge - 0.01, true),
        (-1.0, edge - nearness() - 0.01, false),
        (0.6, edge + 0.01, false),
        (0.6, edge + 0.6 * nearness() + 0.01, true),
    ] {
        let drawn = bench.draw(&[ring(PUSH, bias)], depth, &WHOLE);
        assert_eq!(drawn != plain, shown, "bias {bias}, scene at {depth}");
    }
}

/// Two views one above the other, each with its ring at its own centre and reading its own rows.
#[test]
fn each_view_of_a_split_draws_its_own_ring() {
    let Some(bench) = Bench::new() else { return };
    let half = SIZE.1 / 2;
    let views = [(0, 0, SIZE.0, half), (0, half, SIZE.0, half)];
    let drawn = bench.draw(&[ring(PUSH, 0.0)], 1.0, &views);
    let plain = bench.draw(&[], 1.0, &views);
    // Half as high, so a unit is half as wide: the middle band runs from 1.5 to 2.5 of 16 units.
    let (x, y) = (38, half / 2);
    assert_ne!(at(&drawn, x, y), at(&plain, x, y));
    assert_ne!(at(&drawn, x, y + half), at(&plain, x, y + half));
    assert_eq!(at(&drawn, x, y), at(&drawn, x, y + half));
    assert_eq!(
        at(&drawn, x, half),
        at(&plain, x, half),
        "nothing at the cut"
    );
}
