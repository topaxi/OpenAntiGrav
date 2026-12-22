//! BLOOM changed in the middle of a race ([`Scene::set_bloom`]) draws what a scene that had the
//! new value from its first frame draws: nothing built against the old targets stays behind,
//! and the exposure carries on.

use super::scene_build::{scene_over, test_gpu, triangle};
use super::split_blur::{AREA, hull_scene, pixels, target};
use super::stereo_eyes::glowing_hull;
use super::*;
use oag_display::display::{BloomLevel, Fov, MotionBlur, Msaa, Shadows};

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

#[derive(Clone, Copy, Debug)]
enum Chain {
    Hd,
    Omega,
    Wo,
}

fn build(device: &wgpu::Device, queue: &wgpu::Queue, race: &Race, chain: Chain) -> Scene {
    let hd = oag_post::hd_bloom::Params {
        alpha_contribution: 1.0,
        frame_contribution: 1.0,
        frame_exponent: 1.0,
        horizontal_size: 1.0,
        vertical_size: 1.0,
        adaption_rate: 0.02,
        adaption_boost: 1.0,
        tone_adaption_boost: 1.0,
        tone_darkening_clamp: 1.0,
        tone_maximum_brightness: 1.0,
        feedback: 0.0,
        final_half_texel: false,
        eight_bit: false,
        adapt_srgb: false,
        zoom: None,
        store: oag_display::scene_store::SceneStore::Computed,
    };
    let omega = oag_post::omega_tonemap::Params {
        luminance_a: 0.18,
        luminance_b: 0.05,
        exposure_minimum: 0.25,
        exposure_maximum: 4.0,
        exposure_response: 3.0,
        exposure_time: 4.0,
        source_end_a: 2.0,
        source_end_b: 0.5,
        start_angle: 10.0,
        end_angle: -20.0,
        composite: oag_post::omega_tonemap::Composite {
            bloom: Some(oag_post::omega_tonemap::Bloom {
                threshold: 0.02,
                offset: 0.1,
                scale: 1.0,
                power: 1.0,
                alpha_scale: 0.0,
                blend_factors: [2.0; 4],
            }),
            ..oag_post::omega_tonemap::Composite::NONE
        },
        store: oag_display::scene_store::SceneStore::Computed,
    };
    let wo = oag_post::wo_composite::Params {
        exposure_scale: 0.4,
        exposure_max: 12.0,
        exposure_speed: 0.02,
        bloom_factor: 1.0,
        bloom_gate: 0.05,
        exposure: oag_post::wo_composite::Exposure::Adapting,
    };
    let (hd, omega, wo) = match chain {
        Chain::Hd => (Some(hd), None, None),
        Chain::Omega => (None, Some(omega), None),
        Chain::Wo => (None, None, Some(wo)),
    };
    hull_scene(device, queue, race, Msaa::Off, hd, omega, wo)
}

fn draw(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    scene: &Scene,
    race: &Race,
    target: &wgpu::Texture,
) -> Vec<u8> {
    scene.render_viewports(
        Gpu {
            device,
            queue,
            view: &target.create_view(&Default::default()),
        },
        race,
        AREA,
        settings(),
        WindowEffects {
            motion_blur: MotionBlur::Off,
            ..WindowEffects::default()
        },
    );
    pixels(device, queue, target)
}

#[test]
fn a_value_changed_mid_race_draws_as_if_the_race_had_started_with_it() {
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let gpu = (&device, &queue);
    for chain in [Chain::Hd, Chain::Omega, Chain::Wo] {
        let mut race = race_with_a_grid();
        let levels = [BloomLevel::Original, BloomLevel::Off, BloomLevel::Reduced];
        let mut steady: Vec<_> = levels
            .iter()
            .map(|&level| {
                let mut scene = build(&device, &queue, &race, chain);
                scene.set_bloom(&device, level);
                (scene, target(&device))
            })
            .collect();
        let mut switched = build(&device, &queue, &race, chain);
        let view = target(&device);
        // Each step is a frame of the switched scene under one value, then of every steady
        // one, so all four have drawn the same frames.
        let script = [0, 0, 0, 1, 1, 0, 2, 0];
        for (frame, &value) in script.iter().enumerate() {
            for _ in 0..15 {
                race.tick(&oag_gameplay::PlayerInputs::none());
            }
            switched.set_bloom(&device, levels[value]);
            let got = draw(gpu, &switched, &race, &view);
            let wants: Vec<_> = steady
                .iter_mut()
                .map(|(scene, out)| draw(gpu, scene, &race, out))
                .collect();
            assert!(
                got == wants[value],
                "{chain:?}: frame {frame} under {} differs from a scene that had it all along",
                levels[value]
            );
            assert!(
                wants[0] != wants[1],
                "{chain:?}: frame {frame} shows no glow, so the check proves nothing"
            );
        }
    }
}

/// The frame a load warms up with prepares a glow nothing composites. With the bloom switched
/// off after it, no later composite adds it.
#[test]
fn a_glow_prepared_before_the_bloom_was_switched_off_is_not_added() {
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let mut track = triangle();
    track.stamps_glow = true;
    let mut scene = scene_over(&device, &queue, track, &[glowing_hull()]);
    let race = race_with_a_grid();
    // `Scene::render`, one view: what a single-player race calls.
    let frame = target(&device);
    let draw_one = |scene: &Scene| {
        let view = frame.create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        scene.render(
            Encoding {
                gpu: Gpu {
                    device: &device,
                    queue: &queue,
                    view: &view,
                },
                encoder: &mut encoder,
            },
            &race,
            AREA,
            settings(),
            WindowEffects::default(),
        );
        queue.submit(Some(encoder.finish()));
    };
    let black = target(&device);
    let composite = |scene: &Scene| {
        let mut encoder = device.create_command_encoder(&Default::default());
        scene.composite_bloom(&mut encoder, &black.create_view(&Default::default()), AREA);
        queue.submit(Some(encoder.finish()));
        pixels(&device, &queue, &black)
    };
    let untouched = pixels(&device, &queue, &black);
    draw_one(&scene);
    scene.set_bloom(&device, BloomLevel::Off);
    draw_one(&scene);
    assert!(
        composite(&scene) == untouched,
        "the warm-up's glow was added"
    );
    scene.set_bloom(&device, BloomLevel::Original);
    draw_one(&scene);
    assert!(
        composite(&scene) != untouched,
        "the scene glows with the bloom on, so the check above proves something"
    );
}
