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
            no_effects: true,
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
            jitter_low: -1.0,
            jitter_ticks: 2,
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
                reference_half_fov_deg: 32.5,
            },
        }
    );

    // Every craft of this grid is a native `Ships` one, which has the start delay.
    assert!(loaded.view.flare_delays.iter().all(Option::is_some));
    assert_eq!(loaded.view.flare_delays.len(), 8);

    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    // The rivals' glows come on one at a time over the grid and never go out again.
    let lit = |race: &oag_raceplay::Race| -> Vec<usize> {
        race.sprite_flares(lens(), |_| false)
            .expect("2048's tuning carries a query")
            .crafts
            .iter()
            .map(|c| c.slot)
            .collect()
    };
    // Past the intro cameras, the tick the grid pairs are rendered at.
    for _ in 0..178 {
        race.tick(&PlayerInputs::none());
    }
    let mut seen = lit(&race);
    // Without the start delay all seven rivals glow here.
    assert!(seen.len() < 6, "{seen:?} all lit already");
    let first = seen.len();
    for _ in 178..oag_race::COUNTDOWN_TICKS {
        race.tick(&PlayerInputs::none());
        let now = lit(&race);
        assert!(
            seen.iter().all(|s| now.contains(s)),
            "{seen:?} then {now:?}"
        );
        seen = now;
    }
    assert!(seen.len() > first, "no glow came on late in the countdown");
    let sprites = race
        .sprite_flares(lens(), |_| false)
        .expect("2048's tuning carries a query");
    assert!(
        sprites.crafts.iter().all(|c| c.slot != 0),
        "the followed craft has no sprite"
    );
    // The grid stands the rivals 30 to 150 units ahead: inside the window, past HD's 30.
    assert!(
        sprites.crafts.len() >= 3,
        "{} of the seven rivals have a sprite",
        sprites.crafts.len()
    );
    // A posed picture mid-race has them all.
    race.light_engine_glows();
    assert!(lit(&race).len() >= 6, "{:?}", lit(&race));
    let sprites = race
        .sprite_flares(lens(), |_| false)
        .expect("2048's tuning carries a query");
    assert_eq!(sprites.law.occluder_radius, 1.2);
    assert_eq!(sprites.law.size_clamp, 0.55);
    // The query sits 1.125 units into the hull from each flare, less 0.75 of the forward row's x
    // on every axis, where the craft was one 30 Hz update ago (`engine-flare.md`, "Where the
    // query sits" and "The query is drawn one update late").
    for craft in &sprites.crafts {
        let body = race.core.sim.world.ships[craft.slot].physics.body;
        let offset = craft.probe - craft.centre + body.linear_velocity / 30.0;
        let row = race
            .view_state()
            .ship_model_matrix_of(&race.core, craft.slot)
            .transform_vector3(Vec3::Z);
        assert!((row.length() - 0.75).abs() < 1e-4, "{row:?}");
        assert!(
            row.dot(body.forward()) > 0.7,
            "the row faces the nose: {row:?}"
        );
        let expected = row * 1.5 - Vec3::splat(row.x * 0.75);
        assert!(
            (offset - expected).length() < 1e-3,
            "{offset:?} {expected:?}"
        );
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

/// The HD-derived craft have no start delay: the whole grid glows from the first frame
/// (`engine-flare.md`, "The start delay").
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn the_hd_derived_grid_glows_from_the_first_frame() {
    let Some(source) = source() else {
        return;
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        track: Some(r"Data\art\published\DLC1\environments\Vineta_K\track.vex".to_owned()),
        team: Some("Feisar".to_owned()),
        mode: oag_race::Mode::SingleRace,
        seed: Some(1),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("the race loads");
    assert!(
        loaded.view.flare_delays.iter().all(Option::is_none),
        "{:?}",
        loaded.setup.slot_teams
    );
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    // Past the intro cameras.
    for _ in 0..178 {
        race.tick(&PlayerInputs::none());
    }
    let lit = race
        .sprite_flares(lens(), |_| false)
        .expect("2048's tuning carries a query");
    assert!(lit.crafts.len() >= 6, "{}", lit.crafts.len());
}

/// A still 60 degree lens at the Vita's shape, the original's chase view at rest.
fn lens() -> Mat4 {
    oag_render::camera::projection(60.0_f32.to_radians(), 960.0 / 544.0, 0.1, 1000.0)
}
