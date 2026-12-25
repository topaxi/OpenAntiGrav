//! An Eliminator with the player parked, on a real circuit out of a real disc.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! The question it answers is the one a player asks: *does the mode end?* With
//! the player parked, the eight-craft field has to fight to a finish by
//! itself, which needs three things wired at once - weapons that reach the
//! field, kills credited when a weapon finishes a craft, and a kill target the
//! event ends on.

use oag_gameplay::PlayerInputs;
use oag_raceplay as race;

/// Six game-minutes at 60 Hz: past that a run is a wait, not a measurement.
const TICKS: u64 = 60 * 60 * 6;

fn loaded_eliminator_seeded(kill_target: Option<u32>, seed: Option<u64>) -> Option<race::Race> {
    loaded_eliminator_at(oag_ai::Difficulty::default(), kill_target, seed)
}

fn loaded_eliminator_at(
    difficulty: oag_ai::Difficulty,
    kill_target: Option<u32>,
    seed: Option<u64>,
) -> Option<race::Race> {
    let image = oag_testdata::image("data/images/pulse-psp-usa.chd")?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::Eliminator,
        eliminator_kill_target: kill_target,
        seed,
        difficulty,
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    Some(race::Race::start(loaded.setup, loaded.view, loaded.modules))
}

/// The field, left alone, credits kills to its craft and reaches the original's
/// own target of five.
///
/// **One test per seed, and every seed must finish**, so a field that does not reach
/// five names its seed. The seeds were not chosen for passing.
///
/// Prints the finish in seconds. How the time and every stage before it compare with
/// the original's is `docs/gameplay/race-modes.md`, "The chain from pad to kill,
/// against the original".
fn a_parked_player_eliminator_finishes_at_five(seed: u64) {
    let parked = PlayerInputs::single(oag_gameplay::InputSnapshot::new());
    let Some(mut race) = loaded_eliminator_seeded(Some(5), Some(seed)) else {
        return;
    };
    let mut ended = None;
    for tick in 0..TICKS {
        race.tick(&parked);
        if race.core.sim.world.primary_race().finished {
            ended = Some(tick);
            break;
        }
    }
    let kills: Vec<u32> = (0..race.core.sim.world.ship_count as usize)
        .map(|slot| race.core.sim.world.ships[slot].standing.kills)
        .collect();
    println!(
        "seed {seed}: ended at {:?} s, kills {kills:?}",
        ended.map(|tick| tick as f32 / 60.0)
    );
    assert!(
        ended.is_some(),
        "seed {seed} did not reach 5 kills in six game-minutes: {kills:?}"
    );
    assert!(
        kills.iter().any(|&k| k >= 5),
        "the race ended without anyone on the target: {kills:?}"
    );
    assert_eq!(kills[0], 0, "the parked player cannot have scored");
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_parked_player_eliminator_finishes_at_five_seed_5() {
    a_parked_player_eliminator_finishes_at_five(5);
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_parked_player_eliminator_finishes_at_five_seed_9() {
    a_parked_player_eliminator_finishes_at_five(9);
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_parked_player_eliminator_finishes_at_five_seed_13() {
    a_parked_player_eliminator_finishes_at_five(13);
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_parked_player_eliminator_finishes_at_five_seed_16() {
    a_parked_player_eliminator_finishes_at_five(16);
}

/// The original's driver and fire law end the mode on Easy too: a Mine, Bomb or Cannon is
/// spent on the original's roll, not on a pilot whose Novice trigger is zero, which left
/// every craft holding one for good (0 of 48 seeds finished). And that driver keeps its own
/// spacing: the leader's throttle lift is this project's driver's alone.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn an_easy_eliminator_on_the_original_driver_finishes_without_the_leader_lift() {
    let Some(mut race) = loaded_eliminator_at(oag_ai::Difficulty::Novice, Some(5), Some(5)) else {
        return;
    };
    let lift = |race: &race::Race| {
        (1..race.core.sim.world.ship_count as usize)
            .map(|slot| race.core.sim.eliminator_pack_scale(slot))
            .fold(1.0, f32::min)
    };
    let parked = PlayerInputs::single(oag_gameplay::InputSnapshot::new());
    let waited = (0..60 * 60).any(|_| {
        race.tick_sim_only(&parked);
        lift(&race) < 1.0
    });
    assert!(waited, "this project's leader never waited for the pack");
    assert!(race.core.sim.use_original_ai(None, 0));
    assert_eq!(lift(&race), 1.0, "the original's leader waits for nobody");
    let ended = (0..TICKS).any(|_| {
        race.tick_sim_only(&parked);
        race.core.sim.world.primary_race().finished
    });
    assert!(ended, "nobody reached five kills in six game-minutes");
}

/// This project's driver ends the mode at Novice too. Its Novice trigger is zero, so without
/// the floor (`oag_raceplay`'s `eliminator_trigger`) no opponent ever spends a weapon and nobody
/// scores: one seed decides that.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_novice_eliminator_on_this_projects_driver_finishes() {
    let Some(mut race) = loaded_eliminator_at(oag_ai::Difficulty::Novice, Some(5), Some(5)) else {
        return;
    };
    let parked = PlayerInputs::single(oag_gameplay::InputSnapshot::new());
    let ended = (0..TICKS).any(|_| {
        race.tick_sim_only(&parked);
        race.core.sim.world.primary_race().finished
    });
    let kills: Vec<u32> = (0..race.core.sim.world.ship_count as usize)
        .map(|slot| race.core.sim.world.ships[slot].standing.kills)
        .collect();
    assert!(!race.core.sim.original_ai_active());
    assert!(
        ended,
        "nobody reached five kills in six game-minutes: {kills:?}"
    );
}

/// Seeds tried, in this order, by the target-3 test below: the default first, then a
/// fixed run of small integers. Fixed before any result was looked at, so no
/// seed is chosen because it passes.
const SEARCH_SEEDS: [Option<u64>; 5] = [None, Some(1), Some(2), Some(3), Some(4)];

/// The target a launch carries is the one the race ends on, not a constant:
/// 3 here, where the test above ends on 2, so a KILLS pick dropped on the way
/// into `Options` (leaving the default 5) ends on neither and fails one of the
/// two bounds below.
///
/// **Whether a given field reaches three kills is a weapons lottery** over
/// seven craft (`docs/gameplay/race-modes.md`, and the Eliminator handover
/// thread's open five-kill finish), so this walks [`SEARCH_SEEDS`] until one
/// field ends and checks that race: every race that ends must end on the chosen
/// target. At least one of the five must end, or the test fails.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_chosen_kill_target_is_what_the_eliminator_ends_on() {
    let parked = PlayerInputs::single(oag_gameplay::InputSnapshot::new());
    let mut unfinished = Vec::new();
    for seed in SEARCH_SEEDS {
        let Some(mut race) = loaded_eliminator_seeded(Some(3), seed) else {
            return;
        };
        let mut best_when_ended = None;
        for _ in 0..TICKS * 3 {
            race.tick(&parked);
            if race.core.sim.world.primary_race().finished {
                best_when_ended = (0..race.core.sim.world.ship_count as usize)
                    .map(|slot| race.core.sim.world.ships[slot].standing.kills)
                    .max();
                break;
            }
        }
        match best_when_ended {
            Some(best) => {
                assert!(
                    (3..5).contains(&best),
                    "seed {seed:?} ended with a best of {best} kills"
                );
                return;
            }
            None => unfinished.push(seed),
        }
    }
    panic!("no field of {unfinished:?} reached a finish within eighteen game-minutes");
}

/// A craft that is destroyed and put back is still where it was in the race.
///
/// The respawn used to read the driver's stale index, which stops at the
/// death while the wreck coasts on. A wreck that crossed the start line and
/// was then put back behind it read as a backward wrap, so the craft lost a lap
/// for the rest of the race (seed 5, slot 2, tick 3025: 5,263 units down) and
/// vanished from every other craft's field. Each respawn's distance is compared
/// with the distance at the moment of death, and fails if the craft moved by
/// anything like a lap.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_respawned_craft_keeps_its_place_in_the_race() {
    let Some(mut race) = loaded_eliminator_seeded(Some(5), Some(5)) else {
        return;
    };
    let parked = PlayerInputs::single(oag_gameplay::InputSnapshot::new());
    let slots = race.core.sim.world.ship_count as usize;
    let mut down = [None::<f32>; 8];
    let mut respawns = 0;
    for _ in 0..4000 {
        race.tick(&parked);
        let course = race.core.sim.course().expect("a closed circuit").clone();
        for (slot, down) in down.iter_mut().enumerate().take(slots).skip(1) {
            let ship = &race.core.sim.world.ships[slot];
            let distance = ship.standing.distance(&course);
            match (ship.physics.craft_state, *down) {
                (oag_physics::CraftState::Eliminated, None) => *down = Some(distance),
                (oag_physics::CraftState::Racing, Some(was)) => {
                    respawns += 1;
                    assert!(
                        (distance - was).abs() < 500.0,
                        "slot {slot} was at {was} when destroyed and {distance} when put back"
                    );
                    *down = None;
                }
                _ => {}
            }
        }
    }
    assert!(
        respawns >= 3,
        "only {respawns} respawns: nothing was checked"
    );
}

/// The Eliminator rule sets of Pulse, PSP and PS2 alike: its own (kills, no flip, a craft facing
/// back loses its engine) and FURY's (HD's score, the L1 half turn, no wrong-way kill, the field
/// strip down the left of the HUD).
mod rule_sets {
    use oag_core::math::Quat;
    use oag_gameplay::PlayerInputs;
    use oag_gameplay::input::{Button, Input, InputSnapshot};
    use oag_title::eliminator::RuleSet;

    /// The field strip's bar and the eight markers of a grid of eight.
    const STRIP_PIECES: usize = 9;

    fn press(button: Button) -> PlayerInputs {
        let mut buttons = Input::EMPTY;
        buttons.begin_frame(button.bit());
        PlayerInputs::single(InputSnapshot {
            buttons,
            ..InputSnapshot::EMPTY
        })
    }

    /// A race on `image` under `rules`, past the countdown, with the HUD's sprite counts with the
    /// race line and without it.
    fn raced(image: &str, rules: RuleSet) -> Option<(oag_raceplay::Race, usize, usize)> {
        let image = oag_testdata::image(image)?;
        let loaded = oag_raceplay::load(&oag_raceplay::Options {
            source: image.display().to_string(),
            class: "VENOM".to_string(),
            mode: oag_race::Mode::Eliminator,
            eliminator_rules: rules,
            seed: Some(1),
            no_effects: true,
            ..oag_raceplay::Options::default()
        })
        .expect("loading a Pulse Eliminator");
        let context = loaded.hud.context().expect("the HUD layout parses");
        let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
        race.tick(&PlayerInputs::none());
        let readout = race.readout();
        let with = oag_hud::draw_list(&context, &readout).sprites.len();
        let without = oag_hud::draw_list(
            &context,
            &oag_hud::Readout {
                race_line: None,
                ..readout
            },
        )
        .sprites
        .len();
        while oag_race::RaceState::thrust_gated(race.core.sim.world.tick) {
            race.tick(&PlayerInputs::none());
        }
        Some((race, with, without))
    }

    fn the_rules_decide_the_race(image: &str) {
        let Some((own, with, without)) = raced(image, RuleSet::Native) else {
            return;
        };
        let readout = own.readout();
        assert!(!readout.score_rows, "Pulse's own Eliminator counts kills");
        assert_eq!(readout.kill_target, 5);
        assert_eq!(with, without, "Pulse's HUD authors no field strip");

        let Some((mut fury, with, without)) = raced(image, RuleSet::Fury) else {
            return;
        };
        let readout = fury.readout();
        assert!(readout.score_rows, "FURY's Eliminator is won on points");
        assert_eq!(readout.kill_target, 200, "HD's Racebox minimum");
        assert_eq!(
            with - without,
            STRIP_PIECES,
            "the strip reaches the draw list"
        );

        fury.tick(&press(Button::Flip));
        assert!(
            fury.core.sim.world.ships[0].physics.flip.active,
            "L1 half-turns the craft under FURY's rules"
        );
        let mut own = own;
        own.tick(&press(Button::Flip));
        assert!(
            !own.core.sim.world.ships[0].physics.flip.active,
            "Pulse's own Eliminator has no flip"
        );
    }

    fn a_craft_facing_back_keeps_its_engine_only_under_fury(image: &str) {
        for (rules, killed) in [(RuleSet::Native, true), (RuleSet::Fury, false)] {
            let Some((mut race, _, _)) = raced(image, rules) else {
                return;
            };
            let body = &mut race.core.sim.world.ships[0].physics.body;
            body.orientation = Quat::from_rotation_y(std::f32::consts::PI) * body.orientation;
            race.tick(&PlayerInputs::none());
            assert_eq!(
                race.core.sim.world.ships[0].physics.wrong_way_kill, killed,
                "{rules:?}"
            );
        }
    }

    #[test]
    #[ignore = "needs a disc image in data/images/"]
    fn fury_rules_play_hds_eliminator_on_pulse_psp() {
        the_rules_decide_the_race("data/images/pulse-psp-eu.chd");
    }

    #[test]
    #[ignore = "needs a disc image in data/images/"]
    fn fury_rules_play_hds_eliminator_on_pulse_ps2() {
        the_rules_decide_the_race("data/images/pulse-ps2-eu.chd");
    }

    #[test]
    #[ignore = "needs a disc image in data/images/"]
    fn fury_drops_the_wrong_way_kill_on_pulse_psp() {
        a_craft_facing_back_keeps_its_engine_only_under_fury("data/images/pulse-psp-eu.chd");
    }
}
