//! A network race on a track file where something moves (`docs/physics/moving-collision.md`, "In a
//! race"), no disc: a floor slides under the first straight by the race's clock, and a gate waits
//! for the first craft through a box before it.

use oag_net::client::Client;
use oag_net::host::Host;
use oag_net::link::{Clock, Conditions, Link, Loopback, Shim};
use oag_net::wire::RaceParams;
use oag_raceplay::extensions::{Declared, Prepared, Scope, Source, Track, TrackProps, prepare};
use oag_raceplay::{Race, ViewSetup, track_race};
use oag_trackfile::art::motion::Repeat;

use crate::loopback::{Pace, drive, params, pilot};

/// What the gate of the race does.
#[derive(Clone, Copy, PartialEq)]
enum Goes {
    /// Starts when somebody is in the first box.
    Once,
    /// And is sent back by the second, in the middle of its way.
    Back,
    /// Is shut, and gives way to whoever waits.
    ByItself,
    /// Is sent to and fro by the race's clock, where the race's seed says so.
    ByTheClock,
    /// Is sent on and back by a mod's module.
    ByAModule,
}

/// The Blender add-on's example, with its gate started by a box two points of the line past the
/// grid, and a second box two points further on.
fn circuit(gate_goes: Goes) -> oag_trackfile::Track {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../trackfile/tests/fixtures/blender_moving.track.toml");
    let mut track = oag_trackfile::read(&file).expect("the example").track;
    let gate = (track.movers.iter_mut())
        .find(|mover| mover.name.contains("gate"))
        .expect("the example has a gate");
    let channel = format!("{}/shut", track.id);
    gate.on = Some(channel.clone());
    gate.repeat = Repeat::Clamp;
    let grid = oag_core::math::Vec3::from(track.start.position);
    let line = &track.ai.paths[0].points;
    let away = |at: usize| oag_core::math::Vec3::from(line[at].pos).distance(grid);
    let nearest = (0..line.len())
        .min_by(|&a, &b| away(a).total_cmp(&away(b)))
        .expect("a line");
    let mut to_world = [0.0; 16];
    for axis in 0..4 {
        to_world[axis * 5] = 1.0;
    }
    let trigger = |points: usize, channel: &str| {
        let mut to_world = to_world;
        to_world[12..15].copy_from_slice(&line[(nearest + points) % line.len()].pos);
        oag_trackfile::props::Trigger {
            name: format!("{points} past the grid"),
            to_world,
            min: [-40.0; 3],
            max: [40.0; 3],
            props: Default::default(),
            emits: Some(channel.to_owned()),
        }
    };
    let mut triggers = vec![trigger(2, &channel)];
    let mut channels = vec![channel];
    if gate_goes == Goes::Back {
        let open = format!("{}/open", track.id);
        triggers.push(trigger(4, &open));
        gate.back = Some(oag_trackfile::art::motion::Back {
            on: open.clone(),
            value: None,
            gives_way: oag_trackfile::art::motion::Back::GIVES_WAY,
        });
        channels.push(open);
    }
    if gate_goes == Goes::ByItself {
        // Shut from the start to one second after its order, which nobody gives.
        let part = &mut gate.parts[0];
        let open = oag_core::math::Vec3::from(part.moves[0].1);
        let away = |to: [f32; 3]| oag_core::math::Vec3::from(to).distance(open);
        let shut = (part.moves.iter().map(|key| key.1))
            .max_by(|&a, &b| away(a).total_cmp(&away(b)))
            .expect("it moves");
        part.moves = vec![(0.0, shut), (1.0, open.to_array())];
        part.translation = shut;
        gate.back = Some(oag_trackfile::art::motion::Back {
            on: format!("{}/open", track.id),
            value: None,
            gives_way: 2.0,
        });
        triggers.clear();
    }
    if gate_goes == Goes::ByTheClock {
        let open = format!("{}/open", track.id);
        gate.on_value = Some(2.0);
        gate.back = Some(oag_trackfile::art::motion::Back {
            on: open.clone(),
            value: None,
            gives_way: 0.0,
        });
        let send = |channel: &str, after, values: &[f32]| oag_trackfile::sends::Send {
            channel: channel.to_owned(),
            on: oag_trackfile::sends::On::Go,
            after,
            every: Some(2.0),
            values: values.to_vec(),
        };
        track.sends = vec![send(&channels[0], 1.0, &[1.0, 2.0]), send(&open, 1.5, &[])];
        channels.push(open);
        triggers.clear();
    }
    if gate_goes == Goes::ByAModule {
        gate.on = Some("test.gate/shut".into());
        gate.back = Some(oag_trackfile::art::motion::Back {
            on: "test.gate/open".into(),
            value: None,
            gives_way: 0.0,
        });
        triggers.clear();
        channels.clear();
    }
    track.triggers = triggers;
    track.channels = channels;
    track
}

/// A module that sends the gate on in tick 400 and back in tick 440, half way.
fn module() -> Source {
    const IO: usize = 1024;
    const REPLY: usize = IO + oag_ext_abi::REPLY_AT;
    let send = |tick: u32, channel: &str| {
        format!(
            "(if (i64.eq (i64.load (i32.const {at})) (i64.const {tick}))
               (then (i32.store (i32.const {REPLY}) (i32.const 1))
                     (i32.store8 (i32.const {command}) (i32.const 23))
                     (f32.store (i32.const {value}) (f32.const 1))
                     (i32.store (i32.const {word}) (i32.const {key}))))",
            at = IO + oag_ext_abi::TICK_AT,
            command = REPLY + 4,
            value = REPLY + 4 + oag_ext_abi::COMMAND_VALUE,
            word = REPLY + 4 + oag_ext_abi::COMMAND_WORD,
            key = oag_ext_abi::channel_key(channel) as i32,
        )
    };
    let publishes = ["test.gate/shut", "test.gate/open"];
    let wasm = wat::parse_str(format!(
        r#"(module (memory (export "memory") 1)
            (func (export "oag_abi") (result i32) i32.const {abi})
            (func (export "oag_io") (result i32) i32.const {IO})
            (func (export "tick") (result i32) {on} {back} i32.const 0))"#,
        abi = oag_ext_abi::ABI_WORD,
        on = send(400, publishes[0]),
        back = send(440, publishes[1]),
    ))
    .expect("the guest assembles");
    Source {
        mod_id: "test.gate".to_owned(),
        version: "1.0.0".to_owned(),
        module: "test.wasm".to_owned(),
        titles: Vec::new(),
        api: 1,
        memory_pages: 1,
        state_bytes: 0,
        drives_ai_pickup: false,
        scope: Scope::Rules,
        read: std::sync::Arc::new(move || Ok(wasm.clone())),
        strings: std::sync::Arc::new(|_| Default::default()),
        icons: Vec::new(),
        effects: Vec::new(),
        shaders: Vec::new(),
        sounds: Vec::new(),
        files: std::sync::Arc::new(|_| Err("no files".into())),
        pickup: None,
        pickup_titles: Vec::new(),
        pickup_odds: Vec::new(),
        options: Default::default(),
        channels: Declared {
            publishes: publishes.map(str::to_owned).to_vec(),
            listens: Vec::new(),
        },
    }
}

fn race(params: &RaceParams, gate_goes: Goes) -> Box<Race> {
    let track = circuit(gate_goes);
    let props = TrackProps {
        triggers: track.triggers.clone(),
        ..TrackProps::default()
    };
    let modded = Track {
        name: "test",
        props: &props,
        speedup_pads: &[],
        weapon_pads: &[],
        paths: &[],
        routes: &[],
    };
    let sources = if gate_goes == Goes::ByAModule {
        vec![module()]
    } else {
        Vec::new()
    };
    let mut report = Vec::new();
    let modules: Prepared = prepare(&sources, "wipeout-pulse", None, modded, None, &mut report);
    assert!(report.iter().all(|l| !l.contains("left out")), "{report:?}");
    let setup = track_race::setup(track, track_race::ship(), params.seed);
    let mut race = Box::new(Race::start(setup, ViewSetup::headless(), modules));
    oag_net::race::prepare(&mut race, params).expect("prepares");
    race
}

/// Two people race on it over a link that loses and delays: both agree with the server on every
/// confirmed tick, corrections and all, and all three have the gate started on the same tick.
#[test]
fn a_network_race_agrees_on_what_moves() {
    agrees(Goes::Once);
}

/// And on a gate that is sent back while it moves.
#[test]
fn a_network_race_agrees_on_a_gate_that_turns_round() {
    let words = agrees(Goes::Back);
    assert_eq!(words[2] & 3, 2, "it never went back: {words:?}");
    assert!(
        words[1] > 0 && words[2] >> 2 == 1,
        "not in mid-movement: {words:?}"
    );
}

/// And on the tick one gives way to somebody who has waited for it.
#[test]
fn a_network_race_agrees_on_a_gate_that_gives_way() {
    let words = agrees(Goes::ByItself);
    // The lights go out at tick 272.
    assert!(words[0] > 272 + 120, "too soon: {words:?}");
}

/// And on one that goes by the race's clock and a value picked from its seed.
#[test]
fn a_network_race_agrees_on_what_the_clock_sends() {
    let words = agrees(Goes::ByTheClock);
    // Two orders at the least, one of them back.
    assert!(words[0] > 272 + 120 && words[2] >> 2 == 1, "{words:?}");
}

/// And on one a module of the host's mods sends, where every machine runs the module.
#[test]
fn a_network_race_agrees_on_what_a_module_sends() {
    let words = agrees(Goes::ByAModule);
    assert_eq!(words[0], 441, "sent back in tick 440: {words:?}");
    assert_eq!((words[1], words[2] & 3), (40, 2), "{words:?}");
}

fn agrees(gate_goes: Goes) -> Vec<u64> {
    let params = params(2);
    let clock = Clock::default();
    let mut host = Host::new(race(&params, gate_goes), params.clone());
    let mut clients: Vec<_> = (0..2u32)
        .map(|n| {
            let raced = race(&params, gate_goes);
            let (server_end, client_end) = Loopback::pair();
            host.join(Box::new(server_end));
            let link: Box<dyn Link> = Box::new(Shim::with_clock(
                client_end,
                Conditions {
                    one_way: web_time::Duration::from_millis(40),
                    loss: 0.1,
                    ..Conditions::default()
                },
                clock.clone(),
            ));
            (
                Client::connect(link, &format!("client {n}")),
                raced,
                pilot(n * 3),
            )
        })
        .collect();
    let pace = Pace::Virtual(clock, std::time::Duration::from_micros(16_667));
    // An opponent has to be half way round for the last.
    let ticks = if gate_goes == Goes::ByItself {
        2400
    } else {
        900
    };
    let totals = drive(&mut host, &mut clients, ticks, &pace);
    let started = host.race().core.sim.mover_words().collect::<Vec<_>>();
    assert!(started[0] > 0, "the gate never moved");
    for ((_, race, _), total) in clients.iter().zip(&totals) {
        assert_eq!(total.hash_mismatches, 0, "{total:?}");
        assert!(total.hash_matches > 500, "{total:?}");
        assert!(total.corrections > 0, "nothing was corrected: {total:?}");
        assert_eq!(race.core.sim.mover_words().collect::<Vec<_>>(), started);
    }
    started
}

/// A gate somebody else has set off is a difference the client corrects by itself: it may move no
/// craft for a long time.
#[test]
fn the_digest_knows_a_gate_that_was_set_off() {
    let params = params(1);
    let mut ran = race(&params, Goes::Once);
    let before = oag_net::weapon_sync::digest(&ran.core.sim);
    let state = ran.core.sim.server_state();
    let mut held = oag_gameplay::InputSnapshot::EMPTY;
    while ran.core.sim.mover_words().next() == Some(0) {
        held.buttons
            .begin_frame(oag_gameplay::input::Button::Cross.bit());
        ran.tick(&oag_gameplay::PlayerInputs::single(held));
        ran.core.sim.drain_cues();
        assert!(ran.core.sim.world.tick < 1200, "nobody set it off");
    }
    let mut world = race(&params, Goes::Once);
    world.core.sim.adopt_server_state(&state).expect("its own");
    assert_eq!(oag_net::weapon_sync::digest(&world.core.sim), before);
    // The same world but for the start.
    let after = ran.core.sim.mover_words().collect::<Vec<_>>();
    ran.core.sim.world = world.core.sim.world.clone();
    assert_eq!(ran.core.sim.mover_words().collect::<Vec<_>>(), after);
    assert_ne!(oag_net::weapon_sync::digest(&ran.core.sim), before);
}
