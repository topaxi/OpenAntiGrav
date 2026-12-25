//! A split screen drawn in stereo ([`Scene::render_stereo`] with two seats): each eye is the
//! split every seat's camera offset to that eye draws, and no seat or eye keeps state another
//! reads.

use super::scene_build::test_gpu;
use super::split_blur::{AREA, pixels, rows, target};
use super::split_exposure::{Chain, scene_of};
use super::*;
use oag_display::display::{Fov, MotionBlur, Shadows};
use oag_mesh::stereo::{Eye, EyePair, Side, eyes};

/// HD's race pair at full power.
const PAIR: EyePair = EyePair {
    a: 0.12,
    b: 0.040625,
};

fn settings() -> ViewSettings<'static> {
    ViewSettings {
        fov: Fov::AUTHORED,
        cull: true,
        pvs_cull: true,
        anim_seconds: None,
        shadows: Shadows::Off,
        camera_jitter: None,
        zone_spectrum: &[],
        portal: None,
    }
}

fn two_seats() -> Race {
    let mut race = race_with_a_grid();
    assert_eq!(race.set_viewport_count(2), 2);
    for _ in 0..60 {
        race.tick(&oag_gameplay::PlayerInputs::none());
    }
    race
}

/// Draws one stereo frame of `race`'s split, `pair` apart, and reads both eyes.
fn stereo(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    scene: &Scene,
    race: &Race,
    pair: EyePair,
) -> [Vec<u8>; 2] {
    let targets = [target(device), target(device)];
    let views = targets
        .each_ref()
        .map(|target| target.create_view(&Default::default()));
    scene.render_stereo(
        views.each_ref().map(|view| Gpu {
            device,
            queue,
            view,
        }),
        race,
        AREA,
        (settings(), [(); 2].map(|()| WindowEffects::default())),
        (pair, oag_display::stereo::Layout::Anaglyph),
        |_, _, _, _| {},
    );
    targets
        .each_ref()
        .map(|target| pixels(device, queue, target))
}

/// The 2D split with every seat's camera moved to `eye`.
fn flat_eye(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    scene: &Scene,
    race: &Race,
    eye: Eye,
) -> Vec<u8> {
    let target = target(device);
    let view = target.create_view(&Default::default());
    race.view_state().set_eye(Some(eye));
    scene.render_viewports(
        Gpu {
            device,
            queue,
            view: &view,
        },
        race,
        AREA,
        settings(),
        WindowEffects::default(),
    );
    race.view_state().set_eye(None);
    pixels(device, queue, &target)
}

#[test]
fn each_eye_of_a_split_is_the_split_seen_from_that_eye() {
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let gpu = (&device, &queue);
    let race = two_seats();
    let rects = race.view_rects(AREA);
    for (chain, name) in [
        (Chain::Hd, "HD"),
        (Chain::Omega, "Omega"),
        (Chain::Wo, "2048"),
    ] {
        let drawn = stereo(gpu, &scene_of(&device, &queue, &race, chain), &race, PAIR);
        for (eye, picture) in eyes(PAIR).into_iter().zip(&drawn) {
            let flat = flat_eye(gpu, &scene_of(&device, &queue, &race, chain), &race, eye);
            assert!(
                *picture == flat,
                "{name}: the {:?} eye is not the split drawn from it",
                eye.side
            );
        }
        for (seat, &rect) in rects.iter().enumerate() {
            assert!(
                rows(&drawn[0], rect) != rows(&drawn[1], rect),
                "{name}: seat {seat}'s eyes are one picture"
            );
        }
    }
}

#[test]
fn at_zero_power_both_eyes_of_a_split_are_the_2d_split() {
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let gpu = (&device, &queue);
    let race = two_seats();
    let none = EyePair { a: 0.0, b: 0.0 };
    for (chain, name) in [
        (Chain::Hd, "HD"),
        (Chain::Omega, "Omega"),
        (Chain::Wo, "2048"),
    ] {
        let [left, right] = stereo(gpu, &scene_of(&device, &queue, &race, chain), &race, none);
        let flat = flat_eye(
            gpu,
            &scene_of(&device, &queue, &race, chain),
            &race,
            Eye {
                side: Side::Left,
                pair: none,
            },
        );
        assert!(left == flat, "{name}: the left eye is not the 2D split");
        assert!(right == flat, "{name}: the right eye is not the 2D split");
    }
}

/// Pulse's glow is owed until the HUD is drawn over each eye, so the right eye's views hold
/// lanes apart from the left's. Drop the offset in `render_slots` and the second eye's
/// prepare overwrites the first's glow.
#[test]
fn each_eye_of_a_split_holds_its_glow_in_lanes_of_its_own() {
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let race = two_seats();
    let scene = super::scene_build::glowing_scene(&device, &queue);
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
                shadows: Shadows::Original,
                ..settings()
            },
            [(); 2].map(|()| WindowEffects::default()),
        ),
        (PAIR, oag_display::stereo::Layout::Anaglyph),
        |_, _, _, _| {},
    );
    let mut lanes = scene.owed_glow_lanes();
    lanes.sort_unstable();
    assert_eq!(lanes, [0, 1, 2, 3]);
}

/// Each seat and eye has a camera history of its own: with the blur and the camera jitter on,
/// the craft moving and no depth, both eyes stay one picture. Give the right eye the left's
/// history in `motion::split_history` and the jitter phase steps twice a frame.
#[test]
fn each_eye_of_a_split_has_a_camera_history_of_its_own() {
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let mut race = two_seats();
    let scene = scene_of(&device, &queue, &race, Chain::Hd);
    let targets = [target(&device), target(&device)];
    let views = targets
        .each_ref()
        .map(|target| target.create_view(&Default::default()));
    for frame in 0..4 {
        super::stereo_eyes::step(&mut race);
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
                    camera_jitter: Some(oag_post::jitter::DEFAULT_PHASES),
                    ..settings()
                },
                [(); 2].map(|()| WindowEffects {
                    motion_blur: MotionBlur::High,
                    ..Default::default()
                }),
            ),
            (
                EyePair { a: 0.0, b: 0.0 },
                oag_display::stereo::Layout::Anaglyph,
            ),
            |_, _, _, _| {},
        );
        let [left, right] = targets
            .each_ref()
            .map(|target| pixels(&device, &queue, target));
        assert!(left == right, "frame {frame}: the eyes differ");
    }
}
