//! The committed example modules (`assets/mods/examples/*/ext/*.wasm`) load on this
//! host, so a module built against another layout revision fails here, and stay inside
//! their fuel on a full grid.
//!
//! The examples are a submodule; a checkout without it skips with a line saying so.

use oag_ext_abi::{Craft, Event, Pickup, Slot};
use oag_modhost::{Limits, Module, Observation};

const EXAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/mods/examples");

/// Each example's module, with the limits its `oag-mod.toml` declares; `None` only
/// when the submodule is not checked out.
fn example(dir: &str) -> Option<Module> {
    let root = std::path::Path::new(EXAMPLES).join(dir);
    if !root.join("oag-mod.toml").is_file() {
        return None;
    }
    let module = oag_mod::Mod::open(&root).unwrap_or_else(|e| panic!("{dir}: {e}"));
    let extension = module.manifest.extension.clone().expect("[extension]");
    let name = extension
        .rules
        .map(|rules| rules.module)
        .or(extension.track.map(|track| track.module))
        .expect("a rules or a track module");
    let wasm = module
        .read(&name)
        .unwrap()
        .expect("the committed module is in the mod");
    let limits = Limits {
        memory_pages: extension.memory_pages,
        state_bytes: extension.state_bytes,
        fuel: oag_modhost::FUEL_PER_TICK,
    };
    Some(Module::compile(&wasm, limits).unwrap_or_else(|e| panic!("{dir}: {e}")))
}

/// Fuel per tick on a full grid: eight racing crafts carrying the mod pickup, slot 0 a
/// person holding fire, every craft hitting a wall, firing and crossing a pad on the
/// first tick, then `ticks - 1` quiet ticks.
fn full_grid_fuel(module: &Module, ticks: u64) -> Vec<u64> {
    let crafts: Vec<Craft> = (0..8)
        .map(|slot| Craft {
            pickup: Pickup::Ours,
            person: slot == 0,
            fire_held: slot == 0,
            racing: true,
            shielded: false,
            in_transit: false,
            // One craft on its final lap, so a track module that starts there is measured
            // on its busy ticks.
            lap: if slot == 7 { 3 } else { 2 },
            laps_target: 3,
            shield: 100.0,
            shield_max: 100.0,
            speed_kmh: 400.0,
        })
        .collect();
    let loud: Vec<Event> = (0..8)
        .filter_map(Slot::new)
        .flat_map(|slot| {
            [
                Event::WallContact { slot },
                Event::PickupFire { slot },
                Event::SpeedPad { slot, pad: 1 },
                Event::WeaponPad { slot, pad: 0 },
                Event::TriggerEnter { slot, trigger: 0 },
            ]
        })
        .collect();
    // A track with two speed pads, a weapon pad, a trigger and a route, the same
    // properties on each: Checkpoint Circuit's gate and pit on the trigger.
    let props = [
        (oag_ext_abi::track::prop_key("boost"), 1.5),
        (oag_ext_abi::track::prop_key("checkpoint"), 1.0),
        (oag_ext_abi::track::prop_key("pit"), 1.0),
    ];
    let entity = oag_ext_abi::track::Entity {
        to_world: oag_ext_abi::track::IDENTITY,
        min: [0.0; 3],
        max: [0.0; 3],
        props: &props,
    };
    let mut region = vec![0; oag_ext_abi::track::TRACK_LEN];
    let used = oag_ext_abi::track::write(
        &mut region,
        &props,
        &[entity; 2],
        &[entity],
        &[entity],
        &[],
        &[entity],
    )
    .expect("within the caps");
    let mut state = vec![0; module.limits().state_bytes as usize];
    let mut commands = Vec::new();
    (0..ticks)
        .map(|tick| {
            let events: &[Event] = if tick == 0 { &loud } else { &[] };
            let observation = Observation {
                tick,
                active: 0xff,
                events,
                crafts: &crafts,
                course: Default::default(),
                track: &region[..used],
                speed_pads: 2,
                routes: 1,
            };
            module
                .tick(
                    &observation,
                    &mut state,
                    &mut oag_core::Rng::new(1),
                    &mut commands,
                )
                .unwrap_or_else(|(fault, _)| panic!("tick {tick}: {fault}"))
                .fuel_used
        })
        .collect()
}

#[test]
fn the_committed_examples_load_and_run_a_full_grid_in_budget() {
    for dir in [
        "wall-penalty",
        "gusts",
        "energy-turbo",
        "hillside",
        "checkpoint-circuit",
        "milestones",
        "rival-cue",
        "switchyard",
    ] {
        let Some(module) = example(dir) else {
            eprintln!("{dir}: the mod-examples submodule is not checked out; skipped");
            continue;
        };
        let fuel = full_grid_fuel(&module, 3);
        eprintln!("{dir}: fuel per tick on a full grid {fuel:?}");
        assert!(fuel.iter().all(|f| *f < oag_modhost::FUEL_PER_TICK));
    }
}

/// The commands of `ticks` ticks of the committed Gusts module with `seed`'s stream: it draws
/// through `oag.rng_next`, so the stream alone decides them.
fn gusts(module: &Module, seed: u64, ticks: u64) -> Vec<Vec<oag_ext_abi::Command>> {
    let crafts: Vec<Craft> = (0..8)
        .map(|_| Craft {
            racing: true,
            shield: 100.0,
            shield_max: 100.0,
            ..Craft::default()
        })
        .collect();
    let mut state = vec![0; module.limits().state_bytes as usize];
    let mut rng = oag_core::Rng::new(seed);
    (0..ticks)
        .map(|tick| {
            let observation = Observation {
                tick,
                active: 0xff,
                events: &[],
                crafts: &crafts,
                course: Default::default(),
                track: &[],
                speed_pads: 0,
                routes: 0,
            };
            let mut commands = Vec::new();
            module
                .tick(&observation, &mut state, &mut rng, &mut commands)
                .unwrap_or_else(|(fault, _)| panic!("tick {tick}: {fault}"));
            commands
        })
        .collect()
}

#[test]
fn the_committed_gusts_module_draws_from_the_stream_the_host_hands_it() {
    let Some(module) = example("gusts") else {
        eprintln!("gusts: the mod-examples submodule is not checked out; skipped");
        return;
    };
    assert!(module.draws(), "it imports oag.rng_next");
    let run = gusts(&module, 1, 1_200);
    assert!(run.iter().any(|commands| !commands.is_empty()), "some gust");
    assert_eq!(
        run,
        gusts(&module, 1, 1_200),
        "one stream, one set of gusts"
    );
    assert_ne!(run, gusts(&module, 2, 1_200), "another stream, other gusts");
}

#[test]
fn the_committed_milestones_module_banners_each_lifecycle_event_on_a_person_only() {
    use oag_ext_abi::{Event, Slot};
    let Some(module) = example("milestones") else {
        eprintln!("milestones: the mod-examples submodule is not checked out; skipped");
        return;
    };
    let slot = |i| Slot::new(i).unwrap();
    let crafts: Vec<Craft> = (0..2)
        .map(|i| Craft {
            racing: true,
            person: i == 0,
            ..Craft::default()
        })
        .collect();
    let banners = |event: Event| {
        let mut state = vec![0; module.limits().state_bytes as usize];
        let observation = Observation {
            tick: 0,
            active: 0b11,
            events: &[event],
            crafts: &crafts,
            course: Default::default(),
            track: &[],
            speed_pads: 0,
            routes: 0,
        };
        let mut commands = Vec::new();
        module
            .tick(
                &observation,
                &mut state,
                &mut oag_core::Rng::new(1),
                &mut commands,
            )
            .unwrap_or_else(|(fault, _)| panic!("{fault}"));
        commands
            .iter()
            .filter(|command| matches!(command, oag_ext_abi::Command::HudText { .. }))
            .count()
    };
    for event in [
        Event::RaceStart { slot: slot(0) },
        Event::LapComplete {
            slot: slot(0),
            lap: 1,
        },
        Event::Finish {
            slot: slot(0),
            place: 1,
        },
        Event::Destroyed { slot: slot(0) },
        Event::PutBack { slot: slot(0) },
    ] {
        assert_eq!(banners(event), 1, "{event:?}");
    }
    assert_eq!(
        banners(Event::PutBack { slot: slot(1) }),
        0,
        "an AI craft's banner is not drawn"
    );
    assert_eq!(
        banners(Event::WallContact { slot: slot(0) }),
        0,
        "no banner for a wall"
    );
}

/// The wall time of a full-grid tick of each example on the engine this build runs
/// (`oag_modhost::engine_name`), printed for a person comparing a build with
/// `wasm-interpreter` against one without; nothing is asserted.
/// `OAG_SWEEP=1 cargo nextest run -p oag-raceplay --run-ignored all --no-capture \
/// -E 'test(per_tick_wall_time)'`.
#[test]
#[ignore = "a scratch sweep: prints only; set OAG_SWEEP to run it"]
fn per_tick_wall_time_of_the_examples_on_this_engine() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    const TICKS: u64 = 2_000;
    for dir in [
        "wall-penalty",
        "energy-turbo",
        "hillside",
        "checkpoint-circuit",
    ] {
        let Some(module) = example(dir) else { continue };
        let start = std::time::Instant::now();
        let fuel = full_grid_fuel(&module, TICKS);
        eprintln!(
            "{dir} on {}: {:.1} us per tick, {} fuel a quiet tick",
            oag_modhost::engine_name().unwrap_or("?"),
            start.elapsed().as_secs_f64() * 1e6 / TICKS as f64,
            fuel[TICKS as usize - 1]
        );
    }
}

#[test]
fn the_committed_rival_cue_module_reads_the_pose_section_the_host_writes() {
    use oag_ext_abi::{Course, Pose};
    let Some(module) = example("rival-cue") else {
        eprintln!("rival-cue: the mod-examples submodule is not checked out; skipped");
        return;
    };
    let crafts: Vec<Craft> = (0..2)
        .map(|i| Craft {
            racing: true,
            person: i == 0,
            ..Craft::default()
        })
        .collect();
    let pose = |z: f32, v: f32| Pose {
        position: [0.0, 0.0, z],
        forward: [0.0, 0.0, 1.0],
        up: [0.0, 1.0, 0.0],
        velocity: [0.0, 0.0, v],
    };
    // The words the mod shows after its debounce, for a rival 50 units in front of the person.
    let shown = |rival_speed: f32, forward: [f32; 3]| {
        let mut mine = pose(0.0, 100.0);
        mine.forward = forward;
        let poses = [mine, pose(50.0, rival_speed)];
        let mut state = vec![0; module.limits().state_bytes as usize];
        let mut rng = oag_core::Rng::new(1);
        let mut last = Vec::new();
        for tick in 0..8 {
            let observation = Observation {
                tick,
                active: 0b11,
                events: &[],
                crafts: &crafts,
                course: Course {
                    pose: &poses,
                    ..Course::default()
                },
                track: &[],
                speed_pads: 0,
                routes: 0,
            };
            last.clear();
            module
                .tick(&observation, &mut state, &mut rng, &mut last)
                .unwrap_or_else(|(fault, _)| panic!("{fault}"));
        }
        last.iter()
            .filter_map(|command| match command {
                oag_ext_abi::Command::HudText { text, .. } => Some(text.as_str().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(shown(80.0, [0.0, 0.0, 1.0]), ["GAINING".to_owned()]);
    assert_eq!(shown(120.0, [0.0, 0.0, 1.0]), ["FALLING BACK".to_owned()]);
    assert_eq!(
        shown(80.0, [0.0, 0.0, -1.0]),
        ["ON YOUR TAIL".to_owned()],
        "the heading decides which side the rival is on"
    );
}
