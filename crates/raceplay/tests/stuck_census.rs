//! Which computer opponents get stuck: every circuit of every title, a full field, and per craft how often it is put back, how often in a row at one place, and how
//! long it stays inside a small radius while it is alive and racing.
//!
//! Two fields: `field` has nobody flying, so all eight craft are opponents, and `player` has the
//! autopilot in the player's craft. A player's craft that is merely switched off is neither: the
//! original's rubber band then waits for a craft standing on the grid.
//!
//! ```sh
//! OAG_SWEEP=1 OAG_REQUIRE_GAME_DATA=1 nice cargo nextest run -p oag-raceplay \
//!     --features extensions --run-ignored all --no-capture -E 'test(stuck_census)'
//! ```
//!
//! Comma lists narrow it: `OAG_CENSUS_TITLES`, `OAG_CENSUS_CIRCUITS`, `OAG_CENSUS_LEVELS`,
//! `OAG_CENSUS_CLASSES`, `OAG_CENSUS_DRIVERS` (`ours`, `original`), `OAG_CENSUS_FIELDS` and
//! `OAG_CENSUS_SEEDS`.
//! `OAG_CENSUS_THREADS` is how many races run at once, `OAG_CENSUS_OUT` a file for the rows,
//! `OAG_CENSUS_EVENTS` prints every put-back too, and `OAG_CENSUS_TRACE=<slot>,<from>,<to>,<every>`
//! one craft's state over a stretch of ticks.
//!
//! `OAG_CENSUS_FORKED` keeps the circuits with a fork, and `OAG_CENSUS_WEAPONS=off` races
//! without pickups. Each race also prints a `RACE` row (the state hash where it ended, and the
//! field's wall ticks and put-backs) and, on a fork, a `ROUTE` row per way round it.

use std::io::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use oag_core::math::Vec3;
use oag_raceplay as race;

/// Three laps of the longest circuit by a slow craft, and a margin.
const TICKS: u64 = 30_000;

/// How far a craft has to get for the dwell to start again.
const RADIUS: f32 = 15.0;

/// A dwell this long is a row of its own.
const LONG_DWELL: u64 = 240;

/// Two put-backs belong to one loop when the second lands this close to the first and follows
/// it within [`LOOP_TICKS`], which is far less than a lap.
const LOOP_REACH: f32 = 120.0;
const LOOP_TICKS: u64 = 1_200;

struct Job {
    title: String,
    source: String,
    id: String,
    entry: String,
    class: String,
    level: oag_ai::Difficulty,
    original: bool,
    player: bool,
    seed: Option<u64>,
}

/// What the field did on one way round a fork, summed over its craft.
#[derive(Default, Clone)]
struct RouteTally {
    visits: u32,
    ticks: u64,
    walls: u64,
    respawns: u64,
}

struct Craft {
    /// The route the craft is on, with the tick, wall ticks and put-backs it came onto it with.
    on_route: Option<(u16, u64, u32, u32)>,
    respawns: u32,
    back_at: Vec3,
    back_tick: u64,
    run: u32,
    worst_run: u32,
    worst_run_index: u32,
    anchor: Vec3,
    anchor_tick: u64,
    worst_dwell: u64,
    worst_dwell_index: u32,
    causes: Vec<(&'static str, u32)>,
    lap: u32,
    /// The shield at each lap's end.
    lap_shields: Vec<f32>,
    still_racing: bool,
}

fn list(name: &str, default: &str) -> Vec<String> {
    std::env::var(name)
        .unwrap_or_else(|_| default.to_string())
        .split(',')
        .filter(|v| !v.is_empty())
        .map(str::to_string)
        .collect()
}

fn source_of(title: &str) -> Option<String> {
    let path = match title {
        "pulse" => oag_testdata::image("data/images/pulse-psp-eu.chd"),
        "pulse-ps2" => oag_testdata::image("data/images/pulse-ps2-eu.chd"),
        "pure" => oag_testdata::image("data/images/pure-psp-eu.chd"),
        "hd" => oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso"),
        "2048" => oag_testdata::exact("data/extracted/vita/PCSF00007"),
        "omega" => oag_testdata::image("data/images/omega-ps4-eu.pkg"),
        other => panic!("{other} is no title"),
    };
    path.map(|path| path.display().to_string())
}

/// Every circuit the title's races can be run on, by id and entry name.
fn circuits(source: &str) -> Vec<(String, String)> {
    let opened = oag_source::title::open_source(source, Vec::new(), Vec::new())
        .unwrap_or_else(|e| panic!("{source}: {e:#}"));
    let title = opened.title;
    let mut archives = opened.archives;
    let mut names = vec![title.plugin_definition];
    names.extend(title.track_plugin_definition);
    let documents = race::catalogue::documents(&mut archives, &names);
    race::catalogue::all_tracks_of_kinds(&documents, title.race.circuit_kinds)
        .into_iter()
        .map(|track| (track.id.clone(), track.entry_name()))
        .filter(|(_, entry)| archives.locate(entry).is_some())
        .collect()
}

/// `OAG_CENSUS_TRACE`: the slot, the first and last tick and the step between rows.
fn trace_window() -> Option<[u64; 4]> {
    let parts: Vec<u64> = std::env::var("OAG_CENSUS_TRACE")
        .ok()?
        .split(',')
        .map(|part| {
            part.parse()
                .expect("OAG_CENSUS_TRACE=<slot>,<from>,<to>,<every>")
        })
        .collect();
    parts.try_into().ok()
}

fn trace_row(sim: &race::RaceSim, slot: usize, tick: u64) -> String {
    let ship = &sim.world.ships[slot];
    let (p, body) = (&ship.physics, &ship.physics.body);
    let index = ship.driver.index as usize;
    let line = sim.line_of(slot);
    let rel = body.position - line.point(index);
    let across = line
        .corridor_at(index)
        .map_or(f32::NAN, |frame| rel.dot(frame.lateral));
    let nearest = (1..usize::from(sim.ship_count()))
        .filter(|&other| other != slot && sim.world.ships[other].active)
        .map(|other| {
            let at = sim.world.ships[other].physics.body.position;
            (other, at.distance(body.position))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    format!(
        "T {tick} s{slot} idx {index} pos {:.1?} v {:.1?} fwd {:.2?} across {across:.1} dy {:.1} \
         thr {:.0} brk {:.2} steer {:.2} ab {:.2}/{:.2} gnd {} air {:.2} stun {:.2} slow {:.2} \
         shield {:.0} walls {} branch {:?} near {nearest:.1?}",
        body.position.to_array(),
        body.linear_velocity.to_array(),
        body.forward().to_array(),
        rel.y,
        p.thrust,
        p.brake,
        p.steer,
        p.airbrake_left,
        p.airbrake_right,
        p.grounded,
        p.time_airborne,
        p.stun_timer,
        p.slowdown_timer,
        p.shield,
        sim.wall_contact_ticks_of(slot),
        ship.driver.branching,
    )
}

/// What one race did: the rows to print and what each opponent's craft did.
struct Flown {
    rows: Vec<String>,
    craft: Vec<Craft>,
}

impl Flown {
    fn failed(row: String) -> Self {
        Self {
            rows: vec![row],
            craft: Vec::new(),
        }
    }
}

fn fly(job: &Job, events: bool) -> Flown {
    let head = format!(
        "{}\t{}\t{}\t{}\t{}\t{}\t{}",
        job.title,
        job.id,
        job.class,
        job.level.name(),
        if job.original { "original" } else { "ours" },
        if job.player { "player" } else { "field" },
        job.seed.map_or("-".to_string(), |seed| seed.to_string()),
    );
    let loaded = match race::load_sim(&race::Options {
        source: job.source.clone(),
        class: job.class.clone(),
        mode: oag_race::Mode::SingleRace,
        difficulty: job.level,
        track: Some(job.entry.clone()),
        seed: job.seed,
        weapons_override: (std::env::var("OAG_CENSUS_WEAPONS").as_deref() == Ok("off"))
            .then_some(false),
        ..race::Options::default()
    }) {
        Ok(loaded) => loaded,
        Err(e) => return Flown::failed(format!("NOLOAD\t{head}\t{e:#}")),
    };
    let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    let routes = race.core.sim.route_count();
    if std::env::var_os("OAG_CENSUS_FORKED").is_some() && routes == 0 {
        return Flown {
            rows: Vec::new(),
            craft: Vec::new(),
        };
    }
    let mut tally = vec![RouteTally::default(); routes + 1];
    if job.player {
        race.core.sim.set_autopilot(true);
    } else {
        race.fly_camera_craft_as(oag_title::demo::CameraCraft::Opponent);
    }
    let first = usize::from(job.player);
    if job.original && !race.core.sim.use_original_ai(None, job.level.level()) {
        return Flown::failed(format!("NODRIVER\t{head}"));
    }
    let count = usize::from(race.core.sim.ship_count());
    let mut out = Vec::new();
    let mut craft: Vec<Craft> = (0..count)
        .map(|slot| Craft {
            on_route: None,
            respawns: 0,
            back_at: Vec3::ZERO,
            back_tick: 0,
            run: 0,
            worst_run: 0,
            worst_run_index: 0,
            anchor: race.core.sim.world.ships[slot].physics.body.position,
            anchor_tick: 0,
            worst_dwell: 0,
            worst_dwell_index: 0,
            causes: Vec::new(),
            lap: 0,
            lap_shields: Vec::new(),
            still_racing: true,
        })
        .collect();
    let mut last = 0;
    let trace = trace_window();
    for tick in 0..TICKS {
        last = tick;
        race.tick_sim_only(&oag_gameplay::PlayerInputs::none());
        let sim = &race.core.sim;
        if let Some([slot, from, to, every]) = trace
            && (from..=to).contains(&tick)
            && (tick - from) % every == 0
        {
            out.push(trace_row(sim, slot as usize, tick));
        }
        let mut racing = false;
        for (slot, craft) in craft.iter_mut().enumerate().skip(first) {
            let ship = &sim.world.ships[slot];
            let position = ship.physics.body.position;
            let index = ship.driver.index;
            let respawns = sim.respawns_of(slot);
            let live = ship.physics.craft_state == oag_physics::CraftState::Racing
                && !ship.standing.finished();
            racing |= live;
            let route = ship.driver.branching.route;
            let walls = sim.wall_contact_ticks_of(slot);
            if craft.on_route.map_or(0, |(on, ..)| on) != route {
                if let Some((on, from, walls_then, respawns_then)) = craft.on_route {
                    let row = &mut tally[usize::from(on)];
                    row.visits += 1;
                    row.ticks += tick - from;
                    row.walls += u64::from(walls - walls_then);
                    row.respawns += u64::from(respawns - respawns_then);
                }
                craft.on_route = (route != 0).then_some((route, tick, walls, respawns));
            }
            if ship.standing.lap != craft.lap {
                if craft.lap > 0 {
                    craft.lap_shields.push(ship.physics.shield);
                }
                craft.lap = ship.standing.lap;
            }
            if respawns != craft.respawns {
                craft.respawns = respawns;
                let cause = sim
                    .last_respawn_cause_of(slot)
                    .map_or("?", race::RespawnCause::label);
                match craft.causes.iter_mut().find(|(label, _)| *label == cause) {
                    Some((_, n)) => *n += 1,
                    None => craft.causes.push((cause, 1)),
                }
                let again = craft.run > 0
                    && tick - craft.back_tick < LOOP_TICKS
                    && craft.back_at.distance(position) < LOOP_REACH;
                craft.run = if again { craft.run + 1 } else { 1 };
                if craft.run > craft.worst_run {
                    craft.worst_run = craft.run;
                    craft.worst_run_index = index;
                }
                craft.back_at = position;
                craft.back_tick = tick;
                if events {
                    out.push(format!(
                        "BACK\t{head}\ts{slot}\tt{tick}\t{cause}\tidx {index}\tlap {}\tsince {}",
                        ship.standing.lap,
                        tick - craft.anchor_tick,
                    ));
                }
            }
            let gone = craft.anchor.distance(position) > RADIUS;
            if gone || !live || tick <= oag_race::COUNTDOWN_TICKS {
                let held = tick - craft.anchor_tick;
                if held >= LONG_DWELL && live && gone {
                    out.push(format!(
                        "DWELL\t{head}\ts{slot}\tt{}..{tick}\t{held}\tidx {index}\tat {:.0?}",
                        craft.anchor_tick,
                        craft.anchor.to_array(),
                    ));
                }
                craft.anchor = position;
                craft.anchor_tick = tick;
            } else if tick - craft.anchor_tick > craft.worst_dwell {
                craft.worst_dwell = tick - craft.anchor_tick;
                craft.worst_dwell_index = index;
            }
        }
        if !racing {
            break;
        }
    }
    let sim = &race.core.sim;
    for (slot, craft) in craft.iter_mut().enumerate().skip(first) {
        let ship = &sim.world.ships[slot];
        craft.still_racing = ship.physics.craft_state == oag_physics::CraftState::Racing
            && !ship.standing.finished();
        let end = if let Some(at) = ship.standing.finish_tick {
            format!("finished {at}")
        } else if ship.physics.craft_state == oag_physics::CraftState::Racing {
            format!("OUT lap {} of t{last}", ship.standing.lap)
        } else {
            "destroyed".to_string()
        };
        out.push(format!(
            "CRAFT\t{head}\ts{slot}\t{}\t{}\t{}\t{}\t{}\t{end}\t{:?}\tper-lap shield {:.0?}\tend-of-run shield {:.0}",
            craft.respawns,
            craft.worst_run,
            craft.worst_run_index,
            craft.worst_dwell,
            craft.worst_dwell_index,
            craft.causes,
            craft.lap_shields,
            ship.physics.shield,
        ));
    }
    let sum = |of: fn(&race::RaceSim, usize) -> u32| -> u32 {
        (first..count).map(|slot| of(sim, slot)).sum()
    };
    out.push(format!(
        "RACE\t{head}\thash {:016x}\tended {last}\twalls {}\tput-backs {}\tlaps {}",
        sim.state_hash(),
        sum(race::RaceSim::wall_contact_ticks_of),
        sum(race::RaceSim::respawns_of),
        sum(|sim, slot| sim.world.ships[slot].standing.lap),
    ));
    for (route, row) in tally.iter().enumerate().skip(1) {
        out.push(format!(
            "ROUTE\t{head}\t{route}\tvisits {}\tticks {}\twalls {}\tput-backs {}",
            row.visits, row.ticks, row.walls, row.respawns,
        ));
    }
    Flown {
        rows: out,
        craft: craft.split_off(first),
    }
}

/// Prints one `CRAFT` row per craft: title, circuit, class, level, driver, field, seed, slot, resets,
/// longest run of resets at one place and its line index, longest dwell in ticks and its line
/// index, how the race ended for it, and the causes.
#[test]
#[ignore = "a sweep: set OAG_SWEEP"]
fn stuck_census() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let only = list("OAG_CENSUS_CIRCUITS", "");
    let mut jobs = Vec::new();
    for title in list("OAG_CENSUS_TITLES", "pulse,pulse-ps2,pure,hd,2048,omega") {
        let Some(source) = source_of(&title) else {
            println!("MISSING\t{title}");
            continue;
        };
        for (id, entry) in circuits(&source) {
            if !only.is_empty() && !only.contains(&id) {
                continue;
            }
            for class in list("OAG_CENSUS_CLASSES", "VENOM") {
                for level in list("OAG_CENSUS_LEVELS", "novice,elite") {
                    for driver in list("OAG_CENSUS_DRIVERS", "ours,original") {
                        for field in list("OAG_CENSUS_FIELDS", "field,player") {
                            for seed in list("OAG_CENSUS_SEEDS", "-") {
                                jobs.push(Job {
                                    title: title.clone(),
                                    source: source.clone(),
                                    id: id.clone(),
                                    entry: entry.clone(),
                                    class: class.clone(),
                                    level: oag_ai::Difficulty::from_name(&level)
                                        .expect("a level name"),
                                    original: driver == "original",
                                    player: field == "player",
                                    seed: seed.parse().ok(),
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    let threads = list("OAG_CENSUS_THREADS", "8")[0]
        .parse()
        .expect("a thread count");
    let events = std::env::var_os("OAG_CENSUS_EVENTS").is_some();
    let file = std::env::var_os("OAG_CENSUS_OUT")
        .map(|path| Mutex::new(std::fs::File::create(path).expect("the output file")));
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let rows = fly(job, events).rows.join("\n");
                    match &file {
                        Some(file) => writeln!(file.lock().unwrap(), "{rows}").expect("a row"),
                        None => println!("{rows}"),
                    }
                }
            });
        }
    });
}

/// Which ways round a fork this project's driver has a speed plan for, on every forked circuit
/// of every title: a row per route with whether its plan verified. `OAG_CENSUS_TITLES`,
/// `OAG_CENSUS_CIRCUITS`, `OAG_CENSUS_CLASSES` and `OAG_CENSUS_SEEDS` narrow it.
#[test]
#[ignore = "a sweep: set OAG_SWEEP"]
fn fork_plan_census() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let only = list("OAG_CENSUS_CIRCUITS", "");
    for title in list("OAG_CENSUS_TITLES", "pulse,pulse-ps2,pure,hd,2048,omega") {
        let Some(source) = source_of(&title) else {
            println!("MISSING\t{title}");
            continue;
        };
        for (id, entry) in circuits(&source) {
            if !only.is_empty() && !only.contains(&id) {
                continue;
            }
            for class in list("OAG_CENSUS_CLASSES", "VENOM,FLASH,RAPIER,PHANTOM") {
                for seed in list("OAG_CENSUS_SEEDS", "1") {
                    let loaded = match race::load_sim(&race::Options {
                        source: source.clone(),
                        class: class.clone(),
                        mode: oag_race::Mode::SingleRace,
                        track: Some(entry.clone()),
                        seed: seed.parse().ok(),
                        ..race::Options::default()
                    }) {
                        Ok(loaded) => loaded,
                        Err(e) => {
                            println!("NOLOAD\t{title}\t{id}\t{class}\t{e:#}");
                            continue;
                        }
                    };
                    let mut race = race::Race::start(
                        loaded.setup,
                        race::ViewSetup::headless(),
                        loaded.modules,
                    );
                    if race.core.sim.route_count() == 0 {
                        break;
                    }
                    let clean = race.core.plan_steps().routes_clean.clone();
                    println!("PLANS\t{title}\t{id}\t{class}\t{seed}\t{clean:?}");
                }
            }
        }
    }
}

/// What [`no_craft_gets_stuck`] lets one craft do.
struct Limits {
    /// Put-backs at one place in a row.
    run: u32,
    /// Put-backs in the whole race.
    put_backs: u32,
    /// Ticks inside [`RADIUS`].
    dwell: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            run: 2,
            put_backs: u32::MAX,
            dwell: 360,
        }
    }
}

/// Races one field and holds it to the claim: every craft finishes or is destroyed, and none
/// passes `limits`.
#[track_caller]
fn no_craft_gets_stuck(jobs: Vec<Job>, limits: Limits) {
    for job in jobs {
        let flown = fly(&job, true);
        println!("{}", flown.rows.join("\n"));
        let what = format!(
            "{} {} {:?} seed {:?}",
            job.title, job.id, job.level, job.seed
        );
        assert!(!flown.craft.is_empty(), "{what}: no race");
        for (at, craft) in flown.craft.iter().enumerate() {
            assert!(!craft.still_racing, "{what}: craft {at} never finished");
            assert!(
                craft.worst_run <= limits.run,
                "{what}: craft {at} was put back {} times in a row near line index {}",
                craft.worst_run,
                craft.worst_run_index,
            );
            assert!(
                craft.respawns <= limits.put_backs,
                "{what}: craft {at} was put back {} times",
                craft.respawns,
            );
            assert!(
                craft.worst_dwell <= limits.dwell,
                "{what}: craft {at} stayed in one place for {} ticks near line index {}",
                craft.worst_dwell,
                craft.worst_dwell_index,
            );
        }
    }
}

/// One circuit's races at one class and level, one a seed; none without the disc.
fn races(
    title: &str,
    circuit: &str,
    class: &str,
    level: oag_ai::Difficulty,
    original: bool,
    seeds: std::ops::RangeInclusive<u64>,
) -> Vec<Job> {
    let Some(source) = source_of(title) else {
        return Vec::new();
    };
    let (id, entry) = circuits(&source)
        .into_iter()
        .find(|(id, _)| id == circuit)
        .unwrap_or_else(|| panic!("{title} has no {circuit}"));
    seeds
        .map(|seed| Job {
            title: title.to_string(),
            source: source.clone(),
            id: id.clone(),
            entry: entry.clone(),
            class: class.to_string(),
            level,
            original,
            player: false,
            seed: Some(seed),
        })
        .collect()
}

/// Outpost 7 reversed: a craft of the original's field that misses the bridge's ramp lands on
/// the lower road, and drives on along it (`docs/gameplay/ai.md`, "The re-commit's guards").
#[test]
#[ignore = "needs the Pulse disc in data/images/"]
fn a_craft_under_outpost_7s_bridge_takes_the_lower_road() {
    no_craft_gets_stuck(
        races(
            "pulse",
            "23_Track",
            "VENOM",
            oag_ai::Difficulty::Novice,
            true,
            1..=4,
        ),
        Limits::default(),
    );
}

/// Outpost 7's lower road runs through the ring bridge's structure, and its points author the
/// lane band that keeps the original's driver clear of it (`docs/gameplay/ai.md`, "Who is
/// offered which route"). With the ring's points read instead, a craft of this race drove into
/// the structure and stood there until the end.
#[test]
#[ignore = "needs the Pulse disc in data/images/"]
fn outpost_7s_lower_road_steers_the_originals_field_clear_of_the_bridge() {
    let novice = oag_ai::Difficulty::Novice;
    no_craft_gets_stuck(
        races("pulse", "07_Track", "VENOM", novice, true, 6..=6),
        Limits {
            put_backs: 1,
            ..Limits::default()
        },
    );
}

/// An opponent that stalls on a fork route is put back on that road, where its driver stood on
/// it, and drives on from there (`docs/gameplay/ai.md`, "Put back on a fork route"). Outpost 7's
/// lower road, each craft held still a while after it came onto it until the stall rescue fires.
#[test]
#[ignore = "needs the Pulse disc in data/images/"]
fn a_craft_stalled_on_a_fork_route_is_put_back_on_it() {
    let Some(job) = races(
        "pulse",
        "07_Track",
        "VENOM",
        oag_ai::Difficulty::Novice,
        true,
        6..=6,
    )
    .pop() else {
        return;
    };
    let loaded = race::load_sim(&race::Options {
        source: job.source,
        class: job.class,
        mode: oag_race::Mode::SingleRace,
        difficulty: job.level,
        track: Some(job.entry),
        seed: job.seed,
        ..race::Options::default()
    })
    .expect("loading 07_Track");
    let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    assert!(race.core.sim.use_original_ai(None, job.level.level()));
    let idle = oag_gameplay::PlayerInputs::none();
    let mut put_back = 0;
    // Per slot: ticks spent on the route's own road.
    let mut on_it = [0_u32; 8];
    for _ in 0..6_000 {
        race.tick_sim_only(&idle);
        for slot in 1..8 {
            let driver = &race.core.sim.world.ships[slot].driver;
            on_it[slot] = if driver.branching.entered {
                on_it[slot] + 1
            } else {
                0
            };
            if on_it[slot] != 60 {
                continue;
            }
            let held = race.core.sim.world.ships[slot].physics.body;
            let before = race.core.sim.respawns_of(slot);
            let mut left = 0;
            for tick in 0..600 {
                race.core.sim.world.ships[slot].physics.body = held;
                race.core.sim.world.ships[slot].physics.body.linear_velocity = Vec3::ZERO;
                race.tick_sim_only(&idle);
                if race.core.sim.respawns_of(slot) > before {
                    left = tick;
                    break;
                }
            }
            assert!(left > 0, "craft {slot} was never put back");
            assert_eq!(
                race.core.sim.last_respawn_cause_of(slot),
                Some(race::RespawnCause::Stalled)
            );
            for after in 0..2 {
                let sim = &race.core.sim;
                let ship = &sim.world.ships[slot];
                let at = ship.physics.body.position;
                let stands_on = sim
                    .ai_sample_for(slot, ship.driver.index as usize)
                    .map(|sample| Vec3::from_array(sample.pos))
                    .expect("a sample");
                println!(
                    "craft {slot} +{after}: {:.1} from where it was held, {:.1} from its sample",
                    at.distance(held.position),
                    at.distance(stands_on)
                );
                assert_ne!(ship.driver.branching.route, 0, "craft {slot} left the road");
                assert!(at.distance(held.position) < 30.0, "craft {slot} moved away");
                assert!(
                    at.distance(stands_on) < 10.0,
                    "craft {slot}'s index is elsewhere"
                );
                race.tick_sim_only(&idle);
            }
            put_back += 1;
        }
        if put_back >= 2 {
            return;
        }
    }
    panic!("{put_back} craft came onto the lower road");
}

/// Outpost 7 reversed: a craft of this race stalls on the lower road against the bridge's
/// structure, which stands on the road's middle. Put back on that middle it stalled there again,
/// twenty times, until it was wrecked; the edge of the lane band is clear.
#[test]
#[ignore = "needs the Pulse disc in data/images/"]
fn a_craft_stalled_at_outpost_7s_bridge_is_put_back_beside_it() {
    let novice = oag_ai::Difficulty::Novice;
    no_craft_gets_stuck(
        races("pulse", "23_Track", "VENOM", novice, true, 2..=2),
        Limits {
            put_backs: 1,
            ..Limits::default()
        },
    );
}

/// Wipeout Pure's Manor Top: a hull that turns slower than the one its speed plan was learned on
/// takes the plan's whole speed into the 22-sample gap (`docs/gameplay/ai.md`, "A gap is
/// approached at the plan's pace"). At the hull's share of it, 57 units/s for 90, two of the
/// eight never reached the far side.
#[test]
#[ignore = "needs a Wipeout Pure disc in data/images/"]
fn a_slow_turning_hull_clears_manor_tops_short_gap() {
    no_craft_gets_stuck(
        races(
            "pure",
            "Manor Top",
            "RAPIER",
            oag_ai::Difficulty::Elite,
            false,
            1..=2,
        ),
        Limits {
            put_backs: 3,
            ..Limits::default()
        },
    );
}

/// 2048's `sol`: a craft that keeps falling into the gap at line sample 3556 is put down past it
/// the third time (`docs/gameplay/ai.md`, "The third fall at one place"), under either driver.
#[test]
#[ignore = "needs the decrypted 2048 package in data/extracted/vita/"]
fn a_craft_falls_into_sols_gap_at_most_three_times() {
    for original in [true, false] {
        no_craft_gets_stuck(
            races(
                "2048",
                "sol",
                "PHANTOM",
                oag_ai::Difficulty::Elite,
                original,
                1..=1,
            ),
            Limits::default(),
        );
    }
}

/// A craft our driver has put against the scenery is put back once it has pushed there for four
/// seconds (`docs/gameplay/ai.md`, "A craft pinned in one place"). It used to shuffle on the
/// spot, too fast for the stall rescue: at `mall` until the wall had wrecked it.
#[test]
#[ignore = "needs the Pulse disc in data/images/"]
fn a_craft_pinned_to_the_scenery_is_put_back() {
    let novice = oag_ai::Difficulty::Novice;
    no_craft_gets_stuck(
        races("2048", "mall", "RAPIER", novice, false, 1..=1)
            .into_iter()
            .chain(races("pulse", "07_Track", "PHANTOM", novice, false, 1..=1))
            .collect(),
        Limits::default(),
    );
}
