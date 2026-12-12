//! The original's opponent never arms a barrel roll: it reads no pad block, and the roll gesture
//! reads nothing else (`docs/gameplay/ai.md`, "The original's opponents never roll").
//!
//! Chenghou with Pure's craft is the circuit where the driver's own stick used to arm about nine
//! rolls a craft a race, 54 of its shield.

use oag_gameplay::PlayerInputs;
use oag_raceplay as race;

const TICKS: u64 = 4_000;

fn rolls_armed(original: bool) -> Option<u32> {
    let pure = oag_testdata::image("data/images/pure-psp-usa.chd")?;
    let loaded = race::load_sim(&race::Options {
        source: pure.display().to_string(),
        class: "PHANTOM".into(),
        mode: oag_race::Mode::SingleRace,
        difficulty: oag_ai::Difficulty::Elite,
        track: Some(r"Data\Environments\04_Chenghou_Project\track.vex".into()),
        seed: Some(1),
        craft_source: Some(pure.display().to_string()),
        weapons_override: Some(false),
        ..race::Options::default()
    })
    .expect("load");
    let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    if original {
        assert!(race.core.sim.use_original_ai(None, 3), "original driver");
    }
    let player = race.core.sim.world.human_slots().next().unwrap_or(0);
    let count = race.core.sim.ship_count() as usize;
    for _ in 0..TICKS {
        race.tick_sim_only(&PlayerInputs::none());
    }
    let sim = &race.core.sim;
    Some(
        (0..count)
            .filter(|s| *s != player)
            .map(|s| sim.rolls_armed_of(s))
            .sum(),
    )
}

#[test]
fn the_original_driver_arms_no_roll_from_its_stick() {
    let Some(rolls) = rolls_armed(true) else {
        return;
    };
    assert_eq!(rolls, 0, "the original's opponents roll {rolls} times");
}
