//! Every title's opponents fire on Pulse's law under the original driver, on a
//! real disc, and on this project's under ours (the law follows the driver,
//! ADR-0110); an opponent the original driver flies spends what it picks up.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^fire_law_inherit_ground_truth::/)'
//! ```
//!
//! The maintainer's rule (2026-10-03): a title with no measured law of its
//! own runs Pulse's, never this project's chosen fallback. HD, Omega and 2048
//! each ship a `WeaponAIstats.xml` (`docs/gameplay/ai.md`), so each runs
//! `oag_ai::weapon_ai` on its own odds: Pulse and Pure on Pulse's terms, HD on
//! its own (`docs/ghidra/functions/ps3-hdfury-eu/weapon-ai-fire.md`), 2048 and
//! Omega on HD's, **inherited, decision code unread there.** The loader report
//! names which terms a race runs, and this test asserts it. Dropping a title's `Weapons::ai` falls back to
//! `FireLaw::Ours` and fails here.
//!
//! Each title's single race then flies two minutes under the original driver
//! (`RaceSim::use_original_ai`, what every campaign and race box race with
//! opponents runs) and counts the projectiles opponents put in the air. Until
//! 2026-10-19 that was **zero on all five titles**: the original branch never
//! advanced `oag_ai::Driver`'s noise phase, so every craft rolled one constant
//! number all race and held its first pickup to the flag
//! (`oag_ai::Driver::attend`, `docs/gameplay/ai.md`).
//!
//! The same flight counts the Shields opponents raise, which was zero on every
//! title until the Shield got its own setup (`oag_ai::weapon_ai::Setup::Shield`,
//! `docs/ghidra/functions/psp-pulse-usa/weapon-ai.md`, "The Shield setup").

use oag_gameplay::PlayerInputs;
use oag_raceplay as race;
use oag_raceplay::FireLaw;

fn started(source: String, mode: oag_race::Mode, terms: &str) -> race::Race {
    let loaded = race::load_sim(&race::Options {
        source,
        mode,
        seed: Some(1),
        ..race::Options::default()
    })
    .expect("loading the race");
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.contains("opponents fire on its odds")
                && line.contains(&format!("{terms}'s decision terms"))),
        "no weapon-AI line naming {terms}'s terms in the loader report: {:#?}",
        loaded.report
    );
    race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules)
}

/// Seconds of racing after the green light [`opponents_fire_under_the_original_driver`]
/// flies. Two minutes: the slowest title measured (Pure) put 38 projectiles
/// up in four.
const SECONDS: u64 = 120;

/// What the field did in [`SECONDS`] of a race.
struct Flown {
    /// Projectiles opponents launched.
    fired: u32,
    /// The drain cadence of every opponent LeachBeam that came up (`true` for
    /// once a trip).
    beams: Vec<bool>,
    /// Shields opponents raised: rising edges of their running Shield.
    shields: u32,
    /// Pickups opponents were granted: an empty slot filling.
    granted: u32,
}

/// Flies `race`, already handed to the original driver, with the player parked.
fn opponents_fire_under_the_original_driver(mut race: race::Race) -> Flown {
    let count = usize::from(race.core.sim.ship_count());
    let mut held = vec![0usize; count];
    let mut fired = 0;
    let mut beams = Vec::new();
    let mut was_up = false;
    let mut shielded = vec![false; count];
    let mut shields = 0;
    let mut holding = vec![false; count];
    let mut granted = 0;
    while race.core.sim.world.tick < oag_race::COUNTDOWN_TICKS + SECONDS * 60 {
        race.tick(&PlayerInputs::none());
        let beam = race.core.sim.world.leach_beams[0];
        if let Some(beam) = beam
            && beam.owner != 0
            && !was_up
        {
            beams.push(beam.trip.is_some());
        }
        was_up = beam.is_some();
        let mut owned = vec![0usize; count];
        for projectile in &race.core.sim.world.projectiles.slots {
            let owner = usize::from(projectile.owner);
            if projectile.kind.is_some() && owner < count {
                owned[owner] += 1;
            }
        }
        for slot in 1..count {
            fired += owned[slot].saturating_sub(held[slot]) as u32;
            held[slot] = owned[slot];
            let up = race.core.sim.world.ships[slot].physics.shield_pickup_timer > 0.0;
            shields += u32::from(up && !shielded[slot]);
            shielded[slot] = up;
            let full = race.core.sim.world.ships[slot].pickup.weapon.is_some();
            granted += u32::from(full && !holding[slot]);
            holding[slot] = full;
        }
    }
    Flown {
        fired,
        beams,
        shields,
        granted,
    }
}

/// One title, one mode: a race load each, which is most of a 2048 test's time, so the
/// modes are the test axis rather than a loop. A single race also flies.
///
/// Every opponent LeachBeam drains on its title's cadence
/// (`oag_title::weapons::Weapons::leach_drain`): once a ball trip on HD, 2048
/// and Omega, every tick on Pulse.
fn fires_original(source: String, mode: oag_race::Mode, per_trip: bool, terms: &str) {
    let fly_eliminator = source.contains("ps4");
    let mut race = started(source, mode, terms);
    // The law follows the driver (ADR-0110): this project's until the original's
    // takes the field, the original's after.
    assert_eq!(
        race.core.sim.fire_law(),
        FireLaw::Ours,
        "{mode:?}: our driver flies"
    );
    assert!(
        race.core.sim.use_original_ai(None, 1),
        "the original driver flies"
    );
    assert_eq!(race.core.sim.fire_law(), FireLaw::Original, "{mode:?}");
    if mode == oag_race::Mode::SingleRace || fly_eliminator {
        let Flown {
            fired,
            beams,
            shields,
            granted,
        } = opponents_fire_under_the_original_driver(race);
        println!(
            "{mode:?} opponent projectiles in {SECONDS} s: {fired}, opponent beams (per trip): {beams:?}, opponent shields raised: {shields}, opponent pickups granted: {granted}"
        );
        assert!(fired > 0, "no opponent fired in {SECONDS} s");
        // `WeaponAi_ScoreShield`'s fire index (`oag_ai::weapon_ai::SHIELD_FIRE_INDEX`):
        // before it an opponent absorbed every Shield it held and raised none.
        assert!(shields > 0, "no opponent raised a Shield in {SECONDS} s");
        assert!(
            beams.iter().all(|&beam| beam == per_trip),
            "a LeachBeam on the wrong cadence: {beams:?}"
        );
    }
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_pulse_single_race_fires_on_the_original_law() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    fires_original(
        image.display().to_string(),
        oag_race::Mode::SingleRace,
        false,
        "Pulse",
    );
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_pure_single_race_fires_on_the_original_law() {
    let Some(image) = oag_testdata::image("data/images/pure-psp-usa.chd") else {
        return;
    };
    fires_original(
        image.display().to_string(),
        oag_race::Mode::SingleRace,
        false,
        "Pulse",
    );
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_hd_single_race_fires_on_the_original_law() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    fires_original(
        image.display().to_string(),
        oag_race::Mode::SingleRace,
        true,
        "HD",
    );
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_hd_eliminator_fires_on_the_original_law() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    fires_original(
        image.display().to_string(),
        oag_race::Mode::Eliminator,
        true,
        "HD",
    );
}

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn a_2048_single_race_fires_on_the_original_law() {
    let Some(path) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    fires_original(
        path.display().to_string(),
        oag_race::Mode::SingleRace,
        true,
        "Omega",
    );
}

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn a_2048_eliminator_fires_on_the_original_law() {
    let Some(path) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    fires_original(
        path.display().to_string(),
        oag_race::Mode::Eliminator,
        true,
        "Omega",
    );
}

#[test]
#[ignore = "needs the extracted Omega packages in data/extracted/ps4/"]
fn an_omega_single_race_fires_on_the_original_law() {
    let Some(path) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    fires_original(
        path.display().to_string(),
        oag_race::Mode::SingleRace,
        true,
        "Omega",
    );
}

#[test]
#[ignore = "needs the extracted Omega packages in data/extracted/ps4/"]
fn an_omega_eliminator_fires_on_the_original_law() {
    let Some(path) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    fires_original(
        path.display().to_string(),
        oag_race::Mode::Eliminator,
        true,
        "Omega",
    );
}
