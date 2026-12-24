//! The sun flare's pass over a resolved scene: it adds light around the sun's pixel where the
//! scene's depth is open there, and nothing where something stands in front of the sun.
//!
//! Dropping the pass, the atlas bind or the occlusion samples turns this red: the first case
//! finds no added light, the second finds some. The atlas is a flat opaque white, so the test
//! reads the draw's geometry and occlusion, not the authored texels.
//!
//! **Skips when there is no adapter.**

use crate::target::{self, Target};
use oag_core::math::{Vec3, camera};
use oag_display::scene_store::SceneStore;
use oag_fx::lens_flare::{Atlas, Placement, Random};
use oag_fx_render::lens_flare::Pipeline;

/// 64 RGBA8 texels are one 256-byte row, the copy's alignment.
const SIZE: u32 = 64;

/// The red channel of every texel after a flare over black, once per sun in `suns`, each drawn
/// and submitted on its own as a split's views are. `depth` is the value the scene's depth
/// holds everywhere (1.0 is the sky, 0.0 something against the camera); `fresh_pipeline` builds
/// a new pipeline for every sun instead of reusing the one.
fn flares_over_black(
    depth: f32,
    tint: f32,
    suns: &[Vec3],
    fresh_pipeline: bool,
) -> Option<Vec<Vec<u8>>> {
    let (device, queue) = target::device()?;
    let atlas = Atlas {
        width: 2,
        height: 2,
        levels: vec![vec![255; 16]],
    };
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let build = || {
        Pipeline::new(&device, &queue, format, SceneStore::Computed, false, &atlas)
            .expect("a 2x2 atlas builds")
    };
    let mut pipeline = build();
    // One target for every draw: a reused pipeline keeps its bind group while the depth view
    // is the same, which is the case a stale uniform would show in.
    let target = Target::new(&device, format, (SIZE, SIZE));
    let mut out = Vec::new();
    for sun in suns {
        if fresh_pipeline {
            pipeline = build();
        }
        let mut encoder = device.create_command_encoder(&Default::default());
        // The scene's own passes: black colour, depth everywhere at `depth`.
        target.draw(&mut encoder, [0.0; 3], depth, |_| ());
        // A camera looking down -Z at a sun 20 degrees off axis: in the cone, on screen.
        let view = camera::look_at(Vec3::ZERO, Vec3::NEG_Z, Vec3::Y);
        let projection = camera::perspective(60f32.to_radians(), 1.0, 0.1, 100.0);
        let placement = Placement::new(
            sun.normalize().into(),
            [tint; 3],
            view,
            projection,
            [0.0, 0.0, SIZE as f32, SIZE as f32],
            1.0,
            Random::FLAGGED,
        )
        .expect("the sun is in view");
        pipeline.encode(
            &device,
            &queue,
            &mut encoder,
            &target.colour_view,
            &target.depth_view,
            &placement,
        );
        let bytes = target.read(&device, &queue, encoder);
        out.push(bytes.chunks(4).map(|texel| texel[0]).collect());
    }
    Some(out)
}

const OPEN_SUN: Vec3 = Vec3::new(-0.3, 0.2, -1.0);

#[test]
fn an_open_sun_adds_light_and_a_covered_one_adds_none() {
    let Some(open) = flares_over_black(1.0, 1.0, &[OPEN_SUN], false) else {
        eprintln!("no adapter: skipped");
        return;
    };
    let lit = open[0].iter().filter(|&&r| r > 0).count();
    assert!(lit > SIZE as usize * SIZE as usize / 2, "{lit} lit texels");
    let covered = flares_over_black(0.0, 1.0, &[OPEN_SUN], false)
        .expect("the adapter was there a moment ago");
    assert!(
        covered[0].iter().all(|&r| r == 0),
        "light added over a covered sun"
    );
}

/// The uniform buffer is kept between draws, so a second draw must overwrite the first's
/// rings: each frame of one pipeline equals the same sun drawn by a pipeline of its own.
#[test]
fn a_reused_pipeline_draws_each_sun_as_a_fresh_one_does() {
    let suns = [
        OPEN_SUN,
        Vec3::new(0.4, -0.1, -1.0),
        Vec3::new(-0.3, 0.2, -1.0),
    ];
    let Some(reused) = flares_over_black(1.0, 0.1, &suns, false) else {
        eprintln!("no adapter: skipped");
        return;
    };
    let fresh =
        flares_over_black(1.0, 0.1, &suns, true).expect("the adapter was there a moment ago");
    assert_ne!(fresh[0], fresh[1], "the two suns must draw differently");
    assert_eq!(reused, fresh);
}
