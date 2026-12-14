//! Wipeout 2048's sprite flare: the law's constants come off the disc's own
//! `ShipEffectsTweaks.txt`, and the grid's rivals carry a glow
//! (`docs/ghidra/functions/vita-2048-eu-v104/engine-flare.md`).
//!
//! **`#[ignore]`d and never run in CI**: it needs the extracted Vita package.
//! Run with `just test-data`.

use std::path::{Path, PathBuf};

use oag_core::math::Vec3;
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
    let camera = race.view_state().view(&race.core);
    let right = Vec3::new(camera.x_axis.x, camera.y_axis.x, camera.z_axis.x);
    let up = Vec3::new(camera.x_axis.y, camera.y_axis.y, camera.z_axis.y);
    assert!(
        race.hd_sprite_quad(0, right, up).is_empty(),
        "the followed craft has no sprite"
    );
    let drawn = (1..race.core.sim.ship_count() as usize)
        .filter(|&slot| !race.hd_sprite_quad(slot, right, up).is_empty())
        .count();
    // The grid stands the rivals 30 to 150 units ahead: inside the window, past HD's 30.
    assert!(drawn >= 6, "{drawn} of the seven rivals have a sprite");
}
