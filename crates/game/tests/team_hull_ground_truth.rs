//! 2048's Select Team hull loads on a worker, and the one loaded ahead is the one drawn.

use std::path::{Path, PathBuf};

use oag_display::space::Space;
use oag_game::team_hull::{Target, TeamHull};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIZE: (u32, u32) = (960, 544);

fn source() -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita/PCSF00007");
    if path.join("base/PSP2/data.psarc").exists() {
        return Some(path);
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but {} is missing",
        path.display()
    );
    println!("skipping: {} not present", path.display());
    None
}

fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let adapter = oag_gpu::test_adapter::request(&instance)?;
    let descriptor = oag_mesh_render::mesh_render::device_descriptor("team hull", &adapter);
    pollster::block_on(adapter.request_device(&descriptor)).ok()
}

#[test]
#[ignore = "needs data/extracted/vita and a GPU"]
fn a_hull_loaded_ahead_is_drawn_without_a_second_load() {
    let (Some(source), Some((device, queue))) = (source(), device()) else {
        return;
    };
    let mut hull = TeamHull::new(
        source.display().to_string(),
        Vec::new(),
        oag_2048::TITLE.race,
        oag_game::team_hull::Models {
            team: oag_title::ScreenModel {
                origin: (1400.0, 264.0),
                z: -25.0,
            },
            profile: None,
        },
    );
    let target = Target {
        device: &device,
        queue: &queue,
        format: FORMAT,
    };
    let first = ("Feisar2048", "3");
    let second = ("AG_Systems2048", "3");

    hull.warm(target, first);
    assert_eq!(hull.shown(), None, "the load is not on this thread");
    hull.wait();
    assert_eq!(hull.shown(), Some(first));

    draw(&mut hull, target, first);
    assert_eq!(
        hull.loads_started(),
        1,
        "the screen uses the hull loaded ahead"
    );

    // Another craft: the old hull stays up while the new one is read.
    draw(&mut hull, target, second);
    assert_eq!(hull.loads_started(), 2);
    assert_eq!(hull.shown(), Some(first));
    hull.wait();
    assert_eq!(hull.shown(), Some(second));
}

fn draw(hull: &mut TeamHull, target: Target<'_>, craft: (&'static str, &'static str)) {
    let texture = target.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: SIZE.0,
            height: SIZE.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = target
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let space = Space {
        size: (960.0, 544.0),
        display_aspect: 960.0 / 544.0,
    };
    let viewport = (0.0, 0.0, SIZE.0 as f32, SIZE.1 as f32);
    hull.draw(
        target,
        &mut encoder,
        &view,
        viewport,
        SIZE,
        space,
        craft,
        false,
    );
    target.queue.submit([encoder.finish()]);
}

/// Each of the 36 HD craft the grid can show is loaded from the directory the race flies it
/// from, and both hulls are on the disc.
#[test]
#[ignore = "needs data/extracted/vita"]
fn every_hd_crafts_grid_hull_sits_beside_the_hull_it_races() {
    let Some(source) = source() else { return };
    let archives = oag_game::preview::open_archives(&source.display().to_string(), &[])
        .expect("opening the package");
    let race = oag_2048::TITLE.race;
    let guest = race.guest_roster.expect("2048 reships the HD teams");
    let mut craft = 0;
    for team in guest.variants.teams {
        for variant in guest.variants.variants {
            let id = guest.variants.join.combine(team, variant.suffix);
            let shown = oag_game::team_hull::entry(race, team, variant.suffix);
            let raced = oag_title::race::entry_name_in(race.ships_for(&id).dir, &id, "Ship");
            assert_eq!(
                shown.rsplit_once('\\').map(|(dir, _)| dir),
                raced.rsplit_once('\\').map(|(dir, _)| dir),
                "{id}"
            );
            for entry in [&shown, &raced] {
                assert!(archives.locate(entry).is_some(), "{entry}");
            }
            craft += 1;
        }
    }
    assert_eq!(craft, 36);
}
