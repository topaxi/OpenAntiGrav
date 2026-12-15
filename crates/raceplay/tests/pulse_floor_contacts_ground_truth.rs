//! Pulse's frictionless contacts on our side, at the poses the original was measured at
//! (`docs/ghidra/functions/psp-pulse-usa/contact-response.md`, "A hard landing does not fire it").
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay pulse_floor_contacts_ground_truth:: --run-ignored all --no-capture
//! ```

use oag_core::math::Vec3;
use oag_gameplay::PlayerInputs;
use oag_raceplay as race;

/// The player's body at the Talon's Junction Time Trial grid in the original (`psp-floor-landing-log.py`).
const GRID: Vec3 = Vec3::new(5.654_729, -50.082_81, -196.662_25);
/// Its rows 1 and 2 (up, forward): the state faces the pit wall, 60 degrees off ours' grid heading.
const UP: Vec3 = Vec3::new(-0.004_75, 0.999_812, -0.018_778);
const FORWARD: Vec3 = Vec3::new(0.489_014, -0.014_057, -0.872_162);

fn talons() -> Option<race::Race> {
    let image = oag_testdata::image("data/images/pulse-psp-usa.chd")?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        track: Some(r"Data\Environments\16_Track\track.vex".to_string()),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::TimeTrial,
        ..race::Options::default()
    })
    .expect("loading Talon's Junction");
    Some(race::Race::start(loaded.setup, loaded.view, loaded.modules))
}

/// `(frictionless records, sparks started)` over `ticks` after dropping the craft `height` units
/// at `speed` forward from the original's grid point.
fn drop(height: f32, speed: f32, ticks: u32) -> Option<(u32, u32)> {
    let mut race = talons()?;
    let body = &mut race.core.sim.world.ships[0].physics.body;
    let (up, forward) = (UP.normalize(), FORWARD.normalize());
    let right = forward.cross(up).normalize();
    body.orientation = oag_core::math::Quat::from_mat3(&oag_core::math::Mat3::from_cols(
        right,
        up,
        -forward,
    ));
    body.angular_velocity = Vec3::ZERO;
    body.position = GRID + up * height;
    body.linear_velocity = forward * speed;
    for _ in 0..ticks {
        race.tick(&PlayerInputs::none());
    }
    Some((
        race.floor_records_thrown_for_tests(),
        race.floor_hit_sparks_started_for_tests(),
    ))
}

/// The landings the original made no contact on (`contact-response.md`): straight drops of 8 to 25
/// units, from rest and at speed, which the hover carries whole.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn a_hard_landing_throws_no_floor_spark() {
    for (height, speed) in [(8.0, 0.0), (12.0, 0.0), (20.0, 0.0), (25.0, 0.0)] {
        let Some((records, started)) = drop(height, speed, 240) else {
            return;
        };
        assert_eq!(
            (records, started),
            (0, 0),
            "a {height} unit drop at {speed} made a frictionless record"
        );
    }
}

/// A craft pressed into the floor beside the grid's pit wall (h10 s60 in the original: 145 calls
/// with `a2 == 0`, 16 spawns, points 4 to 5 units under the box centre) throws the spark.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn a_craft_pressed_into_the_floor_throws_the_no_damage_spark() {
    let Some((records, started)) = drop(10.0, 60.0, 240) else {
        return;
    };
    assert!(records > 0, "no frictionless record");
    assert!(started > 0, "no spark from {records} record(s)");
    assert!(started <= records, "{started} sparks from {records} records");
}

/// Sparks thrown by a whole Ace field on three circuits, against the records that reach the
/// throw: the locator's 0.8 s gate keeps the sparks from storming.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn a_full_ai_race_throws_few_floor_sparks() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    for track in ["03_Track", "05_Track", "16_Track"] {
        let loaded = race::load(&race::Options {
            source: image.display().to_string(),
            class: "VENOM".to_string(),
            mode: oag_race::Mode::SingleRace,
            difficulty: oag_ai::Difficulty::Ace,
            track: Some(format!(r"Data\Environments\{track}\track.vex")),
            seed: Some(1),
            ..race::Options::default()
        })
        .expect("loading");
        let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
        race.core.sim.world.ships[0].active = false;
        for _ in 0..12_000 {
            race.tick(&PlayerInputs::none());
        }
        let (records, started) = (
            race.floor_records_thrown_for_tests(),
            race.floor_hit_sparks_started_for_tests(),
        );
        println!("{track}: {records} frictionless records, {started} sparks");
        assert!(started <= records);
        assert!(started < 200, "{track}: {started} floor sparks in 12000 ticks");
    }
}
