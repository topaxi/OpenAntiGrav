//! A scene whose foliage pipelines are still compiling on a worker draws in the sort it
//! had, whole, and takes the depth sort the frame after the last pair lands
//! (`Scene::foliage_ready`, `docs/architecture/load-time.md`, "Foliage pipelines at the switch to
//! depth").

use super::craft_cull::target;
use super::scene_build::{livery, scene_with_billboards_sorted, test_gpu, triangle};
use super::*;
use oag_display::display::{Fov, MotionBlur, ScenerySort, Shadows};

/// A circuit whose one blended draw takes part in the foliage depth pass.
fn foliage_track() -> oag_mesh::mesh::Model {
    let mut track = triangle();
    let mut draw = track.draws.remove(0);
    draw.depth_point = Some(oag_mesh::mesh::DepthPoint::ViewDepth([0.0; 3]));
    track.transparent_draws = vec![draw];
    track
}

fn render(
    scene: &Scene,
    race: &Race,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    view: &wgpu::TextureView,
) {
    let mut encoder = device.create_command_encoder(&Default::default());
    scene.render(
        Encoding {
            gpu: Gpu {
                device,
                queue,
                view,
            },
            encoder: &mut encoder,
        },
        race,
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
    queue.submit([encoder.finish()]);
}

/// The race switches to `Depth` with the pairs unbuilt, as the pause menu's row does: a frame
/// drawn before the worker is done wants no foliage depth, so no draw counts a missed pair; the
/// worker's clones fill the scene's own slots, and the scene is then ready for the depth pass
/// (that the frame after it draws by depth is read off pixels in the load-time page, the pass
/// being invisible to the frame's draw statistics). Drop the `foliage_ready` term from
/// `Scene::render`'s pass and the first frame counts a miss.
#[test]
fn a_scene_keeps_its_sort_until_its_last_foliage_pair_is_built() {
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let mut race = race_with_a_grid();
    let scene = scene_with_billboards_sorted(
        &device,
        &queue,
        foliage_track(),
        &[livery()],
        oag_display::display::Msaa::Off,
        (None, None, None),
        Default::default(),
        None,
        ScenerySort::Original,
    );
    let view = target(&device);
    race.tick(&oag_gameplay::PlayerInputs::none());
    assert_eq!(
        scene.foliage_state().0,
        1,
        "the circuit leaves one pair as a recipe"
    );
    assert!(!scene.foliage_ready());

    race.set_scenery_sort(ScenerySort::Depth);
    assert!(race.writes_foliage_depth());
    render(&scene, &race, &device, &queue, &view);
    assert_eq!(
        scene.foliage_state(),
        (1, 0),
        "a frame drawn before the build is done wants no foliage depth"
    );

    let pending = scene.pending_foliage();
    assert_eq!(pending.len(), 1);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for recipe in &pending {
                recipe.build(&device);
            }
        });
    });
    assert!(
        scene.foliage_ready(),
        "the worker's clones filled the scene's slots"
    );
    assert!(scene.pending_foliage().is_empty());
    render(&scene, &race, &device, &queue, &view);
    assert_eq!(scene.foliage_state(), (0, 0));
}
