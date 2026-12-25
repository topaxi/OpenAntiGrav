//! The original opponent (`oag_ai::original`) flown on the disc.
//!
//! The scenario is the live capture's on `ai-controls.md`, "Measured": Pulse
//! PSP USA, Talon's Junction (`16_Track`), VENOM, a full grid, the player
//! parked on the grid in eighth, skill `0.9` at level 0 and `3.0` at level 2.
//! Each test reads a figure the capture logged, chosen so it depends on the
//! law, the tables and the field's standings and not on this engine's
//! physics matching the original's lap for lap: the racer one place ahead of
//! the parked player is its own formation reference (gap `0`), and a racer
//! far behind its slot sits on the `+30 %` stop. What does depend on the
//! physics (how fast the field closes into formation) is recorded on
//! `docs/gameplay/ai.md` as open, not asserted here.

use oag_gameplay::PlayerInputs;

fn race(level: usize, skill: f32) -> Option<oag_raceplay::Race> {
    let image = oag_testdata::image("pulse-psp-usa.chd")?;
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        track: Some(r"Data\Environments\16_Track\track.vex".to_string()),
        seed: Some(1),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading 16_Track");
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    assert!(
        race.core.sim.use_original_ai(Some(skill), level),
        "VENOM's AI tables read"
    );
    Some(race)
}

/// Seconds since the green light, the race time the law reads.
fn race_time(race: &oag_raceplay::Race) -> f32 {
    race.core
        .sim
        .world
        .tick
        .saturating_sub(oag_race::COUNTDOWN_TICKS) as f32
        / 60.0
}

/// Every opponent's held throttle with its place, and the throttle state its
/// engine read, on every tick of `from..=to` seconds.
struct Held {
    samples: Vec<(u8, f32)>,
    engine: Vec<f32>,
}

fn held(level: usize, skill: f32, from: f32, to: f32) -> Option<Held> {
    let mut race = race(level, skill)?;
    let mut out = Vec::new();
    let mut engine = Vec::new();
    while race_time(&race) <= to {
        race.tick(&PlayerInputs::none());
        if race_time(&race) >= from {
            let places = race.core.places();
            let field = race.core.sim.original_ai_field().expect("the field is on");
            out.extend((1..8).map(|s| (places[s], field.drivers[s].held_thrust)));
            // The throttle state the engine read this tick: above `100` it
            // lifts the acceleration cap, so nothing on the way may clamp it.
            engine.extend((1..8).map(|s| race.core.sim.world.ships[s].physics.thrust));
        }
    }
    Some(Held {
        samples: out,
        engine,
    })
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

/// `hard-park` logged the racer one place ahead of the parked player at
/// `75.0` on every one of its turns from `8.48` s, and the racers far behind
/// their slots at `101.7`: `AIThrust` at the player's place, `WhenBehind` at
/// its clamp, Point3 of the skill curve, the `+30 %` stop.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn at_hard_the_reference_racer_and_the_upper_stop_read_what_the_original_logged() {
    let Some(Held { samples, engine }) = held(2, 3.0, 8.5, 9.3) else {
        return;
    };
    let reference: Vec<f32> = samples
        .iter()
        .filter(|(place, _)| *place == 7)
        .map(|&(_, t)| t)
        .collect();
    assert!(!reference.is_empty());
    assert!(
        reference.iter().all(|&t| close(t, 75.0)),
        "place 7 read {reference:?}"
    );
    assert!(
        samples.iter().any(|&(_, t)| close(t, 101.7)),
        "nobody on the upper stop"
    );
    let top = engine.iter().copied().fold(0.0_f32, f32::max);
    assert!(
        close(top, 101.7),
        "the engine read {top}, not the law's 101.7"
    );
}

/// `easy-park` and `easy-auto` both logged `34.6` as the lowest throttle at
/// skill `0.9`: the lower stop with `WhenBehind` at its clamp.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn at_easy_the_lower_stop_reads_what_the_original_logged() {
    let Some(Held { samples, .. }) = held(0, 0.9, 64.6, 70.6) else {
        return;
    };
    let lowest = samples
        .iter()
        .map(|&(_, t)| t)
        .fold(f32::INFINITY, f32::min);
    assert!(close(lowest, 34.6), "lowest throttle {lowest}");
}

/// The field gets round on the player's physics with the rail on: four laps
/// in 200 s, nobody put back on the track.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_original_field_gets_round_talons_junction_without_a_respawn() {
    let Some(mut race) = race(0, 0.9) else {
        return;
    };
    // Shield read at each opponent's lap crossings: a per-lap figure, not
    // just the end of the run.
    let mut lap = [1u32; 8];
    let mut per_lap: [Vec<f32>; 8] = Default::default();
    for _ in 0..60 * 200 {
        race.tick(&PlayerInputs::none());
        for slot in 1..8 {
            let ship = &race.core.sim.world.ships[slot];
            if ship.standing.lap != lap[slot] {
                lap[slot] = ship.standing.lap;
                per_lap[slot].push(ship.physics.shield);
            }
        }
    }
    for (slot, shields) in per_lap.iter().enumerate().skip(1) {
        let ship = &race.core.sim.world.ships[slot];
        println!(
            "slot {slot}: lap {} respawns {} wall-contact ticks {} shield at each crossing {:?}, end {:.1}",
            ship.standing.lap,
            race.core.sim.respawns_of(slot),
            race.core.sim.wall_contact_ticks_of(slot),
            shields,
            ship.physics.shield
        );
        assert!(
            ship.standing.lap >= 4,
            "slot {slot} on lap {}",
            ship.standing.lap
        );
        assert_eq!(race.core.sim.respawns_of(slot), 0, "slot {slot}");
    }
}

/// A race whose start never asks (a direct `raceplay` caller, as the ground
/// truths that measure this project's driver are) keeps this project's driver.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_race_that_does_not_ask_keeps_this_projects_driver() {
    let Some(image) = oag_testdata::image("pulse-psp-usa.chd") else {
        return;
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        track: Some(r"Data\Environments\16_Track\track.vex".to_string()),
        seed: Some(1),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading 16_Track");
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    for _ in 0..600 {
        race.tick(&PlayerInputs::none());
    }
    assert!(!race.core.sim.original_ai_active());
    assert!(race.core.sim.original_ai_field().is_none());
}

/// Pulse PSP USA's `16_Track` single race, unstarted, for the choice tests.
fn loaded_single_race() -> Option<oag_raceplay::Loaded> {
    let image = oag_testdata::image("pulse-psp-usa.chd")?;
    Some(
        oag_raceplay::load(&oag_raceplay::Options {
            source: image.display().to_string(),
            class: "VENOM".to_string(),
            mode: oag_race::Mode::SingleRace,
            track: Some(r"Data\Environments\16_Track\track.vex".to_string()),
            seed: Some(1),
            no_effects: true,
            ..oag_raceplay::Options::default()
        })
        .expect("loading 16_Track"),
    )
}

/// The default flies the original in a plain single race, which is no
/// campaign launch (2026-10-13). This pins `ai_choice::apply`'s rule on a real
/// race; the call sites that start a race through it are pinned separately
/// (`--trace-out` in `app/headless/tests.rs`).
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_single_race_flies_the_original_by_default() {
    use oag_game::ai_choice::{AiChoice, Source, apply};
    let Some(loaded) = loaded_single_race() else {
        return;
    };
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    assert!(apply(
        &mut race,
        AiChoice::default(),
        Source::Free(oag_ai::Difficulty::default())
    ));
    assert!(race.core.sim.original_ai_active());
    for _ in 0..600 {
        race.tick(&PlayerInputs::none());
    }
    assert!(race.core.sim.original_ai_field().is_some());
}

/// `--ai ours` keeps this project's driver in the same race.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn ai_ours_keeps_this_projects_driver() {
    use oag_game::ai_choice::{AiChoice, Source, apply};
    let Some(loaded) = loaded_single_race() else {
        return;
    };
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    assert!(!apply(
        &mut race,
        AiChoice::Ours,
        Source::Free(oag_ai::Difficulty::default())
    ));
    assert!(!race.core.sim.original_ai_active());
}

/// A race whose tables did not read keeps this project's driver and still
/// runs: the fallback `use_original_ai` owns survives the new default.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_race_without_tables_falls_back_to_this_projects_driver() {
    use oag_game::ai_choice::{AiChoice, Source, apply};
    let Some(mut loaded) = loaded_single_race() else {
        return;
    };
    loaded.setup.original_tables = None;
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    assert!(!apply(
        &mut race,
        AiChoice::Original,
        Source::Free(oag_ai::Difficulty::default())
    ));
    for _ in 0..600 {
        race.tick(&PlayerInputs::none());
    }
    assert!(!race.core.sim.original_ai_active());
}

fn loaded_on(track: &str) -> Option<oag_raceplay::Loaded> {
    let image = oag_testdata::image("pulse-psp-usa.chd")?;
    Some(
        oag_raceplay::load(&oag_raceplay::Options {
            source: image.display().to_string(),
            class: "VENOM".to_string(),
            mode: oag_race::Mode::SingleRace,
            track: Some(format!(r"Data\Environments\{track}\track.vex")),
            seed: Some(1),
            no_effects: true,
            ..oag_raceplay::Options::default()
        })
        .expect("loading the circuit"),
    )
}

/// A field flown by the original driver reads no speed plan, so its race learns none: on
/// `05_Track`, which forks, and on `16_Track`, which does not. Nor does the player's
/// autopilot, which the original's flies as well.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_original_field_learns_no_speed_plan_on_a_fork_either() {
    for (track, routes, autopilot) in [
        ("05_Track", 1, false),
        ("05_Track", 1, true),
        ("16_Track", 0, true),
    ] {
        let Some(loaded) = loaded_on(track) else {
            return;
        };
        let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
        assert_eq!(race.core.sim.route_count(), routes, "{track}");
        assert!(race.core.sim.use_original_ai(None, 1));
        race.core.sim.set_autopilot(autopilot);
        assert!(race.core.speed_plans_built(), "{track}: none left to learn");
        race.core.begin_speed_plans();
        assert_eq!(race.core.speed_plan_job_fits(), None, "{track}: no job");
        for _ in 0..60 {
            race.tick(&PlayerInputs::none());
        }
        assert!(race.core.speed_plan().is_none(), "{track}");
        assert!(race.core.plan_of(1).is_none(), "{track}");
        assert!(race.core.plan_steps().routes.is_empty(), "{track}");
    }
}

/// The original's coin asks nothing about a road, so its field is sent down `07_Track`'s
/// lower one, whose speed plan never verifies. Our driver's field is not.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_originals_coin_sends_craft_down_outpost_7s_lower_road() {
    for original in [true, false] {
        let Some(loaded) = loaded_on("07_Track") else {
            return;
        };
        let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
        if original {
            assert!(race.core.sim.use_original_ai(None, 1));
        }
        let mut took = [false; 8];
        // One lap: the fork is near its end.
        for _ in 0..3_000 {
            race.tick(&PlayerInputs::none());
            for (slot, ship) in race.core.sim.world.ships.iter().enumerate().take(8).skip(1) {
                let branching = ship.driver.branching;
                took[slot] |= branching.route != 0 || branching.pending != 0;
            }
        }
        let took = took.iter().filter(|&&took| took).count();
        if original {
            assert!((1..7).contains(&took), "{took} of 7 drew the lower road");
        } else {
            assert_eq!(took, 0, "our driver was offered a road it has no plan for");
        }
    }
}

/// The plans are learned from the grid, however late the first reader asks:
/// at once through `speed_plan()`, or at the head of the first tick. Whatever
/// flies (our driver by default, or on the player's craft in the original's
/// field), both orders give the same ring, hull and route plans.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_plans_are_the_same_whether_asked_for_before_the_first_tick_or_at_it() {
    for (track, original, autopilot) in [
        ("16_Track", false, false),
        ("16_Track", true, true),
        ("05_Track", true, true),
    ] {
        let (Some(first), Some(second)) = (loaded_on(track), loaded_on(track)) else {
            return;
        };
        let mut asked = oag_raceplay::Race::start(first.setup, first.view, first.modules);
        let mut ticked = oag_raceplay::Race::start(second.setup, second.view, second.modules);
        for race in [&mut asked, &mut ticked] {
            if original {
                assert!(race.core.sim.use_original_ai(None, 1));
            }
            race.core.sim.set_autopilot(autopilot);
            if autopilot {
                race.core
                    .sim
                    .set_autopilot_tuning(oag_ai::Tuning::default());
            }
        }
        assert!(
            asked.core.speed_plan().is_some(),
            "{track} {original} {autopilot}"
        );
        ticked.tick(&PlayerInputs::none());
        assert!(
            ticked.core.speed_plan().is_some(),
            "{track} {original} {autopilot}"
        );
        assert_eq!(asked.core.speed_plan(), ticked.core.speed_plan(), "{track}");
        for slot in 1..8 {
            assert_eq!(
                asked.core.plan_of(slot),
                ticked.core.plan_of(slot),
                "{track} slot {slot}"
            );
        }
    }
}
