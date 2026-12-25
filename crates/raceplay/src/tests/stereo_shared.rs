//! What a 3D frame draws once for both eyes covers what either eye sees: the first eye's
//! camera alone would leave the second eye reading a map, a card or a screen from an earlier
//! frame.
//!
//! The eyes here are turned far apart ([`APART`]), so each sees one side of the track and only
//! the middle is in both pictures.

use super::advert_views::card;
use super::scene_build::{livery, scene_with_billboards, test_gpu, triangle, vertex};
use super::split_blur::{AREA, target};
use super::*;
use crate::adverts::Billboards;
use crate::screen_video::{ScreenFrame, ScreenVideo};
use oag_display::display::{Fov, Msaa, Shadows};
use oag_mesh::mesh::{Bounds, DrawCall};
use oag_mesh::stereo::EyePair;

/// Shifts each eye's picture by nine tenths of its half width, in opposite directions.
const APART: EyePair = EyePair { a: 0.0, b: 0.9 };

/// Three placeholder quads 200 units ahead of the grid: left, middle and right.
fn track() -> Model {
    let mut track = triangle();
    track.radius = 1000.0;
    let template = track.draws[0].clone();
    let at = [
        [200.0f32, 2.0, -60.0],
        [200.0, 2.0, 0.0],
        [200.0, 2.0, 60.0],
    ];
    track.vertices = at
        .iter()
        .flat_map(|&[x, y, z]| {
            [[0.0, -1.0, -1.0], [0.0, -1.0, 1.0], [0.0, 1.0, 0.0]]
                .map(|[dx, dy, dz]| vertex([x + dx, y + dy, z + dz]))
        })
        .collect();
    track.indices = (0..9).collect();
    track.draws = at
        .iter()
        .enumerate()
        .map(|(slot, &centre)| DrawCall {
            range: (slot as u32 * 3)..(slot as u32 * 3 + 3),
            texture: Some(slot),
            bounds: Bounds {
                centre,
                radius: 1.5,
            },
            ..template.clone()
        })
        .collect();
    track.textures = (1..=3)
        .map(|number| {
            Some(std::sync::Arc::new(mesh::ModelTexture::rgba8(
                format!("billboard{number}.tga"),
                1,
                1,
                vec![255; 4],
                None,
            )))
        })
        .collect();
    track
}

struct Movie;

impl ScreenVideo for Movie {
    fn frame(&mut self, _: u64) -> Option<ScreenFrame> {
        Some(ScreenFrame {
            width: 12,
            height: 16,
            rgba: vec![0; 12 * 16 * 4],
        })
    }

    fn restart(&mut self) {}

    fn take_error(&mut self) -> Option<String> {
        None
    }
}

fn scene(gpu: Gpu<'_>, race: &Race, billboards: Billboards) -> Scene {
    let liveries: Vec<_> = (0..race.core.sim.ship_count()).map(|_| livery()).collect();
    scene_with_billboards(
        gpu.device,
        gpu.queue,
        track(),
        &liveries,
        Msaa::Off,
        (None, None, None),
        billboards,
        None,
    )
}

/// One 3D frame of `race`, the eyes `pair` apart.
fn stereo_frame(left: Gpu<'_>, scene: &Scene, race: &Race, pair: EyePair) {
    let right = target(left.device).create_view(&Default::default());
    scene.render_stereo(
        [
            left,
            Gpu {
                view: &right,
                ..left
            },
        ],
        race,
        AREA,
        (
            ViewSettings {
                fov: Fov::AUTHORED,
                cull: true,
                pvs_cull: true,
                anim_seconds: None,
                shadows: Shadows::Original,
                camera_jitter: None,
                zone_spectrum: &[],
                portal: None,
            },
            Default::default(),
        ),
        (pair, oag_display::stereo::Layout::Anaglyph),
        |_, _, _, _| {},
    );
}

/// The left eye draws the two cards it sees and the right eye the third, so each card is drawn
/// once. Four passes is a card drawn for each eye; two is the right eye's own card left stale.
#[test]
fn each_card_is_drawn_once_whichever_eye_sees_it() {
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let view = target(&device).create_view(&Default::default());
    let gpu = Gpu {
        device: &device,
        queue: &queue,
        view: &view,
    };
    let race = race_with_a_grid();
    let billboards = Billboards {
        adverts: (1..=3).map(card).collect(),
        ..Billboards::default()
    };
    let scene = scene(gpu, &race, billboards);
    for frame in 1..=2 {
        stereo_frame(gpu, &scene, &race, APART);
        assert_eq!(scene.adverts_encoded(), 3 * frame, "frame {frame}");
    }
}

/// A movie frame is handed out once, so the left eye uploads the cell only the right eye sees.
#[test]
fn the_first_eye_uploads_the_screens_the_second_sees() {
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let view = target(&device).create_view(&Default::default());
    let gpu = Gpu {
        device: &device,
        queue: &queue,
        view: &view,
    };
    let race = race_with_a_grid();
    let billboards = Billboards {
        screens: Some(crate::video_screens::Screens::playing(
            Box::new(Movie),
            0..3,
        )),
        ..Billboards::default()
    };
    let scene = scene(gpu, &race, billboards);
    stereo_frame(gpu, &scene, &race, APART);
    assert_eq!(scene.screen_cells_written(), 3);
}

/// Two craft far ahead, one to each side, so each is in one eye's picture alone: both cast onto
/// the road, and both hulls get their sun occlusion map, once.
#[test]
fn a_craft_only_the_second_eye_sees_has_its_maps() {
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let view = target(&device).create_view(&Default::default());
    let gpu = Gpu {
        device: &device,
        queue: &queue,
        view: &view,
    };
    let mut race = race_with_a_grid();
    let followed = race.core.sim.world.ships[0].physics.body.position;
    let craft = usize::from(race.core.sim.ship_count());
    for slot in 1..craft {
        let side = if slot % 2 == 0 { 300.0 } else { -300.0 };
        race.core.sim.world.ships[slot].physics.body.position =
            followed + Vec3::new(900.0, 0.0, side);
    }
    let mut scene = scene(gpu, &race, Billboards::default());
    scene.enable_light();
    stereo_frame(gpu, &scene, &race, APART);
    assert_eq!(scene.shadows_received(), craft, "the road's shadows");
    assert_eq!(
        scene.frame_work().hulls_shaded as usize,
        craft,
        "the hulls' maps"
    );
}

/// Everything no camera decides runs once a 3D frame.
#[test]
fn two_eyes_do_the_shared_work_once() {
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let view = target(&device).create_view(&Default::default());
    let gpu = Gpu {
        device: &device,
        queue: &queue,
        view: &view,
    };
    let mut race = race_with_a_grid();
    let scene = scene(gpu, &race, Billboards::default());
    let hd = EyePair {
        a: 0.12,
        b: 0.040625,
    };
    for frame in 1..=2 {
        race.tick(&oag_gameplay::PlayerInputs::none());
        stereo_frame(gpu, &scene, &race, hd);
        let work = scene.frame_work();
        for (what, count) in [
            ("shadow maps", work.shadow_maps),
            ("shadow gather", work.shadow_gathers),
            ("scenery clocks", work.scenery_clocks),
            ("advert cards", work.advert_cards),
            ("craft animation tables", work.craft_anims),
            ("shine maps", work.shine_maps),
        ] {
            assert_eq!(count, frame, "frame {frame}: {what}");
        }
    }
}
