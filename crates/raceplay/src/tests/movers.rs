//! A race on a circuit where something moves (`docs/physics/moving-collision.md`, "In a race"),
//! with no disc: the example of the Blender add-on, and our own oval with a gate across it.

use oag_gameplay::PlayerInputs;
use oag_mesh::mesh::Cue;
use oag_physics::collide::moving::{Run, Way};
use oag_physics::{CraftState, Raycaster};
use oag_trackfile::art::motion::{Back, Repeat};
use oag_trackfile::moving::{Mover, Part, Trapped};
use oag_vex::collision::{CollisionMesh, CollisionNode, SurfaceKind};

use super::*;
use crate::extensions::{Prepared, Track as Modded, TrackProps, prepare};
use crate::respawn::RespawnCause;
use crate::track_race;

/// Where the gate stands: the oval's sample, half a stretch past the speed pad.
pub(super) const AT: usize = 22;
/// How far aside the gate stands when it is open.
const ASIDE: f32 = 60.0;

fn example() -> oag_trackfile::Track {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../trackfile/tests/fixtures/blender_moving.track.toml");
    oag_trackfile::read(&file).expect("the example").track
}

pub(super) fn start(track: oag_trackfile::Track, craft: u8) -> Race {
    start_seeded(track, craft, 7)
}

pub(super) fn start_seeded(track: oag_trackfile::Track, craft: u8, seed: u64) -> Race {
    start_with(track, craft, seed, &[])
}

pub(super) fn start_with(
    track: oag_trackfile::Track,
    craft: u8,
    seed: u64,
    sources: &[crate::extensions::Source],
) -> Race {
    let props = TrackProps {
        triggers: track.triggers.clone(),
        ..TrackProps::default()
    };
    let modded = Modded {
        name: "test",
        props: &props,
        speedup_pads: &[],
        weapon_pads: &[],
        paths: &[],
        routes: &[],
    };
    let mut report = Vec::new();
    let modules = prepare(sources, "wipeout-pulse", None, modded, None, &mut report);
    assert!(report.iter().all(|l| !l.contains("left out")), "{report:?}");
    let setup = track_race::setup(track, track_race::ship(), seed);
    race_of(setup, modules, craft)
}

fn race_of(setup: SimSetup, modules: Prepared, craft: u8) -> Race {
    let mut race = Race::start(setup, ViewSetup::headless(), modules);
    race.core.sim.world.ship_count = craft;
    race.fly_camera_craft_as(oag_title::demo::CameraCraft::Autopilot);
    race
}

pub(super) fn run(race: &mut Race, ticks: usize) {
    for _ in 0..ticks {
        race.tick(&PlayerInputs::none());
        race.core.sim.drain_cues();
    }
}

/// A block across the whole road at sample `at` of path `path`, moved aside and back by `keys`: a
/// second and how far aside, `1` clear of the road.
fn gate(
    track: &mut oag_trackfile::Track,
    path: usize,
    at: usize,
    keys: &[(f32, f32)],
    repeat: Repeat,
) {
    let point = track.ai.paths[path].points[at];
    let (lateral, tangent) = (Vec3::from(point.lateral), Vec3::from(point.tangent));
    let corner = |x: f32, y: f32, z: f32| (lateral * x + Vec3::Y * y + tangent * z).to_array();
    let vertices: Vec<[f32; 3]> = [-3.0, 3.0]
        .into_iter()
        .flat_map(|z| {
            [(-22.0, -4.0), (22.0, -4.0), (-22.0, 20.0), (22.0, 20.0)].map(|(x, y)| corner(x, y, z))
        })
        .collect();
    // Each face twice, once wound either way: which side is out does not matter here.
    let faces: [[u16; 4]; 4] = [[0, 1, 2, 3], [4, 5, 6, 7], [0, 2, 4, 6], [1, 3, 5, 7]];
    let triangles = faces
        .into_iter()
        .flat_map(|[a, b, c, d]| [[a, b, c], [b, d, c], [a, c, b], [b, c, d]])
        .collect();
    let like = track.nodes[0].geometry.clone();
    let mut geometry = like;
    geometry.meshes = vec![CollisionMesh {
        vertex_scalars: vec![1.0; vertices.len()],
        vertices,
        triangles,
        chunks: Vec::new(),
    }];
    let node = track.nodes.len();
    track.nodes.push(CollisionNode {
        kind: SurfaceKind::Wall,
        node_index: node,
        name: Some("gate".to_string()),
        geometry,
    });
    let place = |aside: f32| (Vec3::from(point.pos) + lateral * (ASIDE * aside)).to_array();
    track.movers.push(Mover {
        name: format!("gate {node}"),
        repeat,
        on: None,
        on_value: None,
        back: None,
        parts: vec![Part {
            node,
            translation: place(keys[0].1),
            rotation: [0.0, 0.0, 0.0, 1.0],
            moves: keys.iter().map(|&(at, aside)| (at, place(aside))).collect(),
            turns: Vec::new(),
            carries: true,
        }],
    });
}

pub(super) fn gated(keys: &[(f32, f32)], repeat: Repeat) -> oag_trackfile::Track {
    let mut track = oag_trackfile::fixture::oval();
    gate(&mut track, 0, AT, keys, repeat);
    track
}

/// Has the first animation of `track` start when a craft flies through a box at sample `at` of
/// path 0.
pub(super) fn trigger(track: &mut oag_trackfile::Track, at: usize) {
    let channel = format!("{}/open", track.id);
    let mut to_world = oag_ext_abi::track::IDENTITY;
    to_world[12..15].copy_from_slice(&track.ai.paths[0].points[at].pos);
    track.channels = vec![channel.clone()];
    track.triggers = vec![oag_trackfile::props::Trigger {
        name: "before".into(),
        to_world,
        min: [-30.0; 3],
        max: [30.0; 3],
        props: Default::default(),
        emits: Some(channel.clone()),
    }];
    track.movers[0].on = Some(channel);
}

/// [`gated`] with a box before the gate that opens it.
fn triggered() -> oag_trackfile::Track {
    let mut track = gated(
        &[(0.0, 0.0), (1.0, 1.0), (4.0, 1.0), (5.0, 0.0)],
        Repeat::Clamp,
    );
    trigger(&mut track, AT - 8);
    track
}

/// How far the gate's collision is aside.
fn aside(race: &Race) -> f32 {
    let sim = &race.core.sim;
    let part = &sim.collision.parts()[0];
    let bounds = part.bounds_at(part.elapsed(sim.world.tick, sim.movers.runs()));
    let start = part.bounds_at(0);
    bounds.min.distance(start.min)
}

fn ships(race: &Race) -> std::ops::Range<usize> {
    0..usize::from(race.core.sim.world.ship_count)
}

/// The field laps the example, where a bridge slides over a gap and a gate shuts every ten
/// seconds: nobody is put back at either, and somebody has waited.
#[test]
fn a_field_laps_the_example_and_waits_at_its_gate() {
    let mut race = start(example(), 8);
    let mut waited = [false; 8];
    let mut lowest = [100.0f32; 8];
    for _ in 0..7200 {
        run(&mut race, 1);
        let sim = &race.core.sim;
        for slot in ships(&race) {
            waited[slot] |= sim
                .movers
                .held
                .of(slot)
                .is_some_and(|ceiling| ceiling < 40.0);
            lowest[slot] = lowest[slot].min(sim.world.ships[slot].physics.shield);
        }
    }
    let sim = &race.core.sim;
    for slot in ships(&race) {
        assert!(sim.world.ships[slot].standing.lap >= 3, "slot {slot}");
        // One craft is shut in on the grid and put back there, with or without what moves.
        let cause = sim.last_respawn_cause[slot];
        assert!(
            matches!(cause, None | Some(RespawnCause::Stalled)) && sim.respawns_of(slot) <= 1,
            "slot {slot}: {cause:?}, {} times",
            sim.respawns_of(slot)
        );
    }
    assert!(waited.contains(&true), "nobody met the gate shut");
}

/// A gate that shuts for longer than anybody may stand still: they wait it out, and are not put
/// back for standing.
#[test]
fn a_craft_waits_out_a_gate_that_is_shut_for_long() {
    let keys = [
        (0.0, 0.0),
        (28.0, 0.0),
        (30.0, 1.0),
        (36.0, 1.0),
        (38.0, 0.0),
    ];
    let mut race = start(gated(&keys, Repeat::Loop), 3);
    let gate = Vec3::from(oag_trackfile::fixture::oval().ai.paths[0].points[AT].pos);
    // Craft 1 starts beside this oval's road and is put back on it, with or without a gate.
    run(&mut race, 6 * 60);
    let before: Vec<u32> = ships(&race)
        .map(|slot| race.core.sim.respawns_of(slot))
        .collect();
    let mut near = f32::MAX;
    for _ in 6 * 60..26 * 60 {
        run(&mut race, 1);
        for ship in &race.core.sim.world.ships[..3] {
            near = near.min(ship.physics.body.position.distance(gate));
        }
    }
    assert!(
        (12.0..75.0).contains(&near),
        "stopped {near} units before it"
    );
    for slot in ships(&race) {
        let respawns = race.core.sim.respawns_of(slot);
        assert_eq!(respawns, before[slot], "slot {slot} was put back");
        let speed = race.core.sim.world.ships[slot].physics.body.linear_velocity;
        assert!(speed.length() < 12.0, "slot {slot} at {speed}");
    }
    run(&mut race, 11 * 60);
    for slot in ships(&race) {
        let sim = &race.core.sim;
        let respawns = sim.respawns_of(slot);
        assert_eq!(respawns, before[slot], "slot {slot} was put back");
        let sample = sim.world.ships[slot].driver.index as usize;
        let place = sim.line_of(slot).point(sample).distance(gate);
        assert!(place > 100.0, "slot {slot} is {place} units from the gate");
    }
}

/// Puts craft 0 where the gate will shut on it, at rest and with nobody flying it.
fn caught_race(trapped: Trapped, mode: Mode) -> Race {
    let mut track = gated(
        &[(0.0, 1.0), (8.0, 1.0), (8.6, 0.0), (12.0, 0.0), (14.0, 1.0)],
        Repeat::Loop,
    );
    track.trapped = trapped;
    let place = Vec3::from(track.ai.paths[0].points[AT].pos);
    let lateral = Vec3::from(track.ai.paths[0].points[AT].lateral);
    let setup = SimSetup {
        mode,
        ..track_race::setup(track, track_race::ship(), 7)
    };
    let mut race = race_of(setup, Prepared::default(), 1);
    run(&mut race, 460);
    race.core.sim.set_autopilot(false);
    race.core.sim.world.controllers[0] = oag_gameplay::Controller::Local;
    let body = &mut race.core.sim.world.ships[0].physics.body;
    // Against the wall the gate runs up to.
    body.position = place - lateral * 15.0 + Vec3::Y * 5.0;
    body.linear_velocity = Vec3::ZERO;
    race
}

/// A craft the gate leaves no room is put back on the road in that same tick, clear of the gate
/// for as long as it moves.
#[test]
fn a_caught_craft_is_put_back_clear_of_what_caught_it() {
    put_back_clear(caught_race(Trapped::PutBack, Mode::SingleRace));
}

/// And where its only crumb is in the gate's way, as one from a grid slot there would be.
#[test]
fn a_craft_caught_on_its_grid_slot_is_put_back_clear_too() {
    let mut race = caught_race(Trapped::PutBack, Mode::SingleRace);
    let sim = &mut race.core.sim;
    let position = sim.world.ships[0].physics.body.position;
    assert!(sim.in_the_way(position));
    sim.breadcrumbs[0].start_from(position);
    put_back_clear(race);
}

fn put_back_clear(mut race: Race) {
    let mut caught = None;
    for tick in 0..120 {
        run(&mut race, 1);
        if race.core.sim.last_respawn_cause[0] == Some(RespawnCause::Caught) {
            caught = Some(tick);
            break;
        }
    }
    assert!(caught.is_some(), "never caught");
    let sim = &race.core.sim;
    assert_eq!(sim.respawns_of(0), 1);
    assert_eq!(sim.world.ships[0].physics.craft_state, CraftState::Racing);
    assert!(!sim.in_the_way(sim.world.ships[0].physics.body.position));
}

/// Where the author says so, it is destroyed, once, with nobody to credit.
#[test]
fn a_caught_craft_is_destroyed_where_the_track_says_so() {
    let mut race = caught_race(Trapped::Destroyed, Mode::SingleRace);
    let mut wrecks = 0;
    let mut before = CraftState::Racing;
    for _ in 0..90 {
        run(&mut race, 1);
        let now = race.core.sim.world.ships[0].physics.craft_state;
        wrecks += u32::from(before == CraftState::Racing && now != CraftState::Racing);
        before = now;
    }
    assert_eq!(wrecks, 1);
    assert_eq!(race.core.sim.last_damager[0], None);
    assert_ne!(
        race.core.sim.last_respawn_cause[0],
        Some(RespawnCause::Caught)
    );
}

/// A run against the clock goes on, on such a track too: the craft is put back, and the lap it is
/// on counts.
#[test]
fn a_run_against_the_clock_goes_on_after_a_craft_was_caught() {
    for mode in [Mode::TimeTrial, Mode::SpeedLap] {
        let mut race = caught_race(Trapped::Destroyed, mode);
        run(&mut race, 90);
        let sim = &race.core.sim;
        assert_eq!(
            sim.last_respawn_cause[0],
            Some(RespawnCause::Caught),
            "{mode:?}"
        );
        assert_eq!(sim.world.ships[0].physics.craft_state, CraftState::Racing);
        race.core.sim.set_autopilot(true);
        run(&mut race, 2400);
        let standing = &race.core.sim.world.ships[0].standing;
        assert!(standing.lap >= 2, "{mode:?}: lap {}", standing.lap);
        let state = &race.core.sim.world.race[0];
        assert!(state.best_lap_ticks.is_some(), "{mode:?}: no lap time");
    }
}

/// No crumb is laid where something moves, so that no reset puts a craft there.
#[test]
fn no_crumb_lies_where_something_moves() {
    let mut race = start(
        gated(
            &[(0.0, 1.0), (50.0, 1.0), (55.0, 0.0), (60.0, 1.0)],
            Repeat::Loop,
        ),
        1,
    );
    let mut laid = 0;
    for _ in 0..2400 {
        run(&mut race, 1);
        let sim = &race.core.sim;
        let newest = sim.breadcrumbs[0].newest();
        assert!(!sim.in_the_way(newest), "{newest}");
        laid += u32::from(sim.in_the_way(sim.world.ships[0].physics.body.position));
    }
    assert!(laid > 0, "the craft never crossed the gate's place");
}

/// A trigger opens the gate for the craft that drives through it; the ticks of a race are the
/// same whether it ran straight through, from a snapshot, or from a server's state.
#[test]
fn a_triggered_gate_is_the_same_in_every_copy_of_the_race() {
    let mut race = start(triggered(), 3);
    let mut opened = None;
    for tick in 0..1800u64 {
        run(&mut race, 1);
        if race.core.sim.movers.runs()[0].since().is_some() {
            opened = Some(tick);
            break;
        }
        assert_eq!(aside(&race), 0.0);
    }
    opened.expect("nobody opened it");
    let mut other = start(triggered(), 3);
    other.core.sim = race.snapshot_sim();
    let snapshot = race.snapshot_sim();
    let state = race.core.sim.server_state();

    run(&mut race, 90);
    assert!((aside(&race) - ASIDE).abs() < 0.1, "{}", aside(&race));
    let straight = race.core.sim.state_hash();

    race.restore_sim(&snapshot);
    assert!(aside(&race) < 1.0);
    run(&mut race, 90);
    assert_eq!(race.core.sim.state_hash(), straight, "after a rewind");

    // A copy that never saw the trigger, brought right by the server's state.
    other.core.sim.movers.forget_runs();
    assert_ne!(
        other.core.sim.state_hash(),
        snapshot.state_hash(),
        "the hash has the start in it"
    );
    other
        .core
        .sim
        .adopt_server_state(&state)
        .expect("its own tick");
    run(&mut other, 90);
    assert_eq!(other.core.sim.state_hash(), straight, "after a correction");

    // It shuts, stands shut, and opens for the next lap.
    run(&mut race, 300);
    assert_eq!(aside(&race), 0.0);
    let first = race.core.sim.movers.runs()[0].since();
    run(&mut race, 2400);
    let again = race.core.sim.movers.runs()[0].since();
    assert!(again > first, "once only");
    // Nothing sends it back, so its start is all the hash and another machine are given of it.
    let words: Vec<u64> = race.core.sim.movers.words().collect();
    assert_eq!(words, [again.unwrap()]);
}

/// [`triggered`] with a gate that goes aside in two seconds and stays there, and a box 6 points
/// before it that sends it back: the first craft opens it, and shuts it again in mid-movement.
fn turned_round() -> oag_trackfile::Track {
    let mut track = gated(&[(0.0, 0.0), (2.0, 1.0)], Repeat::Clamp);
    trigger(&mut track, AT - 8);
    let shut = format!("{}/shut", track.id);
    let mut box_ = track.triggers[0].clone();
    box_.name = "nearer".into();
    box_.to_world[12..15].copy_from_slice(&track.ai.paths[0].points[AT - 5].pos);
    box_.emits = Some(shut.clone());
    track.triggers.push(box_);
    track.channels.push(shut.clone());
    track.movers[0].back = Some(Back {
        on: shut,
        value: None,
        gives_way: Back::GIVES_WAY,
    });
    track
}

/// A gate that is sent back while it opens: the ticks are the same straight through, from a
/// snapshot some ticks before the turn, and from a server's state taken as it turns.
#[test]
fn a_gate_that_turns_round_is_the_same_in_every_copy_of_the_race() {
    let mut race = start(turned_round(), 3);
    let mut kept = std::collections::VecDeque::new();
    loop {
        kept.push_back(race.snapshot_sim());
        if kept.len() > 20 {
            kept.pop_front();
        }
        run(&mut race, 1);
        assert!(race.core.sim.world.tick < 1800, "it never turned round");
        let gate = race.core.sim.movers.runs()[0];
        if gate.way() == Way::Back && gate.since() == Some(race.core.sim.world.tick) {
            break;
        }
    }
    let at = aside(&race);
    assert!((1.0..ASIDE - 1.0).contains(&at), "turned round at {at}");
    let state = race.core.sim.server_state();
    let tick = race.core.sim.world.tick;
    let mut other = start(turned_round(), 3);
    other.core.sim = race.snapshot_sim();
    let speed = |race: &Race| {
        let part = race.core.sim.collision.parts()[0].soup().collider();
        (race.core.sim.collision.motion(part, Vec3::ZERO)).map(|motion| motion.velocity)
    };
    run(&mut race, 1);
    let turned = speed(&race).expect("it moves");
    assert!((turned.length() - ASIDE / 2.0).abs() < 0.1, "{turned}");
    assert!(aside(&race) < at);
    // And its picture is where it is, coming back between two ticks too.
    let cue = Cue::Mover {
        animation: race.core.sim.movers.first_name(),
        alone: None,
    };
    for (alpha, ago) in [(1.0, 0.0), (0.25, 0.75)] {
        race.set_draw_alpha(alpha);
        let into = 100.0 - race.anim_started(cue, 100.0).expect("it moves");
        let was = aside(&race) / ASIDE * 2.0 + ago / 60.0;
        assert!((into - was).abs() < 1e-3, "drawn {into} s in, not {was}");
    }
    race.set_draw_alpha(1.0);
    run(&mut race, 200);
    assert_eq!(aside(&race), 0.0, "it is shut again");
    let straight = race.core.sim.state_hash();

    // From before the turn, over it.
    race.restore_sim(&kept[0]);
    let back = race.core.sim.world.tick;
    run(&mut race, (tick + 201 - back) as usize);
    assert_eq!(race.core.sim.state_hash(), straight, "after a rewind");

    other.core.sim.movers.forget_runs();
    let sim = &mut other.core.sim;
    sim.adopt_server_state(&state).expect("its own tick");
    run(&mut other, 201);
    assert_eq!(other.core.sim.state_hash(), straight, "after a correction");
}

/// The craft that shut the gate before itself sees that it will be shut, and stops before it.
#[test]
fn a_craft_stops_at_a_gate_on_its_way_back() {
    let track = turned_round();
    let gate = Vec3::from(track.ai.paths[0].points[AT].pos);
    let mut race = start(track, 1);
    while race.core.sim.movers.runs()[0].way() != Way::Back {
        run(&mut race, 1);
        assert!(race.core.sim.world.tick < 1800, "it never turned round");
    }
    let mut near = f32::MAX;
    for _ in 0..5 * 60 {
        run(&mut race, 1);
        let body = &race.core.sim.world.ships[0].physics.body;
        near = near.min(body.position.distance(gate));
    }
    let speed = race.core.sim.world.ships[0].physics.body.linear_velocity;
    assert!(speed.length() < 4.0, "at {speed}");
    assert!((12.0..75.0).contains(&near), "{near} units before it");
}

/// A gate that is shut goes back to where it is open and is out of the way just before a craft gets
/// there, still moving: the craft knows, and does not slow down.
#[test]
fn a_craft_goes_on_to_a_gate_that_opens_on_its_way_back() {
    let mut track = gated(&[(0.0, 1.0), (3.0, 0.0)], Repeat::Clamp);
    trigger(&mut track, AT - 8);
    // Out of everybody's way: the orders are this test's.
    track.triggers[0].to_world[13] = 500.0;
    track.movers[0].back = Some(Back {
        on: format!("{}/shut", track.id),
        value: None,
        gives_way: Back::GIVES_WAY,
    });
    let gate = Vec3::from(track.ai.paths[0].points[AT].pos);
    let mut race = start(track, 1);
    let mut run_of_it = Run::started(1);
    race.core.sim.adopt_runs(vec![run_of_it]);
    let away = |race: &Race| {
        let position = race.core.sim.world.ships[0].physics.body.position;
        position.distance(gate)
    };
    while away(&race) > 350.0 {
        run(&mut race, 1);
        assert!(race.core.sim.world.tick < 1800, "it never came near");
    }
    assert!((aside(&race) - ASIDE).abs() < 0.1, "it is not shut");
    run_of_it.turn(Way::Back, race.core.sim.world.tick, 180);
    race.core.sim.adopt_runs(vec![run_of_it]);
    while away(&race) > 30.0 {
        run(&mut race, 1);
        assert!(race.core.sim.world.tick < 1800, "it never got there");
        assert_eq!(race.core.sim.movers.held.of(0), None, "{}", away(&race));
    }
    let left = aside(&race);
    assert!((1.0..40.0).contains(&left), "it has {left} to go");
}

/// Two craft in the two boxes in one tick, whichever of them is in which: the start wins.
#[test]
fn a_start_and_a_way_back_in_one_tick_is_a_start() {
    for slots in [[0, 1], [1, 0]] {
        let track = turned_round();
        let id = track.id.clone();
        let places = [AT - 8, AT - 5].map(|at| Vec3::from(track.ai.paths[0].points[at].pos));
        let mut race = start(track, 2);
        run(&mut race, 300);
        let before = race.core.sim.movers.runs()[0];
        for (slot, place) in slots.into_iter().zip(places) {
            let body = &mut race.core.sim.world.ships[slot].physics.body;
            body.position = place + Vec3::Y * 4.0;
            body.linear_velocity = Vec3::ZERO;
        }
        assert_eq!(before, Run::default(), "somebody was there already");
        run(&mut race, 1);
        let sim = &race.core.sim;
        let heard = |name: &str| {
            let channel = oag_ext_abi::channel_key(&format!("{id}/{name}"));
            sim.extensions.last_fired(channel, None)
        };
        assert_eq!(heard("open"), Some(300), "{slots:?}");
        assert_eq!(heard("shut"), Some(300), "{slots:?}");
        let gate = sim.movers.runs()[0];
        assert_eq!(
            (gate.way(), gate.since()),
            (Way::On, Some(301)),
            "{slots:?}"
        );
    }
}

/// [`triggered`] with a person at slot 0 and two opponents.
fn with_a_person(mut race: Race) -> Race {
    race.core.sim.set_autopilot(false);
    race.core.sim.world.controllers[0] = oag_gameplay::Controller::Local;
    race
}

/// A race on such a track plays back from its inputs, tick for tick.
#[test]
fn a_replay_opens_the_gate_when_the_race_did() {
    let gate = replayed(triggered);
    assert!(gate.since().is_some(), "nobody opened it");
}

/// And turns it round when the race did.
#[test]
fn a_replay_turns_the_gate_round_when_the_race_did() {
    assert_eq!(replayed(turned_round).way(), Way::Back);
}

fn replayed(track: fn() -> oag_trackfile::Track) -> Run {
    replayed_for(track, 1500)
}

pub(super) fn replayed_for(track: fn() -> oag_trackfile::Track, ticks: usize) -> Run {
    replayed_from(&|| start(track(), 3), ticks)
}

/// A race three craft start, slot 0 a person's, against its own replay.
pub(super) fn replayed_from(start: &dyn Fn() -> Race, ticks: usize) -> Run {
    let header = oag_replay::Header::new("pulse", "test", "single_race", "venom", "default", 7);
    let mut held = oag_gameplay::InputSnapshot::EMPTY;
    let thrust = oag_gameplay::input::Button::Cross.bit();
    let mut race = with_a_person(start());
    race.start_recording(header);
    for _ in 0..ticks {
        held.buttons.begin_frame(thrust);
        race.tick(&PlayerInputs::single(held));
        race.core.sim.drain_cues();
    }
    let gate = race.core.sim.movers.runs()[0];
    let bytes = race.recorded().expect("recording").to_bytes();
    let replay = oag_replay::Replay::from_bytes(&bytes).expect("reads");
    let mut again = with_a_person(start());
    let found =
        oag_replay::Verifier::run(&replay, again.core.sim.state_hash(), |events, inputs| {
            for event in events {
                again.core.sim.apply_event(event).unwrap();
            }
            again.tick(inputs);
            again.core.sim.state_hash()
        });
    assert!(found.is_ok(), "{found:?}");
    assert_eq!(again.core.sim.movers.runs()[0], gate);
    gate
}

/// The circuit's fingerprint has the moving parts in it, and not where they are; a circuit
/// without any has the one it always had.
#[test]
fn what_moves_is_in_the_fingerprint_and_where_it_is_is_not() {
    let slow = [(0.0, 1.0), (8.0, 1.0), (10.0, 0.0), (14.0, 1.0)];
    let mut race = start(gated(&slow, Repeat::Loop), 1);
    let (circuit, rules) = (race.core.sim.circuit_hash(), race.core.sim.rules_hash());
    run(&mut race, 560);
    assert_eq!(race.core.sim.circuit_hash(), circuit);
    let still = start(oag_trackfile::fixture::oval(), 1);
    assert_ne!(still.core.sim.circuit_hash(), circuit);
    let faster = [(0.0, 1.0), (8.0, 1.0), (9.0, 0.0), (14.0, 1.0)];
    let faster = start(gated(&faster, Repeat::Loop), 1);
    assert_ne!(faster.core.sim.circuit_hash(), circuit);
    let mut deadly = gated(&slow, Repeat::Loop);
    deadly.trapped = Trapped::Destroyed;
    let deadly = start(deadly, 1);
    assert_eq!(deadly.core.sim.circuit_hash(), circuit);
    assert_ne!(deadly.core.sim.rules_hash(), rules);
}

/// The picture's clock is the simulation's: at a tick it draws the gate where the collision is,
/// between two of them in between, and while the world stands still so does the gate.
#[test]
fn the_picture_has_a_part_where_the_collision_is() {
    let mut race = start(
        gated(&[(0.0, 0.0), (4.0, 1.0), (8.0, 0.0)], Repeat::Loop),
        1,
    );
    let name = race.core.sim.movers.first_name();
    let cue = Cue::Mover {
        animation: name,
        alone: None,
    };
    let into = |race: &Race| 100.0 - race.anim_started(cue, 100.0).expect("it moves");
    assert_eq!(into(&race), 0.0, "before the first tick");
    run(&mut race, 90);
    let tick = race.core.sim.world.tick as f32 / 60.0;
    let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
    assert!(near(into(&race), tick), "{} at {tick}", into(&race));
    assert!(near(aside(&race), ASIDE * into(&race) / 4.0));
    race.set_draw_alpha(0.25);
    assert!(near(into(&race), tick - 0.75 / 60.0));
    race.set_draw_alpha(1.0);
    let other = Cue::Mover {
        animation: name ^ 1,
        alone: None,
    };
    assert_eq!(race.anim_started(other, 100.0), None);
}

/// A gate that waits for a trigger nobody enters: the field waits for 20 seconds, and then the
/// race treats it as stuck.
#[test]
fn a_craft_is_stuck_at_a_gate_nobody_opens_after_twenty_seconds() {
    let mut track = triggered();
    // Out of everybody's way.
    track.triggers[0].to_world[13] = 500.0;
    // Slot 0 has a person's way back onto the road, which has no such rule.
    let mut race = start(track, 3);
    let (mut stood, mut longest) = (0, 0);
    for _ in 0..40 * 60 {
        run(&mut race, 1);
        let sim = &race.core.sim;
        if sim.respawns_of(2) > 0 {
            break;
        }
        let speed = sim.world.ships[2].physics.body.linear_velocity.length();
        let waits = sim.movers.held.of(2).is_some() && speed < 4.0;
        stood = if waits { stood + 1 } else { 0 };
        longest = longest.max(stood);
    }
    let sim = &race.core.sim;
    assert_eq!(sim.last_respawn_cause[2], Some(RespawnCause::Stalled));
    assert!((1150..=1230).contains(&longest), "stood for {longest}");
}

/// A gate that cannot go back opens for a field that has stood at it for longer than a craft may
/// stand still anywhere else: they set off, and nobody is put back for having stood.
#[test]
fn nobody_is_put_back_as_the_gate_they_waited_at_opens() {
    for opening in [0.5, 1.0, 2.0] {
        let mut track = gated(&[(0.0, 0.0), (opening, 1.0)], Repeat::Clamp);
        trigger(&mut track, AT - 8);
        // Out of everybody's way: the clock opens it.
        track.triggers[0].to_world[13] = 500.0;
        track.sends = vec![oag_trackfile::sends::Send {
            channel: track.channels[0].clone(),
            on: oag_trackfile::sends::On::Go,
            after: 23.0,
            every: None,
            values: Vec::new(),
        }];
        let mut race = start(track, 8);
        let mut stood = 0;
        while race.core.sim.movers.runs()[0].since().is_none() {
            stood = race
                .core
                .sim
                .stalled_ticks
                .into_iter()
                .max()
                .expect("slots");
            run(&mut race, 1);
        }
        assert!(stood > race.core.sim.reset_triggers.stall_ticks);
        let put_back = |race: &Race| {
            ships(race)
                .map(|slot| race.core.sim.respawns_of(slot))
                .sum()
        };
        let before: u32 = put_back(&race);
        run(&mut race, 10 * 60);
        assert_eq!(put_back(&race), before, "it opens in {opening} s");
    }
}

/// Which way round the fork each of three craft takes, and how many had set out for the arm first.
/// The coins are `seed`'s.
fn ways_taken(track: oag_trackfile::Track, seed: u64) -> ([Option<u16>; 3], usize) {
    let mut race = start_seeded(track, 3, seed);
    let (mut taken, mut for_the_arm) = ([None; 3], [false; 3]);
    for _ in 0..1800 {
        run(&mut race, 1);
        let sim = &race.core.sim;
        for slot in 0..3 {
            let driver = &sim.world.ships[slot].driver;
            let path = |at| sim.course.as_ref().and_then(|course| course.path_of(at));
            if driver.branching.route != 0 {
                for_the_arm[slot] |= taken[slot].is_none();
                if driver.branching.entered {
                    taken[slot].get_or_insert(driver.branching.route);
                }
            } else if path(driver.index as usize) == Some(1) {
                taken[slot].get_or_insert(0);
            }
        }
    }
    (
        taken,
        for_the_arm.iter().filter(|&&set_out| set_out).count(),
    )
}

/// A gate shuts the road a craft has drawn at a fork, for longer than the other way takes: it
/// takes the other way, whichever of the two the gate is on.
#[test]
fn a_craft_takes_the_open_way_round_a_fork() {
    let shut = [(0.0, 0.0), (80.0, 0.0), (81.0, 1.0), (82.0, 0.0)];
    // The mouth is 290 units on from where the coin is thrown: the coin's own tick is the last to
    // choose in.
    let mouth = 4;
    let open = |seed| ways_taken(super::put_back_road::forked_oval_at(mouth), seed).0;
    let seed = (0..20)
        .find(|&seed| open(seed).contains(&Some(0)) && open(seed).contains(&Some(1)))
        .expect("a seed that sends some either way");
    for (path, wanted) in [(1usize, 1u16), (3, 0)] {
        let mut track = super::put_back_road::forked_oval_at(mouth);
        gate(&mut track, path, 8, &shut, Repeat::Loop);
        assert_eq!(
            ways_taken(track, seed).0,
            [Some(wanted); 3],
            "gate on path {path}"
        );
    }
}

/// A gate that shuts when a craft is on its way to it already, the fork still some way off: it
/// changes its mind.
#[test]
fn a_craft_changes_its_mind_while_the_fork_is_still_far() {
    let shuts = [(0.0, 1.0), (1.0, 0.0), (80.0, 0.0)];
    let mut track = super::put_back_road::forked_oval();
    gate(&mut track, 3, 8, &shuts, Repeat::Clamp);
    trigger(&mut track, 2);
    let (taken, for_the_arm) = ways_taken(track, 7);
    assert_eq!(taken, [Some(0); 3]);
    assert!(for_the_arm > 0, "nobody had set out for the arm");
}

/// A module holds a preference for an arm whose gate opens when the split is near: the craft does
/// not swerve over to it any more.
#[cfg(feature = "extensions")]
#[test]
fn a_preferred_way_that_opens_at_the_nose_is_left_alone() {
    let opens = [(0.0, 0.0), (0.2, 1.0)];
    let mut track = super::put_back_road::forked_oval();
    gate(&mut track, 3, 8, &opens, Repeat::Clamp);
    trigger(&mut track, 7);
    // Slot 1: the original's driver flies it, which is offered every way.
    let mut race = start(track, 2);
    let mut opened_near = false;
    for _ in 0..1800 {
        let preferred = race.core.sim.routes[0].course_route as u16;
        race.core.sim.extensions.prefer_route(1, preferred);
        run(&mut race, 1);
        let sim = &race.core.sim;
        let driver = &sim.world.ships[1].driver;
        let index = driver.index as usize;
        assert_eq!(driver.branching.route, 0, "at sample {index}");
        let course = sim.course.as_ref().expect("a course");
        if course.path_of(index) == Some(1) {
            break;
        }
        // Open for it, and too late.
        opened_near |= course.path_of(index) == Some(0)
            && sim.movers.runs()[0].since().is_some()
            && sim.way_past_a_shut_gate(1, index, 1, true).is_none()
            && !sim.short_of_the_nose(index, &sim.routes[0]);
    }
    assert!(opened_near, "the gate never opened with the split near");
}

/// A craft rescued on a fork's arm where the gate stands is put down further back, and its driver
/// goes on from there.
#[test]
fn a_craft_rescued_out_of_a_gates_way_knows_where_it_is() {
    let mut track = super::put_back_road::forked_oval();
    gate(
        &mut track,
        3,
        8,
        &[(0.0, 1.0), (4.0, 0.0), (8.0, 1.0)],
        Repeat::Loop,
    );
    let mut race = start(track, 1);
    run(&mut race, 60);
    let sim = &mut race.core.sim;
    let line = &sim.routes[0].line;
    let at = (sim.routes[0].kept..line.len())
        .find(|&at| sim.in_the_way(line.point(at)))
        .expect("the gate is on the arm");
    let driver = &mut sim.world.ships[0].driver;
    driver.index = at as u32;
    driver.branching.route = 1;
    driver.branching.entered = true;
    race.respawn_on_its_line(0, at);
    let sim = &race.core.sim;
    let ship = &sim.world.ships[0];
    let position = ship.physics.body.position;
    assert!(!sim.in_the_way(position));
    let away = (sim.line_of(0).point(ship.driver.index as usize)).distance(position);
    assert!(away < 40.0, "its driver is {away} units off");
}

/// What long animations cost, for `docs/physics/moving-collision.md`, "What it costs a race with
/// parts": eight craft, and as many parts as a track may have.
#[test]
#[ignore = "prints times, asserts nothing: OAG_SWEEP=1, in release"]
fn what_a_long_animation_costs() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let line: Vec<[f32; 3]> = (oag_trackfile::fixture::oval().ai.paths.iter())
        .flat_map(|path| path.points.iter().map(|point| point.pos))
        .collect();
    let scene = |scene: &str, seconds: f32| {
        let mut track = super::put_back_road::forked_oval();
        let places: Vec<(usize, usize)> = (track.ai.paths.iter().enumerate())
            .flat_map(|(path, on)| (4..on.points.len()).map(move |at| (path, at)))
            .collect();
        let end = seconds;
        let keys = [(0.0, 0.0), (end - 2.0, 0.0), (end - 1.0, 1.0), (end, 0.0)];
        for part in 0..if scene == "nothing" { 0 } else { 64 } {
            let (path, at) = places[part * places.len() / 64];
            gate(&mut track, path, at, &keys, Repeat::Loop);
            if scene == "along" {
                // Most of the way round the ring and back: 100 units a second takes a minute.
                let far = |step: usize| Vec3::from(line[step % line.len()]);
                let (mut second, mut step, mut there) = (0.0, part, vec![]);
                while second < end / 2.0 {
                    there.push((second, far(step).to_array()));
                    second += far(step).distance(far(step + 1)) / 100.0 * end / 60.0;
                    step += 1;
                }
                let back = there.iter().rev().skip(1);
                let turn = there.last().expect("a key").0;
                let back: Vec<_> = back.map(|&(at, to)| (2.0 * turn - at, to)).collect();
                there.extend(back);
                track.movers.last_mut().expect("a gate").parts[0].moves = there;
            }
        }
        track
    };
    for (name, seconds) in [
        ("nothing", 10.0),
        ("gates", 10.0),
        ("gates", 60.0),
        ("gates", 120.0),
        ("gates", 600.0),
        ("along", 60.0),
        ("along", 120.0),
    ] {
        let track = scene(name, seconds);
        let began = std::time::Instant::now();
        let mut race = start(track, 8);
        let load = began.elapsed();
        let mut ticks: Vec<_> = (0..1800)
            .map(|_| {
                let began = std::time::Instant::now();
                run(&mut race, 1);
                began.elapsed()
            })
            .collect();
        ticks.sort();
        let mean = ticks.iter().sum::<std::time::Duration>() / ticks.len() as u32;
        eprintln!(
            "COST {name:8} {seconds:4} s: load {load:?}, a tick {mean:?}, one in a hundred {:?}",
            ticks[ticks.len() * 99 / 100]
        );
    }
}
