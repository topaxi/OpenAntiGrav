//! Our opponent driver against the recovered original driver over the same
//! circuits, classes and seeds, in races and in the Eliminator
//! (`docs/gameplay/ai.md`, "Ours against the original, head to head").
//!
//! **A scratch board, never run in CI:** every test is `#[ignore]`d and returns
//! at once unless `OAG_SWEEP` is set, and prints rather than asserts. One test
//! per cell (circuit x class), one per Eliminator driver and three null-floor
//! tests, so the matrix is the test axis.
//!
//! "Ours" never calls [`oag_raceplay::RaceSim::use_original_ai`]; "original" calls it
//! with `skill = None` and the difficulty's own rung, as the composition root does for a
//! free race (`oag_game::ai_choice`). A row says `original=false` when the call refused,
//! so the original's column is never quietly ours twice. The player is parked with an
//! empty input (`PlayerInputs::single`), the same for both drivers; the original's
//! rubber band therefore reads the parked player, which is printed as `band_slot`.
//!
//! Per row (`ROW`): lap times (best, mean), finish order and count, wall-contact ticks,
//! craft-contact ticks, eliminations, respawns and shield lost by source (walls
//! charged, craft contact, weapons), with the shield at each lap's end (per-lap) and at
//! the end of the run (end) kept apart. A `RESPAWNS` line splits a row's respawns by cause, with
//! how many came within 180 ticks of that craft's last craft contact. `CELL` lines aggregate a driver over the seeds.
//! `FLOOR` lines run one seed over `perturb::GATE` for each driver: that spread is what
//! a driver difference has to exceed.
//!
//! ```sh
//! OAG_SWEEP=1 OAG_REQUIRE_GAME_DATA=1 cargo nextest run --release -p oag-raceplay \
//!   --run-ignored all --no-capture --test-threads 4 ai_head_to_head_board
//! ```
//!
//! Knobs: `OAG_SEEDS` (default 4), `OAG_ELIM_SEEDS` (default 8), `OAG_PERTURB`,
//! `OAG_NO_PLAYER` (switch the parked player off, so the original's rubber band reads the pack),
//! `OAG_PLAYER_FLIES` (the autopilot flies the player's craft, which fires nothing),
//! `OAG_ELIM_CELL` (an Eliminator's circuit by label, `pulse/05_Track`; default `pulse/16_Track`),
//! `OAG_ELIM_MINUTES` (an Eliminator's cap, default 6),
//! `OAG_ELIM_DIFFICULTY` (`novice`, `elite`, `ace`: the original's Easy, Medium and Hard) and
//! `OAG_ELIM_LOG` (a directory: one JSON-lines event log per Eliminator, read by
//! `scripts/eliminator-chain.py` beside the original's own, `scripts/psp-eliminator-log.py`).

use oag_gameplay::{InputSnapshot, PlayerInputs};
use oag_raceplay as race;

use crate::perturb;

/// A race at VENOM is under 10,000 ticks and three laps at PHANTOM more than a third of
/// that; five game-minutes is past either.
const RACE_TICKS: u64 = 18_000;
/// The Eliminator's cap: `OAG_ELIM_MINUTES` game-minutes, else six.
fn elim_ticks() -> u64 {
    std::env::var("OAG_ELIM_MINUTES")
        .ok()
        .and_then(|minutes| minutes.parse::<u64>().ok())
        .unwrap_or(6)
        * 3600
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Driver {
    Ours,
    Original,
}

impl Driver {
    fn name(self) -> &'static str {
        match self {
            Driver::Ours => "ours",
            Driver::Original => "original",
        }
    }
}

struct Cell {
    label: &'static str,
    source: Option<std::path::PathBuf>,
    track: Option<&'static str>,
    craft: Option<std::path::PathBuf>,
}

fn pulse_cell(label: &'static str, track: &'static str) -> Cell {
    Cell {
        label,
        source: oag_testdata::image("data/images/pulse-psp-usa.chd"),
        track: Some(track),
        craft: None,
    }
}

/// Pure's circuits flown with Pulse's craft, as the Pure campaign in Pulse races them.
fn pure_cell(label: &'static str, track: &'static str) -> Cell {
    Cell {
        label,
        source: oag_testdata::image("data/images/pure-psp-eu.chd")
            .or_else(|| oag_testdata::image("data/images/pure-psp-usa.chd")),
        track: Some(track),
        craft: oag_testdata::image("data/images/pulse-psp-usa.chd"),
    }
}

fn cell_2048() -> Cell {
    Cell {
        label: "2048/cathedral",
        source: oag_testdata::exact("data/extracted/vita/PCSF00007"),
        track: Some(r"Data\art\published\environments\cathedral\track.vex"),
        craft: None,
    }
}

fn cell_hd() -> Cell {
    Cell {
        label: "hd/default",
        source: oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso"),
        track: None,
        craft: None,
    }
}

/// What one run of one driver measured, over the opponents (every craft but the player).
#[derive(Default, Clone)]
struct Run {
    flies: bool,
    band_slot: usize,
    craft: usize,
    /// Every completed lap of every opponent, in ticks.
    laps: Vec<u64>,
    /// Slots in the order they finished, with the tick.
    order: Vec<(usize, u64)>,
    wall_ticks: u32,
    pair_ticks: u32,
    eliminated: u32,
    respawns: u32,
    wall_shield: f32,
    pair_shield: f32,
    weapon_shield: f32,
    /// Shield at each completed lap's end, summed and counted per lap number.
    lap_shield: Vec<(f32, u32)>,
    end_shield: f32,
    /// The tick the run stopped on.
    stopped: u64,
    /// Eliminator only: the tick the event ended on and the kills each slot scored.
    ended: Option<u64>,
    kills: Vec<u32>,
    /// Every respawn: its cause and the ticks since that craft's last craft contact.
    respawn_causes: Vec<(String, Option<u64>)>,
    /// The state hash of every tick, folded into one: two builds that print the same one
    /// flew the same race tick for tick.
    hash: u64,
}

/// How recent a craft contact has to be for a respawn to count as following one.
const RESPAWN_AFTER_CONTACT: u64 = 180;

fn load(cell: &Cell, class: &str, mode: oag_race::Mode, seed: u64) -> Option<race::SimLoad> {
    cell.source.as_ref()?;
    let target = (mode == oag_race::Mode::Eliminator).then_some(5);
    Some(
        race::load_sim(&options(cell, class, mode, seed, target))
            .unwrap_or_else(|e| panic!("{}: {e:#}", cell.label)),
    )
}

/// `cell`'s race, on the title's own Eliminator target where `target` is `None`.
fn options(
    cell: &Cell,
    class: &str,
    mode: oag_race::Mode,
    seed: u64,
    target: Option<u32>,
) -> race::Options {
    let path = |path: &std::path::PathBuf| path.display().to_string();
    race::Options {
        source: cell.source.as_ref().map(path).unwrap_or_default(),
        class: class.to_string(),
        mode,
        eliminator_kill_target: target,
        track: cell.track.map(str::to_string),
        seed: Some(seed),
        difficulty: elim_difficulty(),
        craft_source: cell.craft.as_ref().map(path),
        ..race::Options::default()
    }
}

/// The difficulty every run flies at: `OAG_ELIM_DIFFICULTY`, else the default.
fn elim_difficulty() -> oag_ai::Difficulty {
    std::env::var("OAG_ELIM_DIFFICULTY")
        .ok()
        .map_or_else(oag_ai::Difficulty::default, |name| {
            name.parse()
                .unwrap_or_else(|_| panic!("OAG_ELIM_DIFFICULTY: {name}"))
        })
}

/// One Eliminator's events as JSON lines: grants, spends, shield lost to weapons with
/// who dealt it, kills and deaths, and the field sampled four times a second.
struct ChainLog {
    out: std::io::BufWriter<std::fs::File>,
    held: Vec<Option<oag_tables::weapons::Weapon>>,
    lost: Vec<[f32; 3]>,
    shield: Vec<f32>,
    kills: Vec<u32>,
    down: Vec<bool>,
}

impl ChainLog {
    fn open(driver: Driver, seed: u64, race: &race::Race) -> Option<Self> {
        let dir = std::path::PathBuf::from(std::env::var_os("OAG_ELIM_LOG")?);
        let name = format!("{}-{seed:03}.jsonl", driver.name());
        let file = std::fs::File::create(dir.join(name)).expect("the event log opens");
        let count = race.core.sim.ship_count() as usize;
        let mut log = Self {
            out: std::io::BufWriter::new(file),
            held: vec![None; count],
            lost: vec![[0.0; 3]; count],
            shield: race.core.sim.world.ships[..count]
                .iter()
                .map(|ship| ship.physics.shield)
                .collect(),
            kills: vec![0; count],
            down: vec![false; count],
        };
        let length = race.core.sim.course().map_or(0.0, |course| course.length());
        let full = format!("{:?}", log.shield);
        log.line(&format!(
            r#"{{"head":1,"max":{full},"track_len":{length}}}"#
        ));
        Some(log)
    }

    fn line(&mut self, text: &str) {
        use std::io::Write as _;
        writeln!(self.out, "{text}").expect("the event log is written");
    }

    fn tick(&mut self, tick: u64, sim: &race::RaceSim) {
        let t = tick.saturating_sub(oag_race::COUNTDOWN_TICKS) as f32 / 60.0;
        for slot in 0..self.held.len() {
            let ship = &sim.world.ships[slot];
            let now = ship.pickup.weapon;
            if now != self.held[slot] {
                if let Some(spent) = self.held[slot] {
                    self.line(&format!(r#"{{"spend":[{t:.3},{slot},"{spent:?}"]}}"#));
                }
                if let Some(granted) = now {
                    self.line(&format!(r#"{{"grant":[{t:.3},{slot},"{granted:?}"]}}"#));
                }
                self.held[slot] = now;
            }
            let lost = [
                sim.wall_shield_charged_of(slot),
                sim.pair_shield_lost_of(slot),
                sim.weapon_shield_lost_of(slot),
            ];
            for (source, (now, before)) in lost.iter().zip(self.lost[slot]).enumerate() {
                let amount = now - before;
                if amount > 0.0 {
                    let by = sim.last_damager_of(slot).map_or(-1, i32::from);
                    let had = self.shield[slot];
                    self.line(&format!(
                        r#"{{"dmg":[{t:.3},{slot},{amount:.4},{source},{by},{had:.3}]}}"#
                    ));
                }
            }
            self.lost[slot] = lost;
            self.shield[slot] = ship.physics.shield;
            if ship.standing.kills != self.kills[slot] {
                self.kills[slot] = ship.standing.kills;
                self.line(&format!(r#"{{"kill":[{t:.3},{slot}]}}"#));
            }
            let down = ship.physics.craft_state != oag_physics::CraftState::Racing;
            if down != self.down[slot] {
                self.down[slot] = down;
                self.line(&format!(r#"{{"down":[{t:.3},{slot},{}]}}"#, u8::from(down)));
            }
        }
        if tick.is_multiple_of(15)
            && let Some(course) = sim.course()
        {
            let field: Vec<String> = sim.world.ships[..self.held.len()]
                .iter()
                .map(|ship| {
                    format!(
                        "[{:.2},{},{:.1},{:.1},{}]",
                        ship.physics.shield,
                        u8::from(ship.physics.craft_state == oag_physics::CraftState::Racing),
                        ship.standing.distance(course),
                        ship.physics.body.linear_velocity.length(),
                        u8::from(ship.pickup.weapon.is_some()),
                    )
                })
                .collect();
            self.line(&format!(r#"{{"t":{t:.3},"field":[{}]}}"#, field.join(",")));
        }
    }
}

fn fly(mut loaded: race::SimLoad, driver: Driver, seed: u64, eps: f32, eliminator: bool) -> Run {
    perturb::apply(&mut loaded.setup, eps);
    let difficulty = loaded.setup.difficulty;
    let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    let flies = match driver {
        Driver::Ours => false,
        Driver::Original => race.core.sim.use_original_ai(None, difficulty.level()),
    };
    let parked = PlayerInputs::single(InputSnapshot::new());
    let count = race.core.sim.ship_count() as usize;
    let player = race.core.sim.world.human_slots().next().unwrap_or(0);
    if std::env::var_os("OAG_NO_PLAYER").is_some() {
        // No parked craft for the original's rubber band to read: it reads the pack's middle.
        race.core.sim.world.ships[player].active = false;
    }
    if std::env::var_os("OAG_PLAYER_FLIES").is_some() {
        race.core.sim.set_autopilot(true);
    }
    let measured: Vec<usize> = (0..count).filter(|&s| s != player).collect();
    let mut run = Run {
        flies,
        craft: measured.len(),
        ..Run::default()
    };
    let mut lap = vec![0u32; count];
    let mut lap_started = vec![0u64; count];
    let mut finished = vec![false; count];
    let mut touched_at: Vec<Option<u64>> = vec![None; count];
    let mut respawns = vec![0u32; count];
    let cap = if eliminator { elim_ticks() } else { RACE_TICKS };
    let mut log = eliminator
        .then(|| ChainLog::open(driver, seed, &race))
        .flatten();
    let mut hasher = oag_core::StateHasher::new();
    for tick in 1..=cap {
        race.tick_sim_only(&parked);
        let sim = &race.core.sim;
        hasher.write_u64(sim.state_hash());
        if let Some(log) = log.as_mut() {
            log.tick(tick, sim);
        }
        if tick == 600 {
            run.band_slot = sim.rubber_band_slot();
        }
        for &slot in &measured {
            let ship = &sim.world.ships[slot];
            if sim
                .last_contact_of(slot)
                .is_some_and(|c| c.craft && c.tick + 1 == sim.world.tick)
            {
                touched_at[slot] = Some(tick);
            }
            let now = sim.respawns_of(slot);
            if now > respawns[slot] {
                run.respawn_causes.push((
                    format!("{:?}", sim.last_respawn_cause_of(slot)),
                    touched_at[slot].map(|at| tick - at),
                ));
                respawns[slot] = now;
            }
            let counted_lap = ship.standing.lap != lap[slot];
            if counted_lap {
                if lap[slot] > 0 {
                    run.laps.push(tick - lap_started[slot]);
                    let k = lap[slot] as usize - 1;
                    if run.lap_shield.len() <= k {
                        run.lap_shield.resize(k + 1, (0.0, 0));
                    }
                    run.lap_shield[k].0 += ship.physics.shield;
                    run.lap_shield[k].1 += 1;
                }
                lap[slot] = ship.standing.lap;
                lap_started[slot] = tick;
            }
            if let Some(at) = ship.standing.finish_tick
                && !finished[slot]
            {
                finished[slot] = true;
                run.order.push((slot, at));
                if !counted_lap {
                    run.laps.push(tick - lap_started[slot]);
                }
            }
        }
        if eliminator {
            if sim.world.primary_race().finished {
                run.ended = Some(tick);
                run.stopped = tick;
                break;
            }
        } else if measured.iter().all(|&s| {
            let ship = &sim.world.ships[s];
            ship.standing.finished() || ship.physics.craft_state != oag_physics::CraftState::Racing
        }) {
            run.stopped = tick;
            break;
        }
        run.stopped = tick;
    }
    run.hash = hasher.finish();
    let sim = &race.core.sim;
    let n = measured.len() as f32;
    for &slot in &measured {
        let ship = &sim.world.ships[slot];
        run.wall_ticks += sim.wall_contact_ticks_of(slot);
        run.pair_ticks += sim.pair_contact_ticks_of(slot);
        run.respawns += sim.respawns_of(slot);
        run.wall_shield += sim.wall_shield_charged_of(slot) / n;
        run.pair_shield += sim.pair_shield_lost_of(slot) / n;
        run.weapon_shield += sim.weapon_shield_lost_of(slot) / n;
        run.end_shield += ship.physics.shield / n;
        if eliminator {
            run.eliminated += ship.standing.deaths;
        } else {
            run.eliminated += u32::from(
                !ship.standing.finished()
                    && ship.physics.craft_state != oag_physics::CraftState::Racing,
            );
        }
    }
    run.kills = (0..count)
        .map(|slot| sim.world.ships[slot].standing.kills)
        .collect();
    run
}

fn best_mean(laps: &[u64]) -> (f32, f32) {
    let best = laps.iter().min().copied().unwrap_or(0) as f32 / 60.0;
    let mean = laps.iter().sum::<u64>() as f32 / laps.len().max(1) as f32 / 60.0;
    (best, mean)
}

fn lap_shield_text(run: &Run) -> String {
    run.lap_shield
        .iter()
        .map(|(s, n)| format!("{:.1}", s / (*n).max(1) as f32))
        .collect::<Vec<_>>()
        .join(" ")
}

fn print_row(tag: &str, label: &str, class: &str, driver: Driver, seed: u64, eps: f32, r: &Run) {
    let (best, mean) = best_mean(&r.laps);
    let order: Vec<String> = r.order.iter().map(|(s, _)| s.to_string()).collect();
    let winner = r.order.first().map_or(f32::NAN, |&(_, t)| t as f32 / 60.0);
    println!(
        "{tag} {label} {class} {} original={} seed {seed} eps {eps:e} | best {best:.2}s mean {mean:.2}s \
         laps {} | finished {}/{} order [{}] first {winner:.1}s | wall {} craft {} elim {} resp {} \
         | lost wall {:.1} craft {:.1} weapon {:.1} | shield per-lap [{}] end {:.1} | band_slot {} stop {} hash {:016x}",
        driver.name(),
        r.flies,
        r.laps.len(),
        r.order.len(),
        r.craft,
        order.join(","),
        r.wall_ticks,
        r.pair_ticks,
        r.eliminated,
        r.respawns,
        r.wall_shield,
        r.pair_shield,
        r.weapon_shield,
        lap_shield_text(r),
        r.end_shield,
        r.band_slot,
        r.stopped,
        r.hash,
    );
    if !r.respawn_causes.is_empty() {
        let mut causes: std::collections::BTreeMap<&str, (u32, u32)> = Default::default();
        for (cause, since) in &r.respawn_causes {
            let entry = causes.entry(cause).or_default();
            entry.0 += 1;
            entry.1 += u32::from(since.is_some_and(|t| t <= RESPAWN_AFTER_CONTACT));
        }
        let text: Vec<String> = causes
            .iter()
            .map(|(cause, (n, near))| format!("{cause} {n} ({near} after contact)"))
            .collect();
        println!(
            "RESPAWNS {label} {class} {} seed {seed} | {}",
            driver.name(),
            text.join(", ")
        );
    }
}

fn sweep_on() -> bool {
    std::env::var_os("OAG_SWEEP").is_some()
}

fn seeds() -> u64 {
    std::env::var("OAG_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4)
}

fn elim_seeds() -> u64 {
    std::env::var("OAG_ELIM_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8)
}

fn cell_board(cell: Cell, class: &str) {
    if !sweep_on() || cell.source.is_none() {
        return;
    }
    for driver in [Driver::Ours, Driver::Original] {
        let mut all: Vec<Run> = Vec::new();
        for seed in 1..=seeds() {
            let Some(loaded) = load(&cell, class, oag_race::Mode::SingleRace, seed) else {
                return;
            };
            let run = fly(loaded, driver, seed, 0.0, false);
            if driver == Driver::Original && !run.flies {
                println!(
                    "CELL {} {class} original UNAVAILABLE: use_original_ai refused (no original tables for this title and class); the rows above are ours only",
                    cell.label
                );
                return;
            }
            print_row("ROW", cell.label, class, driver, seed, 0.0, &run);
            all.push(run);
        }
        let laps: Vec<u64> = all.iter().flat_map(|r| r.laps.iter().copied()).collect();
        let (best, mean) = best_mean(&laps);
        let sum = |f: fn(&Run) -> f32| all.iter().map(f).sum::<f32>() / all.len() as f32;
        println!(
            "CELL {} {class} {} original={} seeds {} | best {best:.2}s mean {mean:.2}s | finished {}/{} \
             | wall {:.0} craft {:.0} elim {} resp {} | lost wall {:.1} craft {:.1} weapon {:.1} \
             | end {:.1}",
            cell.label,
            driver.name(),
            all.iter().all(|r| r.flies),
            all.len(),
            all.iter().map(|r| r.order.len()).sum::<usize>(),
            all.iter().map(|r| r.craft).sum::<usize>(),
            sum(|r| r.wall_ticks as f32),
            sum(|r| r.pair_ticks as f32),
            all.iter().map(|r| r.eliminated).sum::<u32>(),
            all.iter().map(|r| r.respawns).sum::<u32>(),
            sum(|r| r.wall_shield),
            sum(|r| r.pair_shield),
            sum(|r| r.weapon_shield),
            sum(|r| r.end_shield),
        );
    }
}

fn floor_board(cell: Cell, class: &str) {
    if !sweep_on() || cell.source.is_none() {
        return;
    }
    for driver in [Driver::Ours, Driver::Original] {
        for &eps in &perturb::GATE {
            let Some(loaded) = load(&cell, class, oag_race::Mode::SingleRace, 1) else {
                return;
            };
            let run = fly(loaded, driver, 1, eps, false);
            if driver == Driver::Original && !run.flies {
                println!("FLOOR {} {class} original UNAVAILABLE", cell.label);
                return;
            }
            print_row("FLOOR", cell.label, class, driver, 1, eps, &run);
        }
    }
}

fn eliminator_board(driver: Driver) {
    if !sweep_on() {
        return;
    }
    let wanted = std::env::var("OAG_ELIM_CELL").unwrap_or_else(|_| "pulse/16_Track".to_string());
    let cell = [p01(), p05(), p13(), p16(), sebenco(), blue_ridge()]
        .into_iter()
        .find(|cell| cell.label == wanted)
        .unwrap_or_else(|| panic!("OAG_ELIM_CELL: {wanted}"));
    let mut ends = Vec::new();
    for seed in 1..=elim_seeds() {
        let Some(loaded) = load(&cell, "VENOM", oag_race::Mode::Eliminator, seed) else {
            return;
        };
        let run = fly(loaded, driver, seed, 0.0, true);
        let end = run.ended.map(|t| t as f32 / 60.0);
        println!(
            "ELIM {} {} original={} seed {seed} | ended {:?}s kills {:?} | deaths {} resp {} wall {} craft {} \
             | lost wall {:.1} craft {:.1} weapon {:.1} | end {:.1} band_slot {} hash {:016x}",
            cell.label,
            driver.name(),
            run.flies,
            end,
            run.kills,
            run.eliminated,
            run.respawns,
            run.wall_ticks,
            run.pair_ticks,
            run.wall_shield,
            run.pair_shield,
            run.weapon_shield,
            run.end_shield,
            run.band_slot,
            run.hash,
        );
        ends.push(end.unwrap_or(f32::INFINITY));
    }
    ends.sort_by(f32::total_cmp);
    println!(
        "ELIMSUM {} original={} seeds {} min {:.1}s median {:.1}s max {:.1}s (unfinished = inf)",
        driver.name(),
        driver == Driver::Original,
        ends.len(),
        ends[0],
        ends[ends.len() / 2],
        ends[ends.len() - 1],
    );
}

macro_rules! cell_test {
    ($name:ident, $cell:expr, $class:literal) => {
        #[test]
        #[ignore = "a scratch sweep: set OAG_SWEEP=1, read the rows"]
        fn $name() {
            cell_board($cell, $class);
        }
    };
}

macro_rules! floor_test {
    ($name:ident, $cell:expr, $class:literal) => {
        #[test]
        #[ignore = "a scratch sweep: set OAG_SWEEP=1, read the rows"]
        fn $name() {
            floor_board($cell, $class);
        }
    };
}

fn p01() -> Cell {
    pulse_cell("pulse/01_Track", r"Data\Environments\01_Track\track.vex")
}
fn p05() -> Cell {
    pulse_cell("pulse/05_Track", r"Data\Environments\05_Track\track.vex")
}
fn p13() -> Cell {
    pulse_cell("pulse/13_Track", r"Data\Environments\13_Track\track.vex")
}
fn p16() -> Cell {
    pulse_cell("pulse/16_Track", r"Data\Environments\16_Track\track.vex")
}
fn sebenco() -> Cell {
    pure_cell(
        "pure/sebenco",
        r"Data\Environments\10_Sebenco_Climb\track.vex",
    )
}
fn blue_ridge() -> Cell {
    pure_cell(
        "pure/blue-ridge",
        r"Data\Environments\07_Blue_Ridge\track.vex",
    )
}

cell_test!(pulse_01_venom, p01(), "VENOM");
cell_test!(pulse_01_phantom, p01(), "PHANTOM");
cell_test!(pulse_05_venom, p05(), "VENOM");
cell_test!(pulse_05_phantom, p05(), "PHANTOM");
cell_test!(pulse_13_venom, p13(), "VENOM");
cell_test!(pulse_13_phantom, p13(), "PHANTOM");
cell_test!(pulse_16_venom, p16(), "VENOM");
cell_test!(pulse_16_phantom, p16(), "PHANTOM");
cell_test!(pure_sebenco_venom, sebenco(), "VENOM");
cell_test!(pure_sebenco_phantom, sebenco(), "PHANTOM");
cell_test!(pure_blue_ridge_venom, blue_ridge(), "VENOM");
cell_test!(pure_blue_ridge_phantom, blue_ridge(), "PHANTOM");
cell_test!(cathedral_2048_venom, cell_2048(), "VENOM");
cell_test!(cathedral_2048_phantom, cell_2048(), "PHANTOM");

floor_test!(floor_pulse_01_venom, p01(), "VENOM");
floor_test!(floor_pure_blue_ridge_venom, blue_ridge(), "VENOM");
floor_test!(floor_cathedral_2048_venom, cell_2048(), "VENOM");

#[test]
#[ignore = "a scratch sweep: set OAG_SWEEP=1, read the rows"]
fn eliminator_ours() {
    eliminator_board(Driver::Ours);
}

#[test]
#[ignore = "a scratch sweep: set OAG_SWEEP=1, read the rows"]
fn eliminator_original() {
    eliminator_board(Driver::Original);
}

/// One hash a race over every mode that loads, both drivers, at `OAG_ELIM_DIFFICULTY`:
/// diff two builds' lines to see which modes a change moves.
#[test]
#[ignore = "a scratch sweep: set OAG_SWEEP=1, read the rows"]
fn mode_hashes() {
    use oag_race::Mode;
    if !sweep_on() {
        return;
    }
    for cell in [p16(), sebenco(), cell_2048(), cell_hd()] {
        if cell.source.is_none() {
            continue;
        }
        for mode in [
            Mode::SingleRace,
            Mode::Tournament,
            Mode::Head2Head,
            Mode::TimeTrial,
            Mode::SpeedLap,
            Mode::Zone,
            Mode::ZoneBattle,
            Mode::Detonator,
            Mode::Eliminator,
        ] {
            for driver in [Driver::Ours, Driver::Original] {
                for seed in 1..=seeds() {
                    let loaded = match race::load_sim(&options(&cell, "VENOM", mode, seed, None)) {
                        Ok(loaded) => loaded,
                        Err(error) => {
                            println!("HASH {} {mode:?} does not load: {error:#}", cell.label);
                            continue;
                        }
                    };
                    let run = fly(loaded, driver, seed, 0.0, mode == Mode::Eliminator);
                    println!(
                        "HASH {} {mode:?} {} original={} seed {seed} stop {} kills {:?} {:016x}",
                        cell.label,
                        driver.name(),
                        run.flies,
                        run.stopped,
                        run.kills,
                        run.hash,
                    );
                }
            }
        }
    }
}
