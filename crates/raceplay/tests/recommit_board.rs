//! Scratch board: how often, and when, our AI re-commits its side of a fork
//! (`RaceSim::recommit`), next to what the field's racing costs, on the circuits
//! `docs/ghidra/functions/psp-pulse-usa/ai-branch-choice.md` ("Re-commits on
//! `05_Track`, measured") and the parked state-2 port were judged on.
//!
//! `#[ignore]`d and gated on `OAG_SWEEP`, printing rather than asserting. Single
//! Race, VENOM (`OAG_CLASS`), the player parked with no input. Per circuit, AI level
//! (Elite and Novice) and seed (`OAG_SEEDS`, default 4), one `ROW` line for the
//! field of opponents and one for a lone opponent (slot 1, every other slot off):
//! wall-contact ticks, respawns, mean lap time, mean shield at each lap's end
//! (per-lap) and at the end of the run (end), re-commits per craft per lap, and
//! each re-commit's delay from the craft's last touchdown, flips, re-commits in
//! the air and at `05_Track`'s pre-merge spot, and each craft's shield loss by
//! source (walls charged, craft contact, weapons) and how many were eliminated
//! (an `ELIM` line each, with that craft's loss by source). Pure's race circuits
//! are flown with Pulse's craft, as the Pure campaign in Pulse races them.
//! `OAG_WEAPONS=off` (or `on`) overrides the weapons switch. `OAG_AI=original`
//! flies the original's driver at level 0 (`ai_contact_duration_board`'s
//! setup, the one the measured page compares against). `OAG_ONLY` narrows to
//! labels containing it; `OAG_EVENTS=1` prints every re-commit, every wall
//! episode of 30 ticks or more and every respawn with its cause.
//!
//! ```sh
//! OAG_SWEEP=1 OAG_REQUIRE_GAME_DATA=1 cargo nextest run --release -p oag-raceplay \
//!   --run-ignored all --no-capture recommit_board
//! ```

use oag_gameplay::PlayerInputs;
use oag_raceplay as race;

/// A whole race at VENOM is under 10,000 ticks; the run stops once every
/// measured craft has finished or left the race.
const TICKS: u64 = 16_000;

struct Circuit {
    label: &'static str,
    source: Option<std::path::PathBuf>,
    track: &'static str,
    /// Another title's source the craft fly from (the two-title race), or `None`.
    craft: Option<std::path::PathBuf>,
}

fn circuits() -> Vec<Circuit> {
    let pulse = oag_testdata::image("data/images/pulse-psp-usa.chd");
    let omega = oag_testdata::exact("data/images/omega-ps4-eu.pkg");
    let vita = oag_testdata::exact("data/extracted/vita/PCSF00007");
    let pure = oag_testdata::image("data/images/pure-psp-usa.chd");
    // Pure's circuits flown with Pulse's craft and handling, as the Pure campaign in Pulse
    // races them.
    let pure_on_pulse = |label, track| Circuit {
        label,
        source: pure.clone(),
        track,
        craft: pulse.clone(),
    };
    let mut circuits = vec![
        pure_on_pulse(
            "pure/blue-ridge",
            r"Data\Environments\07_Blue_Ridge\track.vex",
        ),
        pure_on_pulse("pure/sinucit", r"Data\Environments\08_Sinucit\track.vex"),
        pure_on_pulse("pure/vineta-k", r"Data\Environments\01_Vineta_K\track.vex"),
        pure_on_pulse(
            "pure/modesto",
            r"Data\Environments\03_Modesto_Heights\track.vex",
        ),
        pure_on_pulse(
            "pure/chenghou",
            r"Data\Environments\04_Chenghou_Project\track.vex",
        ),
        pure_on_pulse(
            "pure/citta-nuova",
            r"Data\Environments\09_Citta_Nuova_V\track.vex",
        ),
        pure_on_pulse(
            "pure/sebenco",
            r"Data\Environments\10_Sebenco_Climb\track.vex",
        ),
        pure_on_pulse("pure/sol-2", r"Data\Environments\12_Sol_2\track.vex"),
    ];
    circuits.extend(vec![
        Circuit {
            label: "pulse/05_Track",
            source: pulse.clone(),
            track: r"Data\Environments\05_Track\track.vex",
            craft: None,
        },
        Circuit {
            label: "pulse/01_Track",
            source: pulse,
            track: r"Data\Environments\01_Track\track.vex",
            craft: None,
        },
        Circuit {
            label: "omega/park",
            source: omega.clone(),
            track: r"Data\Environments2048\park\track.vex",
            craft: None,
        },
        Circuit {
            label: "omega/subway",
            source: omega,
            track: r"Data\Environments2048\subway\track.vex",
            craft: None,
        },
        Circuit {
            label: "2048/cathedral",
            source: vita.clone(),
            track: r"Data\art\published\environments\cathedral\track.vex",
            craft: None,
        },
        Circuit {
            label: "2048/bridge",
            source: vita,
            track: r"Data\art\published\environments\bridge\track.vex",
            craft: None,
        },
    ]);
    circuits
}

fn env_or<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// One re-commit: the routes it moved between, the ticks since the craft last
/// touched down, and where.
struct Event {
    from: u16,
    to: u16,
    after_touchdown: Option<u64>,
    x: f32,
    /// Made while the craft was in the air.
    airborne: bool,
    /// Back onto the side the craft's previous re-commit left, within
    /// [`FLIP_TICKS`] of it.
    flip: bool,
    /// At `05_Track`'s pre-merge spot, where the original re-commits 9 times in
    /// 262 passages (`ai-branch-choice.md`, "Re-commits on `05_Track`").
    pre_merge: bool,
}

/// A re-commit back within this many ticks of the last one is a flip.
const FLIP_TICKS: u64 = 60;

#[derive(Default)]
struct Row {
    wall: u32,
    respawns: u32,
    laps: Vec<u64>,
    /// Shield at each completed lap's end, summed and counted per lap number.
    lap_shield: Vec<(f32, u32)>,
    end_shield: f32,
    recommits: u32,
    events: Vec<Event>,
    /// Shield lost per craft, by source: walls (charged), craft contact, weapons.
    wall_shield: f32,
    pair_shield: f32,
    weapon_shield: f32,
    /// Measured craft out of the race unfinished (destroyed).
    eliminated: u32,
}

fn run(circuit: &Circuit, difficulty: oag_ai::Difficulty, seed: u64, lone: bool) -> Option<Row> {
    let source = circuit.source.as_ref()?;
    let loaded = race::load_sim(&race::Options {
        source: source.display().to_string(),
        class: std::env::var("OAG_CLASS").unwrap_or_else(|_| "VENOM".into()),
        mode: oag_race::Mode::SingleRace,
        difficulty,
        track: Some(circuit.track.to_string()),
        seed: Some(seed),
        craft_source: circuit.craft.as_ref().map(|p| p.display().to_string()),
        // `OAG_WEAPONS=off` races without weapons, so weapon fire and our walls separate.
        weapons_override: match std::env::var("OAG_WEAPONS").as_deref() {
            Ok("off") => Some(false),
            Ok("on") => Some(true),
            _ => None,
        },
        ..race::Options::default()
    })
    .unwrap_or_else(|e| panic!("{}: {e:#}", circuit.label));
    let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    if std::env::var("OAG_AI").as_deref() == Ok("original") {
        assert!(race.core.sim.use_original_ai(None, 0));
    }
    let count = race.core.sim.ship_count() as usize;
    let player = race.core.sim.world.human_slots().next().unwrap_or(0);
    let measured: Vec<usize> = if lone {
        for slot in (0..count).filter(|s| *s != 1) {
            race.core.sim.world.ships[slot].active = false;
        }
        vec![1]
    } else {
        (0..count).filter(|s| *s != player).collect()
    };
    let mut row = Row::default();
    let mut lap = vec![0u32; count];
    let mut lap_started = vec![0u64; count];
    let mut touchdown = vec![None::<u64>; count];
    let mut airborne = vec![false; count];
    let mut seen = vec![0u32; count];
    let mut route = vec![0u16; count];
    let mut walls = vec![0u32; count];
    let mut episode = vec![None::<(u64, u32)>; count];
    let mut respawns = vec![0u32; count];
    let mut last_event = vec![None::<(u64, u16)>; count];
    let mut out = vec![false; count];
    // `OAG_PAIR_BINS=<width>`: pair-contact ticks and shield lost to them by line-index bin.
    let pair_bin: Option<usize> = std::env::var("OAG_PAIR_BINS")
        .ok()
        .and_then(|v| v.parse().ok());
    let mut pair_ticks = vec![0u32; count];
    let mut pair_lost = vec![0.0f32; count];
    let mut bins: std::collections::BTreeMap<usize, (u32, f32)> = std::collections::BTreeMap::new();
    let events = std::env::var_os("OAG_EVENTS").is_some();
    for tick in 1..=TICKS {
        race.tick_sim_only(&PlayerInputs::none());
        let sim = &race.core.sim;
        for &slot in &measured {
            let ship = &sim.world.ships[slot];
            let up = ship.physics.time_airborne > 0.0;
            if airborne[slot] && !up {
                touchdown[slot] = Some(tick);
            }
            airborne[slot] = up;
            let now = sim.recommits_of(slot);
            if now > seen[slot] {
                let to = ship.driver.branching.route;
                let p = ship.physics.body.position;
                let event = Event {
                    from: route[slot],
                    to,
                    after_touchdown: touchdown[slot].map(|t| tick - t),
                    x: p.x,
                    airborne: up,
                    flip: last_event[slot]
                        .is_some_and(|(at, from)| tick - at <= FLIP_TICKS && from == to),
                    pre_merge: circuit.label == "pulse/05_Track"
                        && (-760.0..=-680.0).contains(&p.x)
                        && (160.0..=225.0).contains(&p.z),
                };
                last_event[slot] = Some((tick, event.from));
                if events {
                    println!(
                        "EVENT {} {difficulty} seed {seed} slot {slot} tick {tick} route {} -> {} after touchdown {:?} pos {:?}",
                        circuit.label,
                        event.from,
                        event.to,
                        event.after_touchdown,
                        ship.physics.body.position
                    );
                }
                row.events.push(event);
                seen[slot] = now;
            }
            if events {
                let wall = sim.wall_contact_ticks_of(slot);
                if wall > walls[slot] {
                    episode[slot].get_or_insert((tick, ship.driver.index));
                } else if let Some((from, index)) = episode[slot].take()
                    && tick - from >= 30
                {
                    println!(
                        "WALL {} {difficulty} seed {seed} slot {slot} ticks {from}-{tick} index {index} route {} pos {:?}",
                        circuit.label, ship.driver.branching.route, ship.physics.body.position
                    );
                }
                walls[slot] = wall;
                let now = sim.respawns_of(slot);
                if now > respawns[slot] {
                    println!(
                        "RESPAWN {} {difficulty} seed {seed} slot {slot} tick {tick} cause {:?} route {} pos {:?}",
                        circuit.label,
                        sim.last_respawn_cause_of(slot),
                        ship.driver.branching.route,
                        ship.physics.body.position
                    );
                }
                respawns[slot] = now;
            }
            let gone = !ship.standing.finished()
                && ship.physics.craft_state != oag_physics::CraftState::Racing;
            if gone && !out[slot] {
                println!(
                    "ELIM {} {difficulty} seed {seed} slot {slot} tick {tick} lap {} index {} \
                     lost wall {:.1} pair {:.1} weapon {:.1} respawns {}",
                    circuit.label,
                    ship.standing.lap,
                    ship.driver.index,
                    sim.wall_shield_charged_of(slot),
                    sim.pair_shield_lost_of(slot),
                    sim.weapon_shield_lost_of(slot),
                    sim.respawns_of(slot),
                );
            }
            out[slot] = gone;
            if let Some(width) = pair_bin {
                let ticks = sim.pair_contact_ticks_of(slot);
                let lost = sim.pair_shield_lost_of(slot);
                let entry = bins.entry(ship.driver.index as usize / width).or_default();
                entry.0 += ticks - pair_ticks[slot];
                entry.1 += lost - pair_lost[slot];
                pair_ticks[slot] = ticks;
                pair_lost[slot] = lost;
            }
            route[slot] = ship.driver.branching.route;
            let now_lap = ship.standing.lap;
            if now_lap != lap[slot] {
                if lap[slot] > 0 {
                    row.laps.push(tick - lap_started[slot]);
                    let k = lap[slot] as usize - 1;
                    if row.lap_shield.len() <= k {
                        row.lap_shield.resize(k + 1, (0.0, 0));
                    }
                    row.lap_shield[k].0 += ship.physics.shield;
                    row.lap_shield[k].1 += 1;
                }
                lap[slot] = now_lap;
                lap_started[slot] = tick;
            }
        }
        if measured.iter().all(|&s| {
            let ship = &sim.world.ships[s];
            ship.standing.finished() || ship.physics.craft_state != oag_physics::CraftState::Racing
        }) {
            break;
        }
    }
    if let Some(width) = pair_bin {
        for (bin, (ticks, lost)) in &bins {
            if *ticks > 0 {
                println!(
                    "PAIRBIN {} {difficulty} seed {seed} from {} ticks {ticks} lost {lost:.1}",
                    circuit.label,
                    bin * width
                );
            }
        }
    }
    let sim = &race.core.sim;
    for &slot in &measured {
        row.wall += sim.wall_contact_ticks_of(slot);
        row.respawns += sim.respawns_of(slot);
        row.recommits += sim.recommits_of(slot);
        row.end_shield += sim.world.ships[slot].physics.shield / measured.len() as f32;
        row.wall_shield += sim.wall_shield_charged_of(slot) / measured.len() as f32;
        row.pair_shield += sim.pair_shield_lost_of(slot) / measured.len() as f32;
        row.weapon_shield += sim.weapon_shield_lost_of(slot) / measured.len() as f32;
        let ship = &sim.world.ships[slot];
        row.eliminated += u32::from(
            !ship.standing.finished()
                && ship.physics.craft_state != oag_physics::CraftState::Racing,
        );
    }
    Some(row)
}

fn median(values: &mut [u64]) -> Option<u64> {
    values.sort_unstable();
    values.get(values.len() / 2).copied()
}

fn print(label: &str, who: &str, difficulty: oag_ai::Difficulty, seed: u64, row: &Row) {
    let laps = row.laps.len() as f32;
    let mean_lap = row.laps.iter().sum::<u64>() as f32 / laps.max(1.0) / 60.0;
    let per_lap: Vec<String> = row
        .lap_shield
        .iter()
        .map(|(s, n)| format!("{:.1}", s / (*n).max(1) as f32))
        .collect();
    let mut delays: Vec<u64> = row
        .events
        .iter()
        .filter_map(|e| e.after_touchdown)
        .collect();
    let (lo, hi) = (delays.iter().min().copied(), delays.iter().max().copied());
    let med = median(&mut delays);
    let onto: u32 = row
        .events
        .iter()
        .filter(|e| e.from == 0 && e.to != 0)
        .count() as u32;
    let flips = row.events.iter().filter(|e| e.flip).count();
    let in_air = row.events.iter().filter(|e| e.airborne).count();
    let pre_merge = row.events.iter().filter(|e| e.pre_merge).count();
    let mut xs: Vec<f32> = row.events.iter().map(|e| e.x).collect();
    xs.sort_by(f32::total_cmp);
    let class = std::env::var("OAG_CLASS").unwrap_or_else(|_| "VENOM".into());
    println!(
        "ROW {label} {class} {who} {difficulty} seed {seed} | wall {} resp {} lap {mean_lap:.2}s laps {} \
         | shield per-lap [{}] end {:.1} | recommits {} per craft-lap {:.2} (ring->route {onto}) \
         delay median {med:?} range {lo:?}-{hi:?} x median {:?} | flips {flips} in-air {in_air} \
         pre-merge {pre_merge} | lost per craft wall {:.1} pair {:.1} weapon {:.1} | eliminated {}",
        row.wall,
        row.respawns,
        row.laps.len(),
        per_lap.join(" "),
        row.end_shield,
        row.recommits,
        row.recommits as f32 / laps.max(1.0),
        xs.get(xs.len() / 2),
        row.wall_shield,
        row.pair_shield,
        row.weapon_shield,
        row.eliminated,
    );
}

#[test]
#[ignore = "a scratch sweep: set OAG_SWEEP=1, read the rows"]
fn recommit_board() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let seeds: u64 = env_or("OAG_SEEDS", 4);
    let only = std::env::var("OAG_ONLY").ok();
    let difficulties = match std::env::var("OAG_DIFFICULTY").as_deref() {
        Ok("novice") => vec![oag_ai::Difficulty::Novice],
        Ok("elite") => vec![oag_ai::Difficulty::Elite],
        _ => vec![oag_ai::Difficulty::Elite, oag_ai::Difficulty::Novice],
    };
    let lone_too = std::env::var_os("OAG_NO_LONE").is_none();
    for circuit in circuits() {
        if only
            .as_ref()
            .is_some_and(|o| !circuit.label.contains(o.as_str()))
        {
            continue;
        }
        for &difficulty in &difficulties {
            for seed in 1..=seeds {
                if let Some(row) = run(&circuit, difficulty, seed, false) {
                    print(circuit.label, "field", difficulty, seed, &row);
                }
                if lone_too && let Some(row) = run(&circuit, difficulty, seed, true) {
                    print(circuit.label, "lone", difficulty, seed, &row);
                }
            }
        }
    }
}
