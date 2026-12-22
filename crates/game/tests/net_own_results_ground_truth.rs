//! What a network joiner's end screens read: the craft of the seat the server gave, not the
//! first person's, on Pulse, HD/Fury and Pure.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not
//! ship. See `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game net_own_results_ground_truth:: --run-ignored all
//! ```

use oag_game::endrace::own::OwnRun;
use oag_raceplay as race;

/// Seat 0's and seat 1's numbers, all different.
const HOST: (u32, u16, [u32; 2]) = (1, 2, [3000, 3100]);
const JOINER: (u32, u16, [u32; 2]) = (4, 7, [2800, 2900]);

fn a_joiner_reads_their_own_craft(image: &str) {
    let Some(image) = oag_testdata::image(image) else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::Eliminator,
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    for (slot, (kills, zone, laps)) in [HOST, JOINER].into_iter().enumerate() {
        let standing = &mut race.core.sim.world.ships[slot].standing;
        standing.kills = kills;
        standing.lap_splits[0] = Some(laps[0]);
        standing.lap_splits[1] = Some(laps[1]);
        race.core.sim.world.race[slot].zone = zone;
    }
    race.set_seat(Some(1));

    let own = OwnRun::of(&race);
    assert_eq!(own.slot, 1);
    assert_eq!(own.standing.kills, JOINER.0, "the loyalty kills");
    assert_eq!(own.zones(), u32::from(JOINER.1), "the zone reached");
    let times: Vec<u32> = own.laps().iter().map(|lap| lap.ticks).collect();
    assert_eq!(times, JOINER.2, "the lap table");
}

#[test]
#[ignore = "needs a disc image"]
fn pulse_reads_the_joiners_own_run() {
    a_joiner_reads_their_own_craft("pulse-psp-eu.chd");
}

#[test]
#[ignore = "needs a disc image"]
fn hd_reads_the_joiners_own_run() {
    a_joiner_reads_their_own_craft("hdfury-ps3-eu-dec.iso");
}

#[test]
#[ignore = "needs a disc image"]
fn pure_reads_the_joiners_own_run() {
    a_joiner_reads_their_own_craft("pure-psp-eu.chd");
}
