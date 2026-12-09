//! The original driver's rubber band in a race nobody flies reads the field's middle, and in a
//! race a person flies reads that person (`RaceSim::rubber_band_slot`; `docs/gameplay/ai.md`,
//! "A pack band for an embedder"). Pulse, a single race, the original driver flying every
//! opponent as every race with opponents has it.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/pack_reference_ground_truth::/)'
//! ```

use oag_gameplay::{Controller, PlayerInputs};
use oag_raceplay as race;

/// The slots the rubber band read as the player, one per tick over the first `seconds` of
/// racing, with slot 0 flown by a person or not.
fn references(nobody_flies: bool, seconds: u64) -> Option<Vec<usize>> {
    let image = oag_testdata::image("data/images/pulse-psp-usa.chd")?;
    let loaded = race::load_sim(&race::Options {
        source: image.display().to_string(),
        mode: oag_race::Mode::SingleRace,
        seed: Some(1),
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    if nobody_flies {
        race.fly_camera_craft_as(oag_title::demo::CameraCraft::Opponent);
        assert!(race.core.sim.world.controllers[0] == Controller::Watched);
    }
    assert!(
        race.core.sim.use_original_ai(None, 1),
        "the original driver flies"
    );
    let mut seen = Vec::new();
    while race.core.sim.world.tick < oag_race::COUNTDOWN_TICKS + seconds * 60 {
        race.tick(&PlayerInputs::none());
        if race.core.sim.world.tick > oag_race::COUNTDOWN_TICKS {
            seen.push(race.core.sim.rubber_band_slot());
        }
    }
    Some(seen)
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_original_rubber_band_reads_the_pack_only_when_nobody_flies() {
    let Some(person) = references(false, 20) else {
        return;
    };
    assert!(
        person.iter().all(|&slot| slot == 0),
        "with a person in slot 0 the band must read that person"
    );
    let nobody = references(true, 20).expect("the image was there a moment ago");
    let mut distinct = nobody.clone();
    distinct.sort_unstable();
    distinct.dedup();
    println!("no human: the band read slots {distinct:?}");
    assert!(
        distinct.len() > 1 || distinct != [0],
        "with nobody flying the band read slot 0 every tick, not the pack's middle: {distinct:?}"
    );
}
