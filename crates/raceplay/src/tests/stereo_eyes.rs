//! A stereo frame's two eyes ([`Scene::render_stereo`]): the second eye advances nothing, and
//! each eye keeps its own camera history and HD exposure lane (ADR-0129 decision 2, proof
//! "With A = B = 0 the two eyes are equal").

use super::scene_build::test_gpu;
use super::split_blur::{AREA, pixels, target};
use super::split_exposure::{Chain, scene_of};
use super::*;
use crate::stereo::EyePair;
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

/// Four frames of an HD race in stereo, `pair` apart, the blur and the camera jitter on; each
/// frame's two eyes read back.
fn eyes_of(pair: EyePair) -> Option<Vec<[Vec<u8>; 2]>> {
    let (device, queue) = test_gpu()?;
    let mut race = race_with_a_grid();
    let scene = scene_of(&device, &queue, &race, Chain::Hd);
    let targets = [target(&device), target(&device)];
    let views = targets
        .each_ref()
        .map(|target| target.create_view(&Default::default()));
    for _ in 0..60 {
        race.tick(&oag_gameplay::PlayerInputs::none());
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
            (
                ViewSettings {
                    fov: Fov::AUTHORED,
                    cull: true,
                    pvs_cull: true,
                    anim_seconds: None,
                    shadows: Shadows::Off,
                    camera_jitter: Some(oag_post::jitter::DEFAULT_PHASES),
                    zone_spectrum: &[],
                    portal: None,
                },
                WindowEffects {
                    motion_blur: MotionBlur::High,
                    ..Default::default()
                },
            ),
            (pair, oag_display::stereo::Layout::Anaglyph),
            |_, _, _| {},
        );
        frames.push(
            targets
                .each_ref()
                .map(|target| pixels(&device, &queue, target)),
        );
    }
    Some(frames)
}

/// At `3D Power` 0 the eyes are the mono camera, so every frame's two pictures are the same
/// bytes. Fails when the right eye shares the left's camera history (the jitter phase then
/// steps twice a frame) or HD's adaptation lane (the exposure then steps twice a frame), or when
/// drawing the second eye advances anything.
#[test]
fn at_zero_power_the_second_eye_draws_the_first_eyes_picture() {
    let Some(frames) = eyes_of(EyePair { a: 0.0, b: 0.0 }) else {
        return;
    };
    for (index, [left, right]) in frames.iter().enumerate() {
        assert!(
            left.iter().any(|&byte| byte != 0),
            "frame {index}: the picture is drawn"
        );
        assert!(left == right, "frame {index}: the eyes differ");
    }
}

/// HD's pair at full power moves the eyes apart: the two pictures differ.
#[test]
fn at_hds_power_the_eyes_differ() {
    let Some(frames) = eyes_of(EyePair {
        a: 0.12,
        b: 0.040625,
    }) else {
        return;
    };
    let [left, right] = frames.last().expect("four frames");
    assert!(left != right);
}
