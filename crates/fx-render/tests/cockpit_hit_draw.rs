//! The cockpit hit static drawn into a small target: noise strong at the view's
//! side edges, gone before the middle, nothing without a run.
//!
//! Hand-laid noise, no disc: what is asserted is the pipeline (the repeat
//! sampler, the gradient from the vertex colours, the alpha-over blend, the
//! clip-space mapping), not the disc's own `noisematt.mip`, which
//! `crates/game/tests/cockpit_hit_ground_truth.rs` draws through a race.
//!
//! **Skips when there is no adapter.**

use crate::target::{self, Target};
use oag_core::Rng;
use oag_display::scene_store::SceneStore;
use oag_fx::cockpit_hit::{self, Node};
use oag_fx::exhaust::FlareTexture;
use oag_fx_render::cockpit_hit::Pipeline;
use oag_mesh_render::mesh_render::Velocity;

/// Four 32-texel rows make 128 bytes; 64 texels are the copy's 256-byte row.
const WIDTH: u32 = 64;
const HEIGHT: u32 = 16;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// What the target holds behind the static, per channel.
const BEHIND: u8 = 128;

fn noise() -> FlareTexture {
    let mut rng = Rng::new(7);
    let rgba = (0..cockpit_hit::TEXELS * cockpit_hit::TEXELS)
        .flat_map(|_| {
            let grey = rng.below(256) as u8;
            [grey, grey, grey, 255]
        })
        .collect();
    FlareTexture {
        width: cockpit_hit::TEXELS,
        height: cockpit_hit::TEXELS,
        rgba,
        mips: Vec::new(),
        lod_bias: 0.0,
    }
}

/// The node `steps` steps into a run, so `p = steps / 36`.
fn node_at(steps: u32) -> Node {
    let mut node = Node::default();
    let mut rng = Rng::new(3);
    node.arm();
    for _ in 0..=steps {
        node.advance(1.0 / 60.0, &mut rng);
    }
    node
}

/// A target cleared to [`BEHIND`], the static drawn over it, and its texels
/// row by row, or `None` with no adapter.
fn render(node: &Node) -> Option<Vec<[u8; 4]>> {
    let (device, queue) = target::device()?;
    let mut pipeline = Pipeline::new(&device, FORMAT, SceneStore::Computed, 1, Velocity::None);
    assert!(pipeline.sync_texture(&queue, &noise()));
    pipeline.upload(&queue, node.strips());
    let target = Target::new(&device, FORMAT, (WIDTH, HEIGHT));
    let mut encoder = device.create_command_encoder(&Default::default());
    let grey = f64::from(BEHIND) / 255.0;
    target.draw(&mut encoder, [grey; 3], 1.0, |pass| {
        pipeline.draw(pass, pipeline.drawn())
    });
    let bytes = target.read(&device, &queue, encoder);
    Some(bytes.as_chunks::<4>().0.to_vec())
}

/// How far column `x`'s red strays from the background: the mean of
/// `|texel - behind|` down its rows.
fn deviation(frame: &[[u8; 4]], x: u32) -> f32 {
    let total: u32 = (0..HEIGHT)
        .map(|y| u32::from(frame[(y * WIDTH + x) as usize][0].abs_diff(BEHIND)))
        .sum();
    total as f32 / HEIGHT as f32
}

/// Half way through a run each strip is 144 of the PSP's 480 pixels, a 0.3 share
/// of the view: noise at the edges, nothing in the middle.
#[test]
fn the_static_is_noise_at_the_edges_and_clear_in_the_middle() {
    let node = node_at(18);
    assert!((node.progress() - 0.5).abs() < 1e-3);
    let Some(frame) = render(&node) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (left, right) = (deviation(&frame, 0), deviation(&frame, WIDTH - 1));
    assert!(left > 15.0, "the left edge is not noisy: {left}");
    assert!(right > 15.0, "the right edge is not noisy: {right}");
    assert_eq!(deviation(&frame, WIDTH / 2), 0.0, "the middle is touched");
    assert_eq!(deviation(&frame, WIDTH / 2 - 8), 0.0);
    // A gradient: the noise is strongest at the screen's edge and fades inwards.
    let inward: Vec<f32> = [0, 4, 8, 12, 16].map(|x| deviation(&frame, x)).to_vec();
    assert!(
        inward.windows(2).all(|pair| pair[0] >= pair[1]) && inward[0] > 2.0 * inward[3],
        "the strip does not fade inwards: {inward:?}"
    );
}

/// The same pixels are what a run with nothing to show leaves untouched.
#[test]
fn no_run_draws_nothing() {
    let Some(frame) = render(&Node::default()) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    assert!(
        frame.iter().all(|texel| texel[..3] == [BEHIND; 3]),
        "a node that never ran drew"
    );
}
