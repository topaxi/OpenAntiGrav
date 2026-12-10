//! No opponent is rescued again and again at de Konstruct Black's first jump.
//!
//! `05_Track` forward's ramp (line samples 110-160) climbs to a gap whose far
//! deck a craft at the plan's pace reaches. A craft put back before it (the
//! original's relaunch, `50 + 0.25 *` its last grounded speed) reached the lip
//! at 115-117 units/s on the line moved off the magstrip, struck the far deck's
//! face, landed upside down on the road beneath and was put back at the same
//! crumb by the four-second airborne clock: one craft 12 to 20 times in a race on
//! four of seeds 1-12 (`docs/gameplay/leaving-the-track.md`, "`05_Track`'s
//! climbing jump"). `oag_ai`'s driver now lifts on that run-up when it is too
//! slow to clear (`docs/gameplay/ai.md`, "A put-back craft lifts on Black's
//! ramp").
//!
//! A field of seven at the default level, VENOM, the player's slot parked, three
//! game-minutes; rescues are counted per craft until it finishes. One `#[test]`
//! per seed that looped, so the matrix is the test axis. The default level is not
//! what `ai_dekonstruct_black_ground_truth.rs` races (Ace, five minutes), and its
//! cells never looped, so the claim cannot ride on its pass.
//!
//! `sweep` (`OAG_SWEEP=1`, release) prints every seed's rescues per craft;
//! `OAG_CLASS`, `OAG_SEEDS`, `OAG_TRACK`, `OAG_REVERSED` and `OAG_VERBOSE` (each
//! rescue's tick, line sample and cause) pick what it measures.

use oag_gameplay::PlayerInputs;
use oag_raceplay as race;
use oag_raceplay::catalogue;

/// Three game-minutes: room for each looping craft of the old driver to be put
/// back a dozen times.
const TICKS: u64 = 10_800;

/// The most rescues a craft may take before its finish: the original-driver port
/// over the same seeds peaks at 3 (`docs/gameplay/leaving-the-track.md`).
const MOST_RESCUES: u32 = 3;

fn image() -> Option<std::path::PathBuf> {
    oag_testdata::image("data/images/pulse-psp-usa.chd")
}

fn entry(id: &str, reversed: bool) -> Option<String> {
    let image = image()?;
    let mut archives = oag_pulse::open(&image.display().to_string()).ok()?;
    let blob = archives
        .read_name(oag_pulse::names::GAME_PLUGIN_DEFINITION)
        .ok()?;
    let definition = oag_tables::fexml::expand(&blob).ok()?;
    catalogue::tracks(&definition)
        .into_iter()
        .find(|track| track.location.ends_with(id) && track.reversed == reversed)
        .map(|track| track.entry_name())
}

/// Rescues per slot (slot 0 parked, so always zero), counted until each craft
/// finishes.
fn rescues(id: &str, reversed: bool, class: &str, seed: u64, verbose: bool) -> Option<Vec<u32>> {
    let image = image()?;
    let loaded = race::load_sim(&race::Options {
        source: image.display().to_string(),
        class: class.to_string(),
        mode: oag_race::Mode::SingleRace,
        track: Some(entry(id, reversed)?),
        seed: Some(seed),
        ..race::Options::default()
    })
    .unwrap_or_else(|error| panic!("loading {id} at {class}: {error}"));
    let mut setup = loaded.setup;
    crate::perturb::apply(&mut setup, 0.0);
    let mut race = race::Race::start(setup, oag_raceplay::ViewSetup::headless(), loaded.modules);
    race.core.sim.world.ships[0].active = false;
    let count = race.core.sim.ship_count() as usize;
    let mut counted = vec![0u32; count];
    for tick in 0..TICKS {
        race.tick_sim_only(&PlayerInputs::none());
        for (slot, counted) in counted.iter_mut().enumerate().skip(1) {
            let ship = &race.core.sim.world.ships[slot];
            let now = race.core.sim.respawns_of(slot);
            if now != *counted && !ship.standing.finished() {
                *counted = now;
                if verbose {
                    println!(
                        "rescue seed {seed} slot {slot} tick {tick} sample {} cause {:?} n {now}",
                        ship.driver.index,
                        race.core.sim.last_respawn_cause_of(slot)
                    );
                }
            }
        }
    }
    Some(counted)
}

fn check(seed: u64) {
    let Some(counted) = rescues("05_Track", false, "VENOM", seed, false) else {
        return;
    };
    let worst = counted.iter().copied().max().unwrap_or(0);
    assert!(
        worst <= MOST_RESCUES,
        "seed {seed}: a craft was rescued {worst} times (per slot {counted:?}); \
         a put-back craft is looping on the first jump's ramp"
    );
}

#[test]
#[ignore = "needs a Pulse disc image; run with `just test-data`"]
fn venom_seed_6() {
    check(6);
}

#[test]
#[ignore = "needs a Pulse disc image; run with `just test-data`"]
fn venom_seed_7() {
    check(7);
}

#[test]
#[ignore = "needs a Pulse disc image; run with `just test-data`"]
fn venom_seed_11() {
    check(11);
}

#[test]
#[ignore = "needs a Pulse disc image; run with `just test-data`"]
fn venom_seed_12() {
    check(12);
}

#[test]
#[ignore = "scratch sweep; OAG_SWEEP=1"]
fn sweep() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let class = std::env::var("OAG_CLASS").unwrap_or_else(|_| "VENOM".into());
    let id = std::env::var("OAG_TRACK").unwrap_or_else(|_| "05_Track".into());
    let reversed = std::env::var_os("OAG_REVERSED").is_some();
    let verbose = std::env::var_os("OAG_VERBOSE").is_some();
    let seeds: Vec<u64> = std::env::var("OAG_SEEDS").map_or_else(
        |_| (1..=12).collect(),
        |s| s.split(',').filter_map(|x| x.parse().ok()).collect(),
    );
    let mut total = 0;
    for seed in seeds {
        let Some(counted) = rescues(&id, reversed, &class, seed, verbose) else {
            return;
        };
        let sum: u32 = counted.iter().sum();
        total += sum;
        let worst = counted.iter().copied().max().unwrap_or(0);
        println!("{id} {class} seed {seed}: total {sum} max {worst} per slot {counted:?}");
    }
    println!("{id} {class} total {total}");
}
