//! Wipeout 2048's sprite flare: the law's constants come off the disc's own
//! `ShipEffectsTweaks.txt`, and the grid's rivals carry a glow
//! (`docs/ghidra/functions/vita-2048-eu-v104/engine-flare.md`).
//!
//! **`#[ignore]`d and never run in CI**: it needs the extracted Vita package.
//! Run with `just test-data`.

use std::path::{Path, PathBuf};

use oag_core::math::{Mat4, Vec3};
use oag_fx::exhaust::hd::{SpriteShape, SpriteTuning};
use oag_gameplay::PlayerInputs;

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

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn the_grids_rivals_carry_the_sprite_flare_of_the_discs_tuning_file() {
    let Some(source) = source() else {
        return;
    };
    let loaded = oag_raceplay::load_event(
        &oag_raceplay::Options {
            source: source.display().to_string(),
            seed: Some(1),
            ..oag_raceplay::Options::default()
        },
        "2048 - Event 2",
    )
    .expect("the campaign event loads");

    // Every value off the `Ships` copy, which the executable names: the `hdships`
    // copy says `Enable Flare Sprite` = 0.
    assert_eq!(
        loaded.view.flare_sprite,
        SpriteTuning {
            radius: 3.0,
            radius_min: 2.0,
            radius_jitter: 0.5,
            noise: (0.7, 1.0),
            chase: 0.1,
            retarget_ticks: 20,
            opacity_max: 0.75,
            size_clamp: Some(0.55),
            occluder_radius: 1.2,
            shape: SpriteShape::Window {
                start: 12.0,
                fade_in: 20.0,
                range: 100.0,
                fade_out: 120.0,
            },
        }
    );

    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    // Past the intro cameras, the tick the grid pairs are rendered at.
    for _ in 0..178 {
        race.tick(&PlayerInputs::none());
    }
    // 2048 draws its sprite in the sun flare's pass, where the visibility query's ratio
    // multiplies what the law holds before it; HD's own quad path stays empty.
    let sprites = race
        .sprite_flares(|_| false)
        .expect("2048's tuning carries a query");
    assert!(
        sprites.crafts.iter().all(|c| c.slot != 0),
        "the followed craft has no sprite"
    );
    // The grid stands the rivals 30 to 150 units ahead: inside the window, past HD's 30.
    assert!(
        sprites.crafts.len() >= 6,
        "{} of the seven rivals have a sprite",
        sprites.crafts.len()
    );
    assert_eq!(sprites.law.occluder_radius, 1.2);
    assert_eq!(sprites.law.size_clamp, 0.55);
    // The query sits 0.75 units behind each flare.
    for craft in &sprites.crafts {
        let behind = (craft.probe - craft.centre).length();
        assert!((behind - 0.75).abs() < 1e-4, "{behind}");
        assert!(craft.base > 0.0 && craft.base <= 1.0, "{}", craft.base);
    }
    let camera = race.view_state().view(&race.core);
    let right = Vec3::new(camera.x_axis.x, camera.y_axis.x, camera.z_axis.x);
    let up = Vec3::new(camera.x_axis.y, camera.y_axis.y, camera.z_axis.y);
    for slot in 0..race.core.sim.ship_count() as usize {
        assert!(
            race.hd_sprite_quad(slot, right, up, Mat4::ZERO).is_empty(),
            "slot {slot} still draws HD's quad"
        );
    }
}
