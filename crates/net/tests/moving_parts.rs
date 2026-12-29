//! A network race on a track file where something moves (`docs/physics/moving-collision.md`, "In a
//! race"), no disc: a floor slides under the first straight by the race's clock, and a gate waits
//! for the first craft through a box before it.

use oag_net::client::Client;
use oag_net::host::Host;
use oag_net::link::{Clock, Conditions, Link, Loopback, Shim};
use oag_net::wire::RaceParams;
use oag_raceplay::extensions::{Prepared, Track, TrackProps, prepare};
use oag_raceplay::{Race, ViewSetup, track_race};
use oag_trackfile::art::motion::Repeat;

use crate::loopback::{Pace, drive, params, pilot};

/// The Blender add-on's example, with its gate started by a box two points of the line past the
/// grid, and with `back` sent back by one two points further on, in the middle of its way.
fn circuit(back: bool) -> oag_trackfile::Track {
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
    if back {
        let open = format!("{}/open", track.id);
        triggers.push(trigger(4, &open));
        gate.back = Some(oag_trackfile::art::motion::Back {
            on: open.clone(),
            value: None,
        });
        channels.push(open);
    }
    track.triggers = triggers;
    track.channels = channels;
    track
}

fn race(params: &RaceParams, back: bool) -> Box<Race> {
    let track = circuit(back);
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
    let modules: Prepared = prepare(&[], "wipeout-pulse", None, modded, None, &mut Vec::new());
    let setup = track_race::setup(track, track_race::ship(), params.seed);
    let mut race = Box::new(Race::start(setup, ViewSetup::headless(), modules));
    oag_net::race::prepare(&mut race, params).expect("prepares");
    race
}

/// Two people race on it over a link that loses and delays: both agree with the server on every
/// confirmed tick, corrections and all, and all three have the gate started on the same tick.
#[test]
fn a_network_race_agrees_on_what_moves() {
    agrees(false);
}

/// And on a gate that is sent back while it moves.
#[test]
fn a_network_race_agrees_on_a_gate_that_turns_round() {
    let words = agrees(true);
    assert_eq!(words[2] & 3, 2, "it never went back: {words:?}");
    assert!(
        words[1] > 0 && words[2] >> 2 == 1,
        "not in mid-movement: {words:?}"
    );
}

fn agrees(back: bool) -> Vec<u64> {
    let params = params(2);
    let clock = Clock::default();
    let mut host = Host::new(race(&params, back), params.clone());
    let mut clients: Vec<_> = (0..2u32)
        .map(|n| {
            let raced = race(&params, back);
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
    let totals = drive(&mut host, &mut clients, 900, &pace);
    let started = host.race().core.sim.mover_words().collect::<Vec<_>>();
    assert!(started[0] > 0, "nobody set the gate off");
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
    let mut ran = race(&params, false);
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
    let mut world = race(&params, false);
    world.core.sim.adopt_server_state(&state).expect("its own");
    assert_eq!(oag_net::weapon_sync::digest(&world.core.sim), before);
    // The same world but for the start.
    let after = ran.core.sim.mover_words().collect::<Vec<_>>();
    ran.core.sim.world = world.core.sim.world.clone();
    assert_eq!(ran.core.sim.mover_words().collect::<Vec<_>>(), after);
    assert_ne!(oag_net::weapon_sync::digest(&ran.core.sim), before);
}
