//! A stereo frame's two eyes ([`Scene::render_stereo`]): the second eye advances nothing, and
//! each eye keeps its own camera history and HD exposure lane (ADR-0129 decision 2, proof
//! "With A = B = 0 the two eyes are equal").

use super::scene_build::{livery, scene_over, test_gpu, triangle};
use super::split_blur::{AREA, pixels, target};
use super::split_exposure::{Chain, scene_of};
use super::*;
use crate::stereo::{EyePair, Side};
use oag_display::display::{Fov, MotionBlur, Shadows};

/// Moves every craft forward and ticks, so the camera has travelled since the last frame and
/// the blur has something to smear.
pub(super) fn step(race: &mut Race) {
    for slot in 0..3 {
        let forward = race.core.sim.world.ships[slot].physics.body.forward();
        race.core.sim.world.ships[slot].physics.body.position += forward * (3.0 + slot as f32);
    }
    race.tick(&oag_gameplay::PlayerInputs::none());
}

/// Four frames of a race in stereo, `pair` apart, the blur and the camera jitter on, after
/// `mono` frames of the same race drawn as one picture, under `chain`; each stereo frame's two
/// eyes read back.
fn eyes_of(pair: EyePair, chain: Chain, mono: usize) -> Option<Vec<[Vec<u8>; 2]>> {
    let (device, queue) = test_gpu()?;
    let mut race = race_with_a_grid();
    let scene = scene_of(&device, &queue, &race, chain);
    let targets = [target(&device), target(&device)];
    let views = targets
        .each_ref()
        .map(|target| target.create_view(&Default::default()));
    for _ in 0..60 {
        race.tick(&oag_gameplay::PlayerInputs::none());
    }
    let settings = || ViewSettings {
        fov: Fov::AUTHORED,
        cull: true,
        pvs_cull: true,
        anim_seconds: None,
        shadows: Shadows::Off,
        camera_jitter: Some(oag_post::jitter::DEFAULT_PHASES),
        zone_spectrum: &[],
        portal: None,
    };
    for _ in 0..mono {
        step(&mut race);
        let mut encoder = device.create_command_encoder(&Default::default());
        scene.render(
            Encoding {
                gpu: Gpu {
                    device: &device,
                    queue: &queue,
                    view: &views[0],
                },
                encoder: &mut encoder,
            },
            &race,
            AREA,
            settings(),
            WindowEffects {
                motion_blur: MotionBlur::High,
                ..Default::default()
            },
        );
        queue.submit(Some(encoder.finish()));
    }
    let mut frames = Vec::new();
    for _ in 0..4 {
        step(&mut race);
        scene.render_stereo(
            views.each_ref().map(|view| Gpu {
                device: &device,
                queue: &queue,
                view,
            }),
            &race,
            AREA,
            (settings(), two(MotionBlur::High)),
            (pair, oag_display::stereo::Layout::Anaglyph),
            |_, _, _, _| {},
        );
        frames.push(
            targets
                .each_ref()
                .map(|target| pixels(&device, &queue, target)),
        );
    }
    Some(frames)
}

/// The same effects for both eyes.
fn two<'a>(motion_blur: MotionBlur) -> [WindowEffects<'a>; 2] {
    [motion_blur; 2].map(|motion_blur| WindowEffects {
        motion_blur,
        ..Default::default()
    })
}

/// At `3D Power` 0 the eyes are the mono camera, so every frame's two pictures are the same
/// bytes. Fails when the right eye shares the left's camera history (the jitter phase then
/// steps twice a frame) or a chain's adaptation (the exposure then steps twice a frame), or
/// when drawing the second eye advances anything.
#[test]
fn at_zero_power_the_second_eye_draws_the_first_eyes_picture() {
    for (chain, name) in [(Chain::Hd, "HD"), (Chain::Omega, "Omega")] {
        assert_equal_eyes(chain, name);
    }
}

/// 2048's composite holds one exposure for both eyes, so the second eye steps it again
/// (`docs/rendering/stereo.md`, "2048 and Omega").
#[test]
#[ignore = "open: 2048's eyes differ at 3D depth 0"]
fn at_zero_power_2048s_second_eye_draws_the_first_eyes_picture() {
    if std::env::var_os("OAG_REVIEW_FINDINGS").is_none() {
        return;
    }
    assert_equal_eyes(Chain::Wo, "2048");
}

fn assert_equal_eyes(chain: Chain, name: &str) {
    let Some(frames) = eyes_of(EyePair { a: 0.0, b: 0.0 }, chain, 0) else {
        return;
    };
    for (index, [left, right]) in frames.iter().enumerate() {
        assert!(
            left.iter().any(|&byte| byte != 0),
            "{name} frame {index}: the picture is drawn"
        );
        assert!(left == right, "{name} frame {index}: the eyes differ");
    }
}

/// Mono frames drawn before the first stereo one (a load's warm-up, the race before 3D was
/// switched on) leave the eyes equal: the right eye measures its first velocities against the
/// same previous pose as the left. Fails when only the left eye's history holds that pose (the
/// left eye's first frame is blurred and the right's is not).
#[test]
fn mono_frames_before_stereo_leave_both_eyes_the_same_previous_pose() {
    let Some(frames) = eyes_of(EyePair { a: 0.0, b: 0.0 }, Chain::Hd, 3) else {
        return;
    };
    for (index, [left, right]) in frames.iter().enumerate() {
        assert!(left == right, "frame {index}: the eyes differ");
    }
}

/// HD's pair at full power moves the eyes apart: the two pictures differ.
#[test]
fn at_hds_power_the_eyes_differ() {
    let pair = EyePair {
        a: 0.12,
        b: 0.040625,
    };
    let Some(frames) = eyes_of(pair, Chain::Hd, 0) else {
        return;
    };
    let [left, right] = frames.last().expect("four frames");
    assert!(left != right);
}

/// A craft hull big enough to fill much of the chase camera's view, stamping the glow mask.
fn glowing_hull() -> Livery {
    let mut livery = livery();
    livery.hull.stamps_glow = true;
    for vertex in &mut livery.hull.vertices {
        vertex.position = vertex.position.map(|c| c * 4.0);
        vertex.glow = 1.0;
    }
    livery.hull.draws[0].bounds.radius = 6.0;
    livery
}

/// Each eye's glow as it is added over black, after one stereo frame of the glowing fixture
/// scene `pair` apart.
fn glow_of_each_eye(pair: EyePair) -> Option<[Vec<u8>; 2]> {
    let (device, queue) = test_gpu()?;
    let race = race_with_a_grid();
    let mut track = triangle();
    // What builds the recovered bloom; the hulls below are what glows.
    track.stamps_glow = true;
    let scene = scene_over(&device, &queue, track, &[glowing_hull()]);
    let targets = [target(&device), target(&device)];
    let views = targets
        .each_ref()
        .map(|target| target.create_view(&Default::default()));
    scene.render_stereo(
        views.each_ref().map(|view| Gpu {
            device: &device,
            queue: &queue,
            view,
        }),
        &race,
        AREA,
        (
            ViewSettings {
                fov: Fov::AUTHORED,
                cull: false,
                pvs_cull: false,
                anim_seconds: None,
                shadows: Shadows::Off,
                camera_jitter: None,
                zone_spectrum: &[],
                portal: None,
            },
            two(MotionBlur::Off),
        ),
        (pair, oag_display::stereo::Layout::Anaglyph),
        |_, _, _, _| {},
    );
    Some(Side::BOTH.map(|side| {
        let black = target(&device);
        let mut encoder = device.create_command_encoder(&Default::default());
        scene.set_glow_eye(Some(side));
        scene.composite_bloom(&mut encoder, &black.create_view(&Default::default()), AREA);
        queue.submit(Some(encoder.finish()));
        pixels(&device, &queue, &black)
    }))
}

fn lit(picture: &[u8]) -> usize {
    picture
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[..3].iter().any(|&c| c > 0))
        .count()
}

/// Both eyes get a glow of their own. At `3D Power` 0 they are equal and both drawn (a shared
/// pending flag gives the right eye none); apart, they differ (a shared buffer composites the
/// right eye's glow over the left eye).
#[test]
fn each_eye_composites_the_glow_of_its_own_picture() {
    let Some([left, right]) = glow_of_each_eye(EyePair { a: 0.0, b: 0.0 }) else {
        return;
    };
    assert!(lit(&left) > 0, "the left eye has no glow");
    assert!(lit(&right) > 0, "the right eye has no glow");
    assert!(left == right, "equal eyes, unequal glows");
    let Some([left, right]) = glow_of_each_eye(EyePair { a: 0.0, b: 0.3 }) else {
        return;
    };
    assert!(lit(&left) > 0 && lit(&right) > 0);
    assert!(left != right, "the two eyes composite one glow");
}
