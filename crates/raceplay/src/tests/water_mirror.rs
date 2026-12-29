//! `enhanced` water's mirror is drawn only in a view that shows water
//! (`docs/rendering/water.md`, "The mirror is drawn only where water shows").

use super::craft_cull::target;
use super::scene_build::{livery, scene_over, test_gpu, vertex};
use super::*;
use crate::WindowEffects;
use oag_display::display::{Fov, MotionBlur, Shadows};
use oag_gameplay::PlayerInputs;
use oag_mesh::mesh::{Bounds, DrawCall, ModelTexture, Texels, vex_water};

/// An 80 wide water sheet from `x` to `x + 100` under the fixture's straight, which runs
/// along `+x`.
fn water_at(x: f32) -> Model {
    let mut model = Model::none("water sheet");
    model.vertices = vec![
        vertex([x, -1.0, -40.0]),
        vertex([x + 100.0, -1.0, -40.0]),
        vertex([x + 100.0, -1.0, 40.0]),
        vertex([x, -1.0, 40.0]),
    ];
    model.indices = vec![0, 2, 1, 0, 3, 2];
    model.radius = 500.0;
    model.draws = vec![DrawCall {
        look: Default::default(),
        writes_depth: true,
        moving: false,
        blend: None,
        blend_state: None,
        depth_point: None,
        layer: oag_vex::vex::LAYER_DEFAULT,
        culled: false,
        range: 0..6,
        texture: Some(0),
        bounds: Bounds {
            centre: [x + 50.0, -1.0, 0.0],
            radius: 70.0,
        },
        node: None,
        chunk: None,
        alpha_test_ref: None,
    }];
    model.textures = vec![Some(std::sync::Arc::new(ModelTexture {
        label: "sea.tga".to_string(),
        width: 1,
        height: 1,
        texels: Texels::Rgba8(vec![64; 4]),
        mip_count: None,
        lod_code: 0.0,
    }))];
    assert_eq!(vex_water::enhanced(&mut model, &["sea"]).slots, 1);
    model
}

/// The mirrors one frame draws of `track`, or `None` without a GPU.
fn mirrors(track: Model) -> Option<u32> {
    let (device, queue) = test_gpu()?;
    let mut race = without_player_rescue(Race::start(
        setup(hulled_handling()),
        fixture_view(),
        crate::extensions::Prepared::default(),
    ));
    for _ in 0..90 {
        race.tick(&PlayerInputs::none());
    }
    let liveries: Vec<_> = (0..race.core.sim.ship_count()).map(|_| livery()).collect();
    let scene = scene_over(&device, &queue, track, &liveries);
    let view = target(&device);
    let before = scene.frame_work().mirrors;
    let mut encoder = device.create_command_encoder(&Default::default());
    scene.render(
        Encoding {
            gpu: crate::Gpu {
                device: &device,
                queue: &queue,
                view: &view,
            },
            encoder: &mut encoder,
        },
        &race,
        (0.0, 0.0, 64.0, 64.0),
        ViewSettings {
            fov: Fov::AUTHORED,
            cull: true,
            pvs_cull: true,
            anim_seconds: None,
            shadows: Shadows::Off,
            camera_jitter: None,
            zone_spectrum: &[],
            portal: None,
        },
        WindowEffects {
            motion_blur: MotionBlur::Off,
            ..Default::default()
        },
    );
    queue.submit(Some(encoder.finish()));
    Some(scene.frame_work().mirrors - before)
}

#[test]
fn a_view_of_water_draws_the_mirror_and_a_view_without_does_not() {
    let (Some(ahead), Some(behind)) = (mirrors(water_at(5.0)), mirrors(water_at(-600.0))) else {
        return;
    };
    assert_eq!((ahead, behind), (1, 0));
}
