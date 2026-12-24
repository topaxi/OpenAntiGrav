//! The craft effects of a Pulse race are the same vertices with and without the `view` feature:
//! one committed digest, asserted by both builds. `#[ignore]`d: needs the disc image.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --test fx_ground_truth --run-ignored all
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --no-default-features --features fx \
//!     --test fx_ground_truth --run-ignored all
//! ```
//!
//! With `view` the race is loaded as the desktop loads it, nozzles off its liveries. Without
//! it the test does what a port does: [`Race::set_nozzle`] from each hull's own locator.

use oag_core::math::Vec3;
use oag_fx::exhaust::{TrailHead, TrailLaw};
use oag_gameplay::PlayerInputs;
use oag_raceplay::{Options, Race};
use sha2::{Digest as _, Sha256};

/// Past the countdown and well into the first lap, over a speed pad or two.
const TICKS: u64 = 1_200;

const EXHAUST_DIGEST: &str = "822ff5b7a1fb4d216f83770ab04be35293801fd27b5652925ca2918f135997c4";

fn options(source: String) -> Options {
    Options {
        source,
        mode: oag_race::Mode::SingleRace,
        track: Some(r"Data\Environments\16_Track\track.vex".to_string()),
        opponents: true,
        weapons_override: Some(false),
        no_overrides: true,
        seed: Some(1),
        ..Options::default()
    }
}

#[cfg(feature = "view")]
fn started(options: &Options) -> Race {
    let loaded = oag_raceplay::load(options).expect("loading");
    Race::start(loaded.setup, loaded.view, loaded.modules)
}

#[cfg(not(feature = "view"))]
fn started(options: &Options) -> Race {
    let loaded = oag_raceplay::load_sim(options).expect("loading");
    let view = oag_raceplay::ViewSetup::headless_on(options, &loaded.circuit);
    let teams = loaded.setup.slot_teams.clone();
    let mut race = Race::start(loaded.setup, view, loaded.modules);
    let mut disc =
        oag_source::title::open_source(&options.source, Vec::new(), Vec::new()).expect("opening");
    for (slot, team) in teams.iter().enumerate() {
        let blob = disc
            .archives
            .read_name(&format!(r"Data\Ships\{team}\Ship.vex"))
            .expect("hull");
        let nozzle = oag_mesh::locators::engine_flare(&blob).map(|(position, _)| position);
        race.set_nozzle(slot, nozzle);
    }
    race
}

/// The flare quad and ribbon of every craft in the world this tick, fed to `digest`.
/// Returns how many vertices, and whether any craft's boost was running.
fn feed(race: &Race, digest: &mut Sha256) -> (usize, bool) {
    let (mut vertices, mut boosting) = (0, false);
    let mut trail = Vec::new();
    for slot in 0..race.core.sim.world.ship_count as usize {
        let exhaust = race.exhaust_of(slot);
        boosting |= exhaust.boost_timer() > 0.0;
        let Some(nozzle) = race.nozzle_of(slot) else {
            continue;
        };
        let flare = exhaust.vertices(nozzle, Vec3::X, Vec3::Y);
        trail.clear();
        let head = TrailHead {
            position: nozzle,
            alpha: 1.0,
        };
        exhaust.extend_trail_vertices(
            &mut trail,
            Some(head),
            Vec3::X,
            Vec3::Y,
            TrailLaw::for_ps2(false),
        );
        vertices += flare.len() + trail.len();
        digest.update(format!("{flare:?}{trail:?}"));
    }
    (vertices, boosting)
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_races_exhaust_is_the_same_vertices_with_and_without_the_view() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let mut race = started(&options(image.display().to_string()));
    race.core.sim.set_autopilot(true);
    let mut digest = Sha256::new();
    let (mut vertices, mut boosted) = (0, 0);
    for _ in 0..TICKS {
        race.tick(&PlayerInputs::none());
        let (count, boosting) = feed(&race, &mut digest);
        vertices += count;
        boosted += u64::from(boosting);
    }
    assert!(vertices > 100_000, "the ribbons filled: {vertices}");
    assert!(
        boosted > 0,
        "no craft was boosted, so no trigger is covered"
    );
    let digest: String = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        digest,
        EXHAUST_DIGEST,
        "state hash {:?}",
        race.core.sim.state_hash()
    );
}
