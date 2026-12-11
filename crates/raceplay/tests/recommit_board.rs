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
//! each re-commit's delay from the craft's last touchdown. `OAG_AI=original`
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
}

fn circuits() -> Vec<Circuit> {
    let pulse = oag_testdata::image("data/images/pulse-psp-usa.chd");
    let omega = oag_testdata::exact("data/images/omega-ps4-eu.pkg");
    let vita = oag_testdata::exact("data/extracted/vita/PCSF00007");
    vec![
        Circuit {
            label: "pulse/05_Track",
            source: pulse.clone(),
            track: r"Data\Environments\05_Track\track.vex",
        },
        Circuit {
            label: "pulse/01_Track",
            source: pulse,
            track: r"Data\Environments\01_Track\track.vex",
        },
        Circuit {
            label: "omega/park",
            source: omega.clone(),
            track: r"Data\Environments2048\park\track.vex",
        },
        Circuit {
            label: "omega/subway",
            source: omega,
            track: r"Data\Environments2048\subway\track.vex",
        },
        Circuit {
            label: "2048/cathedral",
            source: vita.clone(),
            track: r"Data\art\published\environments\cathedral\track.vex",
        },
        Circuit {
            label: "2048/bridge",
            source: vita,
            track: r"Data\art\published\environments\bridge\track.vex",
        },
    ]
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
}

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
                let event = Event {
                    from: route[slot],
                    to: ship.driver.branching.route,
                    after_touchdown: touchdown[slot].map(|t| tick - t),
                    x: ship.physics.body.position.x,
                };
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
    let sim = &race.core.sim;
    for &slot in &measured {
        row.wall += sim.wall_contact_ticks_of(slot);
        row.respawns += sim.respawns_of(slot);
        row.recommits += sim.recommits_of(slot);
        row.end_shield += sim.world.ships[slot].physics.shield / measured.len() as f32;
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
    let mut delays: Vec<u64> = row.events.iter().filter_map(|e| e.after_touchdown).collect();
    let (lo, hi) = (delays.iter().min().copied(), delays.iter().max().copied());
    let med = median(&mut delays);
    let onto: u32 = row.events.iter().filter(|e| e.from == 0 && e.to != 0).count() as u32;
    let mut xs: Vec<f32> = row.events.iter().map(|e| e.x).collect();
    xs.sort_by(f32::total_cmp);
    println!(
        "ROW {label} {who} {difficulty} seed {seed} | wall {} resp {} lap {mean_lap:.2}s laps {} \
         | shield per-lap [{}] end {:.1} | recommits {} per craft-lap {:.2} (ring->route {onto}) \
         delay median {med:?} range {lo:?}-{hi:?} x median {:?}",
        row.wall,
        row.respawns,
        row.laps.len(),
        per_lap.join(" "),
        row.end_shield,
        row.recommits,
        row.recommits as f32 / laps.max(1.0),
        xs.get(xs.len() / 2),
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
        if only.as_ref().is_some_and(|o| !circuit.label.contains(o.as_str())) {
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

#[test]
#[ignore = "scratch probe"]
fn probe_cursor_geometry() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let c = &circuits()[0];
    let loaded = race::load_sim(&race::Options {
        source: c.source.as_ref().unwrap().display().to_string(),
        class: "VENOM".into(),
        mode: oag_race::Mode::SingleRace,
        track: Some(c.track.to_string()),
        ..race::Options::default()
    })
    .unwrap();
    let race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    let spline = race.core.sim.spline();
    let fit = |s: &oag_vex::track::Sample, p: oag_core::math::Vec3| {
        let o = p - oag_core::math::Vec3::from_array(s.pos);
        let along = o.dot(oag_core::math::Vec3::from_array(s.tangent)).abs();
        let w = s.half_width_left + s.half_width_right;
        let a = (o.dot(oag_core::math::Vec3::from_array(s.lateral)) + s.half_width_left) / w;
        let out = if a < 0.0 { -a } else if a > 1.0 { a - 1.0 } else { 0.0 };
        (out * 10.0 + along, out, along)
    };
    let lift = oag_vex::track::HOVER_LIFT;
    let fitd = |s: &oag_vex::track::Sample, p: oag_core::math::Vec3| {
        let down = oag_core::math::Vec3::from_array(s.down);
        let o = p - (oag_core::math::Vec3::from_array(s.pos) - down * lift);
        let h = o.dot(down).abs();
        let w = s.half_width_left + s.half_width_right;
        let a = (o.dot(oag_core::math::Vec3::from_array(s.lateral)) + s.half_width_left) / w;
        let out = if a < 0.0 { -a } else if a > 1.0 { a - 1.0 } else { 0.0 };
        (out * 10.0 + h, out, h)
    };
    // (cursor point, pos, f20) from the original's hits.
    let hits = [
        (52usize, [-661.84f32, 31.78, -510.53], 38.9f32), // f12 0.52
        (50, [-651.21, 33.89, -519.32], 32.77),
        (45, [-612.13, 41.41, -520.16], 11.55),
        (43, [-603.78, 41.88, -517.36], 8.08),
        (56, [-688.37, 29.26, -507.47], 50.89),
    ];
    let path_samples = |p: u16| -> Vec<usize> {
        (0..spline.len()).filter(|&i| spline.path_of(i) == Some(p)).collect()
    };
    let p0 = path_samples(0);
    let p1 = path_samples(1);
    println!("path0 {} samples first {:?} path1 {} samples", p0.len(), p0.first(), p1.len());
    for (point, pos, f20) in hits {
        let pos = oag_core::math::Vec3::from_array(pos);
        let at = p0[point * 4];
        let s = spline.sample(at).unwrap();
        let near0 = *p0.iter().min_by(|a, b| oag_core::math::Vec3::from_array(spline.sample(**a).unwrap().pos).distance(pos).total_cmp(&oag_core::math::Vec3::from_array(spline.sample(**b).unwrap().pos).distance(pos))).unwrap();
        let n0 = spline.sample(near0).unwrap();
        let near1 = *p1.iter().min_by(|a, b| oag_core::math::Vec3::from_array(spline.sample(**a).unwrap().pos).distance(pos).total_cmp(&oag_core::math::Vec3::from_array(spline.sample(**b).unwrap().pos).distance(pos))).unwrap();
        let n1 = spline.sample(near1).unwrap();
        let cp1 = *p1.iter().step_by(4).min_by(|a, b| oag_core::math::Vec3::from_array(spline.sample(**a).unwrap().pos).distance(oag_core::math::Vec3::from_array(s.pos)).total_cmp(&oag_core::math::Vec3::from_array(spline.sample(**b).unwrap().pos).distance(oag_core::math::Vec3::from_array(s.pos)))).unwrap();
        println!("  DOWN: own at cursor point {:?} sibling cp {} {:?}", fitd(s, pos), p1.iter().position(|x| *x == cp1).unwrap() / 4, fitd(spline.sample(cp1).unwrap(), pos));
        println!(
            "hit point {point} f20 {f20}: p0[pt] pos {:?} dist {:.1} fit {:?} | nearest p0 ord {} pos {:?} dist {:.1} fit {:?} | nearest p1 ord {} dist {:.1} fit {:?}",
            s.pos, oag_core::math::Vec3::from_array(s.pos).distance(pos), fit(s, pos),
            p0.iter().position(|x| *x == near0).unwrap() as f32 / 4.0, n0.pos, oag_core::math::Vec3::from_array(n0.pos).distance(pos), fit(n0, pos),
            p1.iter().position(|x| *x == near1).unwrap() as f32 / 4.0, oag_core::math::Vec3::from_array(n1.pos).distance(pos), fit(n1, pos),
        );
    }
}
