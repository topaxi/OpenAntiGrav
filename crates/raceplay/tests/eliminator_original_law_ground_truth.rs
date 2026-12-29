//! A score Eliminator's opponents on the original's driver spend by the original's weapon law
//! alone: no hold and no stale time of ours, no pad seeking and no pack (`oag_raceplay`'s
//! `score_pace`, `docs/gameplay/race-modes.md`, "The original driver takes no pace term").
//!
//! **`#[ignore]`d and never run in CI.** It needs the disc images.

use oag_gameplay::PlayerInputs;
use oag_raceplay::{FireLaw, PadSeeking};

/// The Hard rung's hold, ticks: under our terms no opponent spends a pickup sooner.
const HOLD_TICKS: u32 = oag_raceplay::score_pace::HARD_HOLD_SECONDS * 60;

/// Two game-minutes of an Elite Eliminator, far enough for every opponent to take a pickup.
const TICKS: u32 = 60 * 120;

/// Flies `source`'s Elite score Eliminator on the original's driver and counts how many of the
/// pickups its opponents spent went within [`HOLD_TICKS`] of taking them, while racing throughout. A Cannon is left
/// out: its rounds leave from the trigger, which our hold never gated.
fn check(source: &std::path::Path) {
    let difficulty = oag_ai::Difficulty::Elite;
    let loaded = oag_raceplay::load_sim(&oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::Eliminator,
        difficulty,
        seed: Some(1),
        ribbon: true,
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading a score Eliminator");
    assert!(loaded.setup.score_law.is_some(), "won on points");
    let mut race = oag_raceplay::Race::start(
        loaded.setup,
        oag_raceplay::ViewSetup::headless(),
        loaded.modules,
    );
    assert!(
        race.core.sim.use_original_ai(None, difficulty.level()),
        "the original driver flies"
    );
    assert_eq!(race.core.sim.fire_law(), FireLaw::Original);
    assert_eq!(race.core.sim.pad_seeking(), PadSeeking::Off);
    race.core.sim.set_autopilot(true);
    let count = race.core.sim.world.ship_count as usize;
    let mut held_since: Vec<Option<(u32, oag_tables::weapons::Weapon)>> = vec![None; count];
    let mut early = 0;
    let mut spent = 0;
    for tick in 0..TICKS {
        race.tick_sim_only(&PlayerInputs::none());
        for slot in 1..count {
            let ship = &race.core.sim.world.ships[slot];
            let racing = ship.physics.craft_state == oag_physics::CraftState::Racing;
            match (held_since[slot], ship.pickup.weapon) {
                _ if !racing => held_since[slot] = None,
                (None, Some(weapon)) => held_since[slot] = Some((tick, weapon)),
                (Some((since, weapon)), None) => {
                    if weapon != oag_tables::weapons::Weapon::Cannon {
                        spent += 1;
                        early += u32::from(tick - since < HOLD_TICKS);
                    }
                    held_since[slot] = None;
                }
                _ => {}
            }
            assert_eq!(race.core.sim.eliminator_pack_scale(slot), 1.0);
        }
    }
    // Not `early > 0`: a slot refilled on the tick it empties keeps its clock, so a few spends
    // fall short of the hold with it on.
    assert!(
        early * 2 > spent,
        "only {early} of {spent} pickups were spent within {HOLD_TICKS} ticks: our hold binds them"
    );
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn an_hd_opponent_on_the_original_driver_is_not_held_back() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    check(&image);
}

#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_2048_opponent_on_the_original_driver_is_not_held_back() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    check(&source);
}

#[test]
#[ignore = "needs the extracted package under data/extracted/ps4/"]
fn an_omega_opponent_on_the_original_driver_is_not_held_back() {
    let Some(source) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    check(&source);
}
