//! A Novice field flies slower than an Elite one on a Pure circuit raced with Pulse craft
//! under the original driver, as it does on Pulse's own circuits.
//!
//! The original driver's skill follows its tables' source, the craft's title
//! (`docs/gameplay/ai.md`, "The original driver's skill off a circuit that authors none").
//! Both fields call `use_original_ai(None, 1)`, so the pack-shuffle level is the same and the
//! skill the craft's `AIRaceStats` read picks out is the only thing that differs between them.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not
//! ship. See `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! just test-data
//! ```

use oag_gameplay::{InputSnapshot, PlayerInputs};
use oag_raceplay as race;

const SEEDS: [u64; 4] = [1, 2, 3, 4];
/// Laps each opponent flies before a run stops; the lap time is the claim.
const LAPS: u32 = 2;
const CAP_TICKS: u64 = 14_000;
const LEVEL: usize = 1;

/// The mean lap, in seconds, of every opponent over one race, and the shield at the end of the
/// run (kept apart from any per-lap figure).
struct Fly {
    mean_lap: f32,
    laps: usize,
    end_shield: f32,
}

fn fly(
    source: &str,
    craft: Option<&str>,
    track: &str,
    difficulty: oag_ai::Difficulty,
    seed: u64,
) -> Fly {
    let loaded = race::load_sim(&race::Options {
        source: source.to_string(),
        craft_source: craft.map(str::to_string),
        class: "VENOM".to_string(),
        track: Some(track.to_string()),
        difficulty,
        seed: Some(seed),
        mode: oag_race::Mode::SingleRace,
        weapons_override: Some(false),
        ..race::Options::default()
    })
    .expect("the race loads");
    let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    assert!(
        race.core.sim.use_original_ai(None, LEVEL),
        "the original driver flies"
    );
    let parked = PlayerInputs::single(InputSnapshot::new());
    let count = race.core.sim.ship_count() as usize;
    let player = race.core.sim.world.human_slots().next().unwrap_or(0);
    let opponents: Vec<usize> = (0..count).filter(|&s| s != player).collect();
    let mut lap = vec![0u32; count];
    let mut started = vec![0u64; count];
    let mut laps = Vec::new();
    for tick in 1..=CAP_TICKS {
        race.tick_sim_only(&parked);
        for &slot in &opponents {
            let now = race.core.sim.world.ships[slot].standing.lap;
            if now != lap[slot] {
                if lap[slot] > 0 {
                    laps.push(tick - started[slot]);
                }
                lap[slot] = now;
                started[slot] = tick;
            }
        }
        if opponents.iter().all(|&s| lap[s] > LAPS) {
            break;
        }
    }
    let n = opponents.len() as f32;
    let end_shield = opponents
        .iter()
        .map(|&s| race.core.sim.world.ships[s].physics.shield / n)
        .sum();
    Fly {
        mean_lap: laps.iter().sum::<u64>() as f32 / laps.len().max(1) as f32 / 60.0,
        laps: laps.len(),
        end_shield,
    }
}

/// `(novice, elite)` mean laps per seed.
fn board(label: &str, source: &str, craft: Option<&str>, track: &str) -> (Vec<f32>, Vec<f32>) {
    let mut rows = [Vec::new(), Vec::new()];
    for (i, difficulty) in [oag_ai::Difficulty::Novice, oag_ai::Difficulty::Elite]
        .into_iter()
        .enumerate()
    {
        for seed in SEEDS {
            let run = fly(source, craft, track, difficulty, seed);
            println!(
                "ROW {label} {difficulty:?} seed {seed}: mean lap {:.2} s over {} laps, \
                 end-of-run shield {:.1}",
                run.mean_lap, run.laps, run.end_shield
            );
            assert!(run.laps >= 4, "{label}: opponents must complete laps");
            rows[i].push(run.mean_lap);
        }
    }
    let [novice, elite] = rows;
    (novice, elite)
}

fn mean(v: &[f32]) -> f32 {
    v.iter().sum::<f32>() / v.len() as f32
}

fn spread(v: &[f32]) -> f32 {
    v.iter().copied().fold(f32::MIN, f32::max) - v.iter().copied().fold(f32::MAX, f32::min)
}

/// The Novice field's mean lap minus the Elite field's, and the larger seed spread of the two.
fn gap(label: &str, source: &str, craft: Option<&str>, track: &str) -> (f32, f32) {
    let (novice, elite) = board(label, source, craft, track);
    let gap = mean(&novice) - mean(&elite);
    let noise = spread(&novice).max(spread(&elite));
    println!("GAP {label}: novice - elite {gap:.2} s, seed spread {noise:.2} s");
    (gap, noise)
}

#[test]
#[ignore = "needs the Pure and Pulse discs"]
fn a_pure_circuit_novice_field_with_pulse_craft_is_slower_than_an_elite_one() {
    let Some(pure) =
        oag_testdata::image("pure-psp-eu.chd").or_else(|| oag_testdata::image("pure-psp-usa.chd"))
    else {
        return;
    };
    let Some(pulse) = oag_testdata::image("pulse-psp-usa.chd") else {
        return;
    };
    let (gap, noise) = gap(
        "pure/sebenco",
        &pure.display().to_string(),
        Some(&pulse.display().to_string()),
        r"Data\Environments\10_Sebenco_Climb\track.vex",
    );
    assert!(
        gap > noise,
        "Novice mean lap is slower than Elite's by {gap:.2} s, seed spread {noise:.2} s"
    );
}

#[test]
#[ignore = "needs the Pulse disc"]
fn a_pulse_circuit_novice_field_is_slower_than_an_elite_one() {
    let Some(pulse) = oag_testdata::image("pulse-psp-usa.chd") else {
        return;
    };
    let (gap, noise) = gap(
        "pulse/05_Track",
        &pulse.display().to_string(),
        None,
        r"Data\Environments\05_Track\track.vex",
    );
    // The reference: Pulse's own circuits author a curve per circuit and class, and a seed moves
    // the grid, so its seed spread is wider than the gap here; the sign is what carries over.
    assert!(
        gap > 0.0,
        "Novice mean lap is slower than Elite's by {gap:.2} s (seed spread {noise:.2} s)"
    );
}

/// Each class's `SkillScaleValue` at `rung` on every circuit Pulse's `FEData.wad` carries a
/// `stats.xml` with a curve for, read here apart from the loader.
fn pulse_band(pulse: &str, class: oag_tables::handling::SpeedClass, rung: usize) -> (f32, f32) {
    let spec = oag_assets::source::archive_spec(pulse, oag_pulse::archives::FEDATA);
    let mut archive = oag_assets::Archive::open(&spec).expect("FEData.wad");
    let mut values = Vec::new();
    for n in 1..=24 {
        for name in ["stats.xml", "stats_reversed.xml"] {
            let entry = format!(r"Data\Environments\{n:02}_Track\{name}");
            let Ok(blob) = archive.read_name(&entry) else {
                continue;
            };
            let stats = oag_tables::track_stats::from_blob(&blob).expect("stats.xml parses");
            if stats.authors_skill_levels {
                values.push(stats.skill_curve(class)[rung]);
            }
        }
    }
    assert!(values.len() >= 12, "Pulse's circuits author their curves");
    (
        values.iter().copied().fold(f32::MAX, f32::min),
        values.iter().copied().fold(f32::MIN, f32::max),
    )
}

/// The ambient skill a race on `track` resolves for `class` at `difficulty`.
fn ambient_skill(
    source: &str,
    craft: &str,
    track: &str,
    class: &str,
    difficulty: oag_ai::Difficulty,
) -> f32 {
    race::load_sim(&race::Options {
        source: source.to_string(),
        craft_source: Some(craft.to_string()),
        class: class.to_string(),
        track: Some(track.to_string()),
        difficulty,
        mode: oag_race::Mode::SingleRace,
        weapons_override: Some(false),
        ..race::Options::default()
    })
    .expect("the race loads")
    .setup
    .finished_thrust
    .expect("Pulse's AIRaceStats read")
    .skill
}

/// Pulse craft on a Pure circuit, which authors no `SkillLevels`, race each rung inside the band
/// Pulse's own circuits author for that class, not the parser's flat `1`, `2`, `3`: Pulse's
/// Phantom Easy runs from `-7.4` to `-1.4`, so a field at `1.0` there outran every Pulse
/// circuit's Easy (`docs/gameplay/ai.md`, "The original driver's skill off a circuit that authors
/// none").
#[test]
#[ignore = "needs the Pure and Pulse discs"]
fn a_pure_circuit_in_pulse_craft_races_inside_pulses_own_skill_band() {
    let Some(pure) =
        oag_testdata::image("pure-psp-eu.chd").or_else(|| oag_testdata::image("pure-psp-usa.chd"))
    else {
        return;
    };
    let Some(pulse) = oag_testdata::image("pulse-psp-usa.chd") else {
        return;
    };
    let (pure, pulse) = (pure.display().to_string(), pulse.display().to_string());
    let track = r"Data\Environments\10_Sebenco_Climb\track.vex";
    for (class, speed) in [
        ("PHANTOM", oag_tables::handling::SpeedClass::PHANTOM),
        ("VENOM", oag_tables::handling::SpeedClass::VENOM),
    ] {
        let mut previous = f32::MIN;
        for (rung, difficulty) in [
            oag_ai::Difficulty::Novice,
            oag_ai::Difficulty::Skilled,
            oag_ai::Difficulty::Ace,
        ]
        .into_iter()
        .enumerate()
        {
            let skill = ambient_skill(&pure, &pulse, track, class, difficulty);
            let (lo, hi) = pulse_band(&pulse, speed, rung);
            println!("{class} {difficulty:?}: skill {skill:.2}, Pulse's band [{lo:.2}, {hi:.2}]");
            assert!(
                (lo..=hi).contains(&skill),
                "{class} {difficulty:?} races skill {skill:.2} on Sebenco Climb, outside the \
                 [{lo:.2}, {hi:.2}] Pulse's own circuits author"
            );
            assert!(skill > previous, "{class}: each rung races a higher skill");
            previous = skill;
        }
    }
}
