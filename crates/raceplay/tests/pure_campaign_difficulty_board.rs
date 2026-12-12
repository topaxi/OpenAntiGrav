//! A scratch board: how far the original driver's field sits from a fixed player reference, per
//! difficulty and class, on Pure's circuits raced with Pulse craft against Pulse's own circuits.
//!
//! The reference is the circuit's own time-trial benchmark, `<RaceTimes>[class]` from its
//! `stats.xml` over the title's time-trial laps: Pulse's `RECORD` target and Pure's gold time,
//! each a designer's figure for a player in that circuit's own craft. The gap is the field's
//! fastest opponent's mean lap over that reference lap, minus one.
//!
//! **A sweep that only prints**: `#[ignore]`d and returns at once unless `OAG_SWEEP` is set.
//!
//! ```sh
//! OAG_SWEEP=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/pure_campaign_difficulty_board::/)' --no-capture
//! ```

use oag_gameplay::{InputSnapshot, PlayerInputs};
use oag_raceplay as race;
use oag_tables::handling::SpeedClass;
use oag_tables::race_campaign::{Difficulty, Mode};
use oag_tables::track_stats::{self, TrackStats};

const SEEDS: [u64; 3] = [1, 2, 3];
const LAPS: u32 = 2;
const CAP_TICKS: u64 = 16_000;
const CLASSES: [&str; 2] = ["VENOM", "PHANTOM"];
const RUNGS: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard];

fn sweep() -> bool {
    std::env::var_os("OAG_SWEEP").is_some()
}

fn pulse() -> Option<String> {
    oag_testdata::image("pulse-psp-usa.chd").map(|p| p.display().to_string())
}

fn pure() -> Option<String> {
    oag_testdata::image("pure-psp-eu.chd")
        .or_else(|| oag_testdata::image("pure-psp-usa.chd"))
        .map(|p| p.display().to_string())
}

const PULSE_TWELVE: [&str; 12] = [
    "01", "02", "03", "04", "05", "06", "07", "09", "10", "13", "14", "16",
];

fn pulse_stats(image: &str, dir: &str) -> TrackStats {
    let spec = oag_assets::source::archive_spec(image, oag_pulse::archives::FEDATA);
    let mut archive = oag_assets::Archive::open(&spec).expect("FEData.wad");
    let blob = archive
        .read_name(&format!(r"Data\Environments\{dir}\stats.xml"))
        .expect("stats.xml");
    track_stats::from_blob(&blob).expect("parse")
}

fn pulse_cells(image: &str) -> Vec<oag_tables::race_campaign::Cell> {
    let spec = format!("{image}:{}", oag_pulse::archives::DATA);
    let mut archive = oag_assets::Archive::open(&spec).expect("Data.wad");
    let mut cells = Vec::new();
    for index in 0..oag_pulse::campaign::GRID_COUNT {
        let blob = archive
            .read_name(&oag_pulse::campaign::entry_name(index))
            .expect("grid");
        cells.extend(
            oag_tables::race_campaign::from_blob(&blob)
                .expect("grid parses")
                .cells,
        );
    }
    cells
}

fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

/// Pulse's own curves over its 12 circuits, and what its own campaign's race cells resolve to.
#[test]
#[ignore = "a sweep that prints; needs the Pulse disc"]
fn census() {
    if !sweep() {
        return;
    }
    let Some(image) = pulse() else {
        return;
    };
    for class in ["VENOM", "FLASH", "RAPIER", "PHANTOM"] {
        let speed = SpeedClass::named(class).unwrap();
        let mut per_rung: [Vec<f32>; 3] = Default::default();
        for dir in PULSE_TWELVE {
            let curve = pulse_stats(&image, &format!("{dir}_Track")).skill_curve(speed);
            println!("CURVE {class} {dir}_Track {curve:?}");
            for r in 0..3 {
                per_rung[r].push(curve[r]);
            }
        }
        let med: Vec<f32> = per_rung.iter().map(|v| median(v.clone())).collect();
        println!("MEDIAN CURVE {class} {med:?}");
    }
    let cells = pulse_cells(&image);
    let mut resolved: std::collections::BTreeMap<(String, usize), Vec<f32>> = Default::default();
    let mut positions: std::collections::BTreeMap<(String, usize), Vec<f32>> = Default::default();
    for cell in &cells {
        if matches!(cell.mode, Mode::TimeTrial | Mode::SpeedLap) {
            println!(
                "TT {} {:?} {:?} {} laps {:?}: gold {} silver {} bronze {}",
                cell.name,
                cell.mode,
                cell.track,
                cell.class,
                cell.laps,
                cell.gold,
                cell.silver,
                cell.bronze
            );
        }
        if !matches!(cell.mode, Mode::Race | Mode::Tournament | Mode::Head2Head) {
            continue;
        }
        let Some(track) = cell
            .track
            .clone()
            .or_else(|| cell.tournament_tracks.first().cloned())
        else {
            continue;
        };
        let Some(class) = cell.speed_class() else {
            continue;
        };
        let dir = track.trim_end_matches("_reversed").to_string();
        let Some(stats) = std::panic::catch_unwind(|| pulse_stats(&image, &dir)).ok() else {
            println!("CELL {} {track}: no stats", cell.name);
            continue;
        };
        for (r, rung) in RUNGS.into_iter().enumerate() {
            let Some(t) = cell.skill_for_difficulty(rung) else {
                continue;
            };
            let s = track_stats::resolve_skill_scale(cell, rung, Some(&stats)).unwrap();
            let key = (class.as_str().to_string(), r);
            positions.entry(key.clone()).or_default().push(t);
            resolved.entry(key).or_default().push(s);
            println!(
                "CELL {} {:?} {track} {} {rung:?}: t {t:.2} skill {s:.2}",
                cell.name,
                cell.mode,
                class.as_str()
            );
        }
    }
    for ((class, r), v) in &resolved {
        let t = &positions[&(class.clone(), *r)];
        let lo = v.iter().copied().fold(f32::MAX, f32::min);
        let hi = v.iter().copied().fold(f32::MIN, f32::max);
        println!(
            "CAMPAIGN {class} rung {r}: {} cells, t median {:.2}, skill median {:.2} [{lo:.2}, {hi:.2}]",
            v.len(),
            median(t.clone()),
            median(v.clone())
        );
    }
}

/// Each rung's median `SkillScaleValue` for `class` over Pulse's twelve circuits.
fn median_curve(image: &str, class: SpeedClass) -> [f32; 3] {
    let curves: Vec<[f32; 3]> = PULSE_TWELVE
        .iter()
        .map(|dir| pulse_stats(image, &format!("{dir}_Track")).skill_curve(class))
        .collect();
    std::array::from_fn(|r| median(curves.iter().map(|c| c[r]).collect()))
}

struct Fly {
    /// The fastest opponent's mean lap, seconds.
    best_lap: f32,
    /// Every opponent's mean lap, seconds.
    field_lap: f32,
    laps: usize,
    end_shield: f32,
    /// Opponents' shield at the start, mean.
    start_shield: f32,
    /// Shield lost over each opponent's lap, start line to finish line: the mean over every
    /// opponent lap, and the worst one.
    lap_loss: (f32, f32),
    /// With the ghost in the player's slot: its finish minus the first opponent's, seconds
    /// (positive: the field won), and its place among all.
    ghost_behind: Option<(f32, usize)>,
    /// Rescues of the ghost in the player's slot.
    ghost_respawns: u32,
}

fn fly(
    source: &str,
    craft: Option<&str>,
    track: &str,
    class: &str,
    skill: Option<f32>,
    level: usize,
    seed: u64,
) -> Fly {
    let loaded = race::load_sim(&race::Options {
        source: source.to_string(),
        craft_source: craft.map(str::to_string),
        class: class.to_string(),
        track: Some(track.to_string()),
        seed: Some(seed),
        difficulty: [
            oag_ai::Difficulty::Novice,
            oag_ai::Difficulty::Skilled,
            oag_ai::Difficulty::Ace,
        ][level],
        mode: oag_race::Mode::SingleRace,
        weapons_override: Some(false),
        ..race::Options::default()
    })
    .expect("the race loads");
    let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    assert!(race.core.sim.use_original_ai(skill, level));
    let racing = std::env::var_os("OAG_BOARD_RACING").is_some();
    if racing {
        let ace = oag_ai::Difficulty::Ace.tune(&race.core.sim.ai_measured());
        race.core.sim.set_autopilot_tuning(ace);
        race.core.sim.set_autopilot(true);
    }
    let parked = PlayerInputs::single(InputSnapshot::new());
    let count = race.core.sim.ship_count() as usize;
    let player = race.core.sim.world.human_slots().next().unwrap_or(0);
    let opponents: Vec<usize> = (0..count).filter(|&s| s != player).collect();
    let mut lap = vec![0u32; count];
    let mut started = vec![0u64; count];
    let mut per: Vec<Vec<u64>> = vec![Vec::new(); count];
    let mut done = vec![None::<u64>; count];
    let mut ghost_lap = race.core.sim.world.ships[player].standing.lap;
    let shield_of = |race: &race::Race, s: usize| race.core.sim.world.ships[s].physics.shield;
    let start_shield =
        opponents.iter().map(|&s| shield_of(&race, s)).sum::<f32>() / opponents.len() as f32;
    let mut at_line: Vec<f32> = (0..count).map(|s| shield_of(&race, s)).collect();
    let mut lap_losses: Vec<f32> = Vec::new();
    for tick in 1..=CAP_TICKS {
        race.tick_sim_only(&parked);
        if racing {
            let now = race.core.sim.world.ships[player].standing.lap;
            if now != ghost_lap && now > LAPS && done[player].is_none() {
                done[player] = Some(tick);
            }
            ghost_lap = now;
        }
        for &slot in &opponents {
            let now = race.core.sim.world.ships[slot].standing.lap;
            if now != lap[slot] {
                let shield = shield_of(&race, slot);
                if lap[slot] > 0 {
                    per[slot].push(tick - started[slot]);
                    lap_losses.push(at_line[slot] - shield);
                }
                at_line[slot] = shield;
                lap[slot] = now;
                started[slot] = tick;
                if now > LAPS && done[slot].is_none() {
                    done[slot] = Some(tick);
                }
            }
        }
        if opponents.iter().all(|&s| lap[s] > LAPS) && (!racing || done[player].is_some()) {
            break;
        }
    }
    let means: Vec<f32> = opponents
        .iter()
        .filter(|&&s| !per[s].is_empty())
        .map(|&s| per[s].iter().sum::<u64>() as f32 / per[s].len() as f32 / 60.0)
        .collect();
    let n = opponents.len() as f32;
    let ghost_behind = done[player].map(|g| {
        let first = opponents
            .iter()
            .filter_map(|&s| done[s])
            .min()
            .unwrap_or(u64::MAX);
        let place = 1 + opponents
            .iter()
            .filter(|&&s| done[s].is_some_and(|d| d < g))
            .count();
        ((g as f32 - first as f32) / 60.0, place)
    });
    Fly {
        ghost_respawns: race.core.sim.respawns_of(player),
        ghost_behind,
        best_lap: means.iter().copied().fold(f32::MAX, f32::min),
        field_lap: means.iter().sum::<f32>() / means.len().max(1) as f32,
        laps: per.iter().map(Vec::len).sum(),
        start_shield,
        lap_loss: (
            lap_losses.iter().sum::<f32>() / lap_losses.len().max(1) as f32,
            lap_losses.iter().copied().fold(0.0, f32::max),
        ),
        end_shield: opponents
            .iter()
            .map(|&s| race.core.sim.world.ships[s].physics.shield / n)
            .sum(),
    }
}

/// The reference ghost: one Pulse craft alone on the circuit, flown by this project's driver at
/// `Ace`, the way `race_ground_truth`'s lone-craft benchmark flies it; its best clean lap (no
/// standing start, no rescue), seconds.
fn ghost(source: &str, craft: Option<&str>, track: &str, class: &str) -> Option<f32> {
    let loaded = race::load_sim(&race::Options {
        source: source.to_string(),
        craft_source: craft.map(str::to_string),
        class: class.to_string(),
        track: Some(track.to_string()),
        difficulty: oag_ai::Difficulty::Ace,
        seed: Some(1),
        mode: oag_race::Mode::SingleRace,
        weapons_override: Some(false),
        ..race::Options::default()
    })
    .expect("the race loads");
    let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    for slot in 2..8 {
        race.core.sim.world.ships[slot].active = false;
    }
    race.core.sim.world.ships[0].active = false;
    let mut best: Option<u64> = None;
    let mut lap = race.core.sim.world.ships[1].standing.lap;
    let mut started = 0u64;
    let mut rescued = false;
    for tick in 0..12_000u64 {
        let before = race.core.sim.respawns_of(1);
        race.tick_sim_only(&PlayerInputs::none());
        rescued |= race.core.sim.respawns_of(1) != before;
        let now = race.core.sim.world.ships[1].standing.lap;
        if now != lap {
            if lap > 1 && !rescued {
                let taken = tick - started;
                best = Some(best.map_or(taken, |held: u64| held.min(taken)));
            }
            started = tick;
            lap = now;
            rescued = false;
            if lap > 4 {
                break;
            }
        }
    }
    best.map(|t| t as f32 / 60.0)
}

/// Pulse's own campaign's median cell position `t` for `class` at each rung (race, tournament
/// and head-to-head cells).
fn cell_positions(image: &str, class: SpeedClass) -> [f32; 3] {
    let cells = pulse_cells(image);
    std::array::from_fn(|r| {
        median(
            cells
                .iter()
                .filter(|c| matches!(c.mode, Mode::Race | Mode::Tournament | Mode::Head2Head))
                .filter(|c| c.speed_class() == Some(class))
                .filter_map(|c| c.skill_for_difficulty(RUNGS[r]))
                .collect(),
        )
    })
}

fn on_curve(curve: [f32; 3], t: f32) -> f32 {
    if t < 2.0 {
        curve[0] + (curve[1] - curve[0]) * (t - 1.0)
    } else {
        curve[1] + (curve[2] - curve[1]) * (t - 2.0)
    }
}

struct Circuit {
    label: &'static str,
    pure: bool,
    entry: &'static str,
    stats_dir: &'static str,
}

const CIRCUITS: [Circuit; 8] = [
    Circuit {
        label: "pure/sebenco",
        pure: true,
        entry: r"Data\Environments\10_Sebenco_Climb\track.vex",
        stats_dir: r"Data\Environments\10_Sebenco_Climb",
    },
    Circuit {
        label: "pure/chenghou",
        pure: true,
        entry: r"Data\Environments\04_Chenghou_Project\track.vex",
        stats_dir: r"Data\Environments\04_Chenghou_Project",
    },
    Circuit {
        label: "pure/blue-ridge",
        pure: true,
        entry: r"Data\Environments\07_Blue_Ridge\track.vex",
        stats_dir: r"Data\Environments\07_Blue_Ridge",
    },
    Circuit {
        label: "pure/citta-nuova",
        pure: true,
        entry: r"Data\Environments\09_Citta_Nuova_V\track.vex",
        stats_dir: r"Data\Environments\09_Citta_Nuova_V",
    },
    Circuit {
        label: "pulse/01",
        pure: false,
        entry: r"Data\Environments\01_Track\track.vex",
        stats_dir: "01_Track",
    },
    Circuit {
        label: "pulse/05",
        pure: false,
        entry: r"Data\Environments\05_Track\track.vex",
        stats_dir: "05_Track",
    },
    Circuit {
        label: "pulse/16",
        pure: false,
        entry: r"Data\Environments\16_Track\track.vex",
        stats_dir: "16_Track",
    },
    Circuit {
        label: "pulse/03",
        pure: false,
        entry: r"Data\Environments\03_Track\track.vex",
        stats_dir: "03_Track",
    },
];

/// The board's skills, one list per (class, rung), from `OAG_BOARD_SKILLS`:
/// `label=skill` pairs (`today=3.0,curve=1.0`), the same set on every cell unless a value is
/// `curve`, which reads the circuit's own curve at the rung (Pure's default `1/2/3`).
fn board_skills() -> Vec<(String, Option<f32>)> {
    std::env::var("OAG_BOARD_SKILLS")
        .unwrap_or_else(|_| "curve=curve".to_string())
        .split(',')
        .map(|pair| {
            let (label, value) = pair.split_once('=').expect("label=value");
            (label.to_string(), value.parse().ok())
        })
        .collect()
}

fn pure_reference(source: &str, craft: &str, entry: &str, dir: &str, class: &str) -> f32 {
    let title = race::load_sim(&race::Options {
        source: source.to_string(),
        craft_source: Some(craft.to_string()),
        class: class.to_string(),
        track: Some(entry.to_string()),
        ..race::Options::default()
    })
    .expect("the race loads")
    .title;
    let mut archives = oag_assets::Archives::open(source, title).expect("archives");
    let blob = archives
        .read_name(&format!(r"{dir}\stats.xml"))
        .expect("Pure stats.xml");
    let stats = track_stats::from_blob(&blob).expect("parse");
    let medals = stats.pure_medals.expect("Pure medals");
    let i = SpeedClass::named(class).unwrap().index();
    medals.gold_seconds[i]
}

/// `OAG_BOARD_CIRCUITS` narrows the circuits by label substring; `OAG_BOARD_CLASSES` the classes.
#[test]
#[ignore = "a sweep that prints; needs the Pulse and Pure discs"]
fn board() {
    if !sweep() {
        return;
    }
    let (Some(pulse), Some(pure)) = (pulse(), pure()) else {
        return;
    };
    let only = std::env::var("OAG_BOARD_CIRCUITS").ok();
    let classes = std::env::var("OAG_BOARD_CLASSES").ok();
    for circuit in &CIRCUITS {
        if only
            .as_deref()
            .is_some_and(|o| !o.split(',').any(|o| circuit.label.contains(o)))
        {
            continue;
        }
        for class in CLASSES {
            if classes.as_deref().is_some_and(|c| !c.contains(class)) {
                continue;
            }
            let speed = SpeedClass::named(class).unwrap();
            let (source, craft, curve, reference_race, tt_laps) = if circuit.pure {
                let laps = oag_race::Mode::TimeTrial
                    .laps_target(oag_race::SpeedClass::census(class).unwrap())
                    .unwrap_or(3) as f32;
                (
                    pure.as_str(),
                    Some(pulse.as_str()),
                    [1.0, 2.0, 3.0],
                    pure_reference(&pure, &pulse, circuit.entry, circuit.stats_dir, class),
                    laps,
                )
            } else {
                let stats = pulse_stats(&pulse, circuit.stats_dir);
                let laps = oag_race::Mode::TimeTrial
                    .laps_target(oag_race::SpeedClass::census(class).unwrap())
                    .unwrap_or(3) as f32;
                (
                    pulse.as_str(),
                    None,
                    stats.skill_curve(speed),
                    stats.race_times[speed.index()],
                    laps,
                )
            };
            let benchmark = reference_race / tt_laps;
            let Some(reference) = ghost(source, craft, circuit.entry, class) else {
                println!("REF {} {class}: the ghost cleaned no lap", circuit.label);
                continue;
            };
            println!(
                "REF {} {class}: ghost lap {reference:.2} s; time-trial benchmark {reference_race:.1} s \
                 over {tt_laps} laps = {benchmark:.2} s a lap (ghost / benchmark {:.3}); curve {curve:?}",
                circuit.label,
                reference / benchmark
            );
            for (r, _) in RUNGS.into_iter().enumerate() {
                for (label, value) in board_skills() {
                    let skill = match (value, label.as_str()) {
                        (_, "ambient") => f32::NAN,
                        (Some(v), _) => v,
                        (None, l) if l.starts_with("median") => median_curve(&pulse, speed)[r],
                        (None, l) if l.starts_with("cell") => {
                            on_curve(curve, cell_positions(&pulse, speed)[r])
                        }
                        (None, _) => curve[r],
                    };
                    let mut gaps = Vec::new();
                    let mut fields = Vec::new();
                    for seed in SEEDS {
                        let asked = (!skill.is_nan()).then_some(skill);
                        let run = fly(source, craft, circuit.entry, class, asked, r, seed);
                        let gap = 100.0 * (run.best_lap / reference - 1.0);
                        println!(
                            "RUN {} {class} rung {r} {label} skill {skill:.2} seed {seed}: \
                             best lap {:.2} s, field lap {:.2} s, gap {gap:+.1} %, {} laps, \
                             start shield {:.1}, end-of-run shield {:.1}, \
                             per-lap shield loss mean {:.2} worst {:.2}",
                            circuit.label,
                            run.best_lap,
                            run.field_lap,
                            run.laps,
                            run.start_shield,
                            run.end_shield,
                            run.lap_loss.0,
                            run.lap_loss.1
                        );
                        if let Some((behind, place)) = run.ghost_behind {
                            println!(
                                "GHOST {} {class} rung {r} {label} seed {seed}: ghost {behind:+.2} s \
                                 behind the first opponent, place {place}, ghost respawns {}",
                                circuit.label, run.ghost_respawns
                            );
                        } else if std::env::var_os("OAG_BOARD_RACING").is_some() {
                            println!(
                                "GHOST {} {class} rung {r} {label} seed {seed}: the ghost did not finish, \
                                 ghost respawns {}",
                                circuit.label, run.ghost_respawns
                            );
                        }
                        gaps.push(gap);
                        fields.push(100.0 * (run.field_lap / reference - 1.0));
                    }
                    let mean = gaps.iter().sum::<f32>() / gaps.len() as f32;
                    let lo = gaps.iter().copied().fold(f32::MAX, f32::min);
                    let hi = gaps.iter().copied().fold(f32::MIN, f32::max);
                    let field = fields.iter().sum::<f32>() / fields.len() as f32;
                    println!(
                        "ROW {} {class} rung {r} {label} skill {skill:.2}: best gap {mean:+.1} % \
                         [{lo:+.1}, {hi:+.1}], field gap {field:+.1} %",
                        circuit.label
                    );
                }
            }
        }
    }
}

/// The reference ghost in **Pure's own craft** on Pure's circuits, against Pure's gold time: the
/// check that validated it against Pulse's `RECORD` on Pulse's circuits, here for Pure geometry.
#[test]
#[ignore = "a sweep that prints; needs the Pure disc"]
fn ghost_on_pure_craft() {
    if !sweep() {
        return;
    }
    let (Some(pure), Some(pulse)) = (pure(), pulse()) else {
        return;
    };
    for circuit in CIRCUITS.iter().filter(|c| c.pure) {
        for class in CLASSES {
            let gold = pure_reference(&pure, &pulse, circuit.entry, circuit.stats_dir, class);
            let own = ghost(&pure, None, circuit.entry, class);
            let pulse_craft = ghost(&pure, Some(&pulse), circuit.entry, class);
            println!(
                "PUREGHOST {} {class}: Pure craft ghost {own:?} s, Pulse craft ghost {pulse_craft:?} s, \
                 Pure gold {gold:.1} s (a lap over 3 laps {:.2} s)",
                circuit.label,
                gold / 3.0
            );
        }
    }
}

/// The state hash of a Pulse race on its own circuit, ambient skill, after 3,000 ticks, per
/// difficulty: run on two trees to show a change leaves Pulse's own circuits bit-identical.
#[test]
#[ignore = "a sweep that prints; needs the Pulse disc"]
fn pulse_bit_identity() {
    if !sweep() {
        return;
    }
    let Some(pulse) = pulse() else {
        return;
    };
    for dir in ["05_Track", "01_Track"] {
        for class in ["VENOM", "PHANTOM"] {
            for difficulty in [oag_ai::Difficulty::Novice, oag_ai::Difficulty::Ace] {
                let loaded = race::load_sim(&race::Options {
                    source: pulse.clone(),
                    class: class.to_string(),
                    track: Some(format!(r"Data\Environments\{dir}\track.vex")),
                    difficulty,
                    seed: Some(1),
                    mode: oag_race::Mode::SingleRace,
                    ..race::Options::default()
                })
                .expect("the race loads");
                let mut race =
                    race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
                assert!(race.core.sim.use_original_ai(None, difficulty.level()));
                let parked = PlayerInputs::single(InputSnapshot::new());
                for _ in 0..3_000 {
                    race.tick_sim_only(&parked);
                }
                println!(
                    "HASH {dir} {class} {difficulty:?}: {:016x}",
                    race.core.sim.state_hash()
                );
            }
        }
    }
}
