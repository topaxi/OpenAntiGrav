//! How often a field of seven loses a craft when its grid moves by less than a hand's
//! width, on 2048's circuits and under either blend of the grid walk.
//!
//! A race is chaotic, so one deterministic run says which side of a coin it fell on. This
//! counts the coin: every opponent's start is moved by the same small step along and across
//! the track, and a craft with no flying lap in the window is a lost one.
//!
//! ```sh
//! OAG_SWEEP=1 OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --features extensions \
//!     --run-ignored all --no-capture -E 'test(grid_shift_losses)'
//! ```

use oag_core::math::Vec3;
use oag_raceplay as race;

/// The steps, in units, along and then across the track.
const STEPS: [f32; 7] = [0.0, 0.05, -0.05, 0.1, -0.1, 0.2, -0.2];

/// Two laps of Sol and a margin. A longer circuit needs `OAG_SHIFT_TICKS`: two laps of
/// `bridge` take more than this, and every craft there would read as lost.
const TICKS: &str = "12000";

const FIELD: [&str; 7] = [
    r"feisar2048\3",
    r"feisar2048\3",
    "Piranha",
    r"feisar2048\3",
    "Assegai",
    r"feisar2048\3",
    "Goteki",
];

struct Run {
    flying: Vec<u32>,
    respawns: Vec<u32>,
    down: Vec<bool>,
    events: Vec<String>,
}

fn run(
    source: &str,
    circuit: &str,
    level: oag_ai::Difficulty,
    scale: f32,
    along: f32,
    across: f32,
) -> Run {
    let mut loaded = race::load_sim(&race::Options {
        source: source.to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        difficulty: level,
        track: Some(format!(
            r"Data\art\published\environments\{circuit}\track.vex"
        )),
        grid_teams: FIELD.iter().map(|t| Some((*t).to_string())).collect(),
        ..race::Options::default()
    })
    .unwrap_or_else(|e| panic!("{circuit} does not load: {e:#}"));
    loaded.setup.spline = loaded.setup.spline.with_record_scale(scale);
    let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    let sim = &mut race.core.sim;
    let count = usize::from(sim.ship_count());
    sim.world.ships[0].active = false;
    if std::env::var_os("OAG_SHIFT_ORIGINAL").is_some() {
        assert!(sim.use_original_ai(None, 1), "the original driver flies");
    }
    let mut started = vec![0.0f32; count];
    for slot in 1..count {
        let body = &mut sim.world.ships[slot].physics.body;
        let step: Vec3 = body.forward() * along + body.right() * across;
        body.position += step;
        started[slot] = sim.world.ships[slot].physics.shield;
    }
    let ticks: u32 = std::env::var("OAG_SHIFT_TICKS")
        .unwrap_or_else(|_| TICKS.into())
        .parse()
        .expect("a tick count");
    let mut lap: Vec<u32> = (0..count)
        .map(|s| race.core.sim.world.ships[s].standing.lap)
        .collect();
    let mut out = Run {
        flying: vec![0; count],
        respawns: vec![0; count],
        down: vec![false; count],
        events: Vec::new(),
    };
    for tick in 0..ticks {
        race.tick(&oag_gameplay::PlayerInputs::none());
        for slot in 1..count {
            let sim = &race.core.sim;
            let ship = &sim.world.ships[slot];
            if sim.respawns_of(slot) != out.respawns[slot] {
                out.respawns[slot] = sim.respawns_of(slot);
                out.events.push(format!(
                    "s{slot} t{tick} {:?}@{}",
                    sim.last_respawn_cause_of(slot),
                    ship.driver.index
                ));
            }
            if ship.standing.lap != lap[slot] {
                out.flying[slot] += u32::from(lap[slot] > 1);
                lap[slot] = ship.standing.lap;
            }
        }
    }
    for slot in 1..count {
        let sim = &race.core.sim;
        out.down[slot] = sim.world.ships[slot].physics.shield <= 0.0
            && sim.wall_shield_charged_of(slot) < started[slot] / 2.0;
    }
    out
}

/// `OAG_SHIFT_CIRCUITS` (`sol,mall,tower`) and `OAG_SHIFT_LEVELS` (`ace`) are comma lists,
/// `OAG_SHIFT_TICKS` the window, `OAG_SHIFT_ORIGINAL` hands the field to the original's
/// driver and `OAG_SHIFT_EVENTS` prints every respawn.
#[test]
#[ignore = "a sweep: set OAG_SWEEP"]
fn grid_shift_losses() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let source = source.display().to_string();
    let var = |name: &str, default: &str| std::env::var(name).unwrap_or_else(|_| default.into());
    let circuits = var("OAG_SHIFT_CIRCUITS", "sol,mall,tower");
    let levels = var("OAG_SHIFT_LEVELS", "ace");
    let verbose = std::env::var_os("OAG_SHIFT_EVENTS").is_some();
    let shifts: Vec<(f32, f32)> = STEPS
        .iter()
        .flat_map(|&along| STEPS.iter().map(move |&across| (along, across)))
        .collect();
    for circuit in circuits.split(',') {
        for level_name in levels.split(',') {
            let level = oag_ai::Difficulty::ALL
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(level_name))
                .map(|(_, level)| *level)
                .expect("a level name");
            for (blend, scale) in [
                ("8190/8192", oag_gameplay::grid_walk::RECORD_SCALE),
                ("1/6", oag_gameplay::grid_walk::EXACT_RECORD_SCALE),
            ] {
                let runs: Vec<Run> = shifts
                    .chunks(8)
                    .flat_map(|chunk| {
                        std::thread::scope(|scope| {
                            let workers: Vec<_> = chunk
                                .iter()
                                .map(|&(along, across)| {
                                    let source = &source;
                                    scope.spawn(move || {
                                        run(source, circuit, level, scale, along, across)
                                    })
                                })
                                .collect();
                            workers
                                .into_iter()
                                .map(|w| w.join().unwrap())
                                .collect::<Vec<_>>()
                        })
                    })
                    .collect();
                let mut fields = 0;
                let mut craft = 0;
                let mut total = 0;
                for (&(along, across), run) in shifts.iter().zip(&runs) {
                    let lost: Vec<usize> = (1..run.flying.len())
                        .filter(|&s| run.flying[s] == 0 && !run.down[s])
                        .collect();
                    fields += usize::from(!lost.is_empty());
                    craft += lost.len();
                    total += run.respawns.iter().sum::<u32>();
                    println!(
                        "  {circuit} {level_name} {blend} along {along:+} across {across:+}: lost {lost:?} flying {:?} respawns {:?} down {:?}",
                        &run.flying[1..],
                        &run.respawns[1..],
                        run.down.iter().filter(|d| **d).count()
                    );
                    if verbose {
                        println!("    {}", run.events.join(", "));
                    }
                }
                println!(
                    "SUM {circuit} {level_name} {blend}: {fields} of {} fields lose a craft, {craft} craft, {total} respawns",
                    shifts.len()
                );
            }
        }
    }
}
