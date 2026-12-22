//! Lap times and finishing places of this project's driver flying 2048's prototype ships.
//!
//! **A scratch sweep**: needs the Vita 2048 extraction under `data/extracted/vita/`, prints and
//! asserts nothing. Set `OAG_SWEEP=1`, and `OAG_PART=i/n` to run one of `n` independent slices.
//!
//! ```sh
//! OAG_SWEEP=1 cargo nextest run --release -p oag-raceplay --run-ignored all --no-capture ai_2048_prototype_board::
//! ```

use oag_gameplay::PlayerInputs;
use oag_raceplay as race;

const VITA: &str = "data/extracted/vita/PCSF00007";
const FEISAR: &str = r"Feisar2048\4";
const PROTOTYPES: [&str; 5] = [
    FEISAR,
    r"Qirex2048\4",
    r"AG_Systems2048\4",
    r"Piranha2048\4",
    r"Auricom2048\4",
];
/// Five minutes at 60 Hz.
const TICKS: u64 = 18_000;
const LONE: usize = 1;

fn part() -> (usize, usize) {
    std::env::var("OAG_PART")
        .ok()
        .and_then(|p| {
            let (i, n) = p.split_once('/')?;
            Some((i.parse().ok()?, n.parse().ok()?))
        })
        .unwrap_or((0, 1))
}

/// The native circuits, forward only, as `(id, entry)`.
fn circuits() -> Vec<(String, String)> {
    let Some(source) = oag_testdata::exact(VITA) else {
        return Vec::new();
    };
    let mut archives = oag_assets::Archives::open(&source.display().to_string(), oag_2048::TITLE)
        .expect("the 2048 package opens");
    let documents = race::catalogue::documents(
        &mut archives,
        &[
            oag_2048::TITLE.plugin_definition,
            oag_2048::TITLE.track_plugin_definition.expect("split"),
        ],
    );
    race::catalogue::all_tracks(&documents)
        .into_iter()
        .filter(|t| !t.reversed)
        .map(|t| (t.id.clone(), t.entry_name()))
        .collect()
}

fn start(
    entry: &str,
    class: &str,
    seed: u64,
    grid_teams: Vec<Option<String>>,
) -> Option<race::Race> {
    let source = oag_testdata::exact(VITA)?;
    let loaded = race::load(&race::Options {
        source: source.display().to_string(),
        class: class.to_string(),
        mode: oag_race::Mode::SingleRace,
        track: Some(entry.to_string()),
        team: Some(r"Feisar2048\3".to_string()),
        grid_teams,
        seed: Some(seed),
        ..race::Options::default()
    })
    .map_err(|e| eprintln!("{entry}: {e}"))
    .ok()?;
    Some(race::Race::start(loaded.setup, loaded.view, loaded.modules))
}

fn classes() -> Vec<String> {
    std::env::var("OAG_SWEEP_CLASS")
        .unwrap_or_else(|_| "VENOM,RAPIER".to_string())
        .split(',')
        .map(str::to_string)
        .collect()
}

/// One prototype alone on the circuit: its clean laps, wall ticks and respawns.
#[test]
#[ignore = "a scratch sweep: set OAG_SWEEP, read the board"]
fn lone_feisar_prototype() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let (i, n) = part();
    for class in classes() {
        for (index, (id, entry)) in circuits().iter().enumerate() {
            if std::env::var("OAG_ONLY").is_ok_and(|only| !only.split(',').any(|o| o == id)) {
                continue;
            }
            if index % n != i {
                continue;
            }
            let craft = std::env::var("OAG_CRAFT").unwrap_or_else(|_| FEISAR.to_string());
            let Some(mut race) = start(entry, &class, 1, vec![Some(craft.clone())]) else {
                continue;
            };
            for slot in 0..8 {
                race.core.sim.world.ships[slot].active = slot == LONE;
            }
            if std::env::var_os("OAG_FALLS").is_some() {
                let len = race.core.sim.racing_line().len();
                println!(
                    "START\t{id}\tindex={}\tlen={len}",
                    race.core.sim.world.ships[LONE].driver.index
                );
            }
            let mut laps = Vec::new();
            let mut lap = race.core.sim.world.ships[LONE].standing.lap;
            let mut started = 0;
            let mut counts = Vec::new();
            let mut peak = 0;
            let mut fell = 0;
            let mut last = (0, 0.0, 0);
            for tick in 0..TICKS {
                race.tick(&PlayerInputs::none());
                if std::env::var_os("OAG_FALLS").is_some() {
                    let ship = &race.core.sim.world.ships[LONE];
                    let now = race.core.sim.respawns_of(LONE);
                    if now != fell {
                        fell = now;
                        println!(
                            "FALL\t{id}\t{class}\ttick={tick}\tlap={}\t(index,speed,pads)={last:?}",
                            ship.standing.lap
                        );
                    }
                    if tick % 60 == 0 {
                        last = (
                            ship.driver.index,
                            ship.physics.body.linear_velocity.length(),
                            ship.pad_meter.count,
                        );
                    }
                }
                let ship = &race.core.sim.world.ships[LONE];
                peak = peak.max(ship.pad_meter.count);
                if ship.standing.lap != lap {
                    if lap > 1 {
                        laps.push(tick - started);
                    }
                    counts.push(peak);
                    if std::env::var_os("OAG_FALLS").is_some() {
                        println!("LINE\t{id}\tindex={}", ship.driver.index);
                    }
                    peak = 0;
                    started = tick;
                    lap = ship.standing.lap;
                }
            }
            let times: Vec<String> = laps
                .iter()
                .map(|t| format!("{:.2}", *t as f32 / 60.0))
                .collect();
            println!(
                "LONE\t{class}\t{id}\tlaps={}\twall={}\trespawns={}\ttimes={}\tpads={counts:?}",
                laps.len(),
                race.core.sim.wall_contact_ticks_of(LONE),
                race.core.sim.respawns_of(LONE),
                times.join(",")
            );
        }
    }
}

/// Each prototype in a field of seven (the player's slot switched off): where it finishes.
#[test]
#[ignore = "a scratch sweep: set OAG_SWEEP, read the board"]
fn prototype_places() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let (i, n) = part();
    let seeds: u64 = std::env::var("OAG_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4);
    let mut row = 0;
    // `OAG_PLACE_SUFFIX=1` flies each team's craft `1` in the same slot and seed, to compare;
    // `OAG_TICKS` lengthens the cap.
    let suffix = std::env::var("OAG_PLACE_SUFFIX").unwrap_or_else(|_| "4".to_string());
    let cap = std::env::var("OAG_TICKS")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(TICKS);
    for (id, entry) in &circuits() {
        if std::env::var("OAG_ONLY").is_ok_and(|only| !only.split(',').any(|o| o == id)) {
            continue;
        }
        for (p, proto) in PROTOTYPES.iter().enumerate() {
            // `OAG_PROTO=Piranha2048` flies one team's alone.
            if std::env::var("OAG_PROTO").is_ok_and(|only| !proto.starts_with(&only)) {
                continue;
            }
            let proto = proto.replace(r"\4", &format!(r"\{suffix}"));
            for seed in 0..seeds {
                row += 1;
                if (row - 1) % n != i {
                    continue;
                }
                // The grid slot rotates with the seed and the craft, so no prototype
                // starts from one row only.
                let at = (seed as usize + p) % 7;
                let mut teams = vec![None; 7];
                teams[at] = Some(proto.clone());
                let class =
                    std::env::var("OAG_PLACE_CLASS").unwrap_or_else(|_| "VENOM".to_string());
                let Some(mut race) = start(entry, &class, seed, teams) else {
                    continue;
                };
                race.core.sim.world.ships[0].active = false;
                let slot = at + 1;
                let mut ticks = 0;
                while ticks < cap {
                    race.tick(&PlayerInputs::none());
                    ticks += 1;
                    if race.core.sim.world.ships[slot].standing.lap > 3 {
                        break;
                    }
                }
                let place = race.core.places()[slot];
                println!(
                    "PLACE\t{id}\t{proto}\tseed={seed}\tplace={place}\tticks={ticks}\tlap={}\trespawns={}\tshield={:.0}",
                    race.core.sim.world.ships[slot].standing.lap,
                    race.core.sim.respawns_of(slot),
                    race.core.sim.world.ships[slot].physics.shield
                );
            }
        }
    }
}

/// How the learned speed plan moves with the counted pads: the same craft planned with the
/// engine amount of no, half and all pads.
#[test]
#[ignore = "a scratch sweep: set OAG_SWEEP, read the board"]
fn plan_by_pad_count() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    for (id, entry) in &circuits() {
        for class in classes() {
            let Some(mut race) = start(entry, &class, 1, vec![Some(FEISAR.to_string())]) else {
                continue;
            };
            let base = race.core.sim.world.ships[LONE].handling;
            let plans: Vec<_> = [-0.25, 0.0, 0.25]
                .into_iter()
                .map(|offset| {
                    let mut handling = base;
                    handling.engine.amount += offset;
                    race.core.sim.world.ships[LONE].handling = handling;
                    race.core.sim.build_speed_plan(LONE)
                })
                .collect();
            let n = plans[1].0.len().max(1);
            let diff = |k: usize| {
                let (mut mean, mut max) = (0.0f32, 0.0f32);
                for i in 0..n {
                    let d = (plans[k].0.target(i) - plans[1].0.target(i)).abs();
                    let d = if d.is_finite() { d } else { 0.0 };
                    mean += d / n as f32;
                    max = max.max(d);
                }
                format!("mean={mean:.2} max={max:.2}")
            };
            let laps: Vec<_> = plans
                .iter()
                .map(|(_, r)| (r.verify_lap_ticks, r.verify_contacts, r.verify_respawns))
                .collect();
            println!(
                "PLAN\t{class}\t{id}\tbase={:.3}\tno-pads {}\tall-pads {}\tlaps={laps:?}",
                base.engine.amount,
                diff(0),
                diff(2)
            );
        }
    }
}
