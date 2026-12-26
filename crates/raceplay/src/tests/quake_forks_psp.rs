//! A Quake on a forked circuit of the PSP titles: it starts on the firer's own route only,
//! runs down both routes of a fork it reaches and joins again
//! (`docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`, "How a bump reaches the
//! neighbours"; `docs/ghidra/functions/psp-pure-usa/quake.md`).

use super::*;
use oag_core::math::Quat;
use oag_gameplay::PlayerInputs;

/// A circuit with a fork: the path into it, its two routes and the path they join on.
struct Fork {
    track: &'static str,
    before: u16,
    one: u16,
    other: u16,
    after: u16,
    /// How far along a route the firer of the route case stands, and its two targets. The
    /// wave reaches the join within its life from there.
    firer: f32,
    ahead: f32,
}

/// Pulse's `05_Track`, `07_Track` and `14_Track`, and the reversed `23_Track`.
const PULSE: [&str; 4] = ["05_Track", "07_Track", "14_Track", "23_Track"];

const PULSE_05: Fork = Fork {
    track: "05_Track",
    before: 2,
    one: 0,
    other: 1,
    after: 2,
    firer: 600.0,
    ahead: 900.0,
};

/// Pure's only forked circuit, its first of two forks.
const PURE_SINUCIT: Fork = Fork {
    track: "Sinucit",
    before: 0,
    one: 1,
    other: 3,
    after: 4,
    firer: 200.0,
    ahead: 500.0,
};

fn start(image: &str, id: &str) -> Option<Race> {
    let pure = image.starts_with("pure");
    let image = oag_testdata::image(image)?;
    let source = image.display().to_string();
    let xml = if pure {
        let mut archives = oag_pure::open(&source).expect("Pure opens");
        let blob = archives
            .read_name(oag_pure::names::GAME_PLUGIN_DEFINITION)
            .expect("the game plugin definition");
        oag_tables::fexml::text(&blob)
            .expect("Pure's XML")
            .to_string()
    } else {
        let mut archives = oag_pulse::open(&source).expect("Pulse opens");
        let blob = archives
            .read_name(oag_pulse::names::GAME_PLUGIN_DEFINITION)
            .expect("the game plugin definition");
        oag_tables::fexml::expand(&blob).expect("expanding it")
    };
    let track = crate::catalogue::tracks(&xml)
        .into_iter()
        .find(|track| track.id == id)
        .unwrap_or_else(|| panic!("no {id}"));
    let loaded = crate::load(&crate::Options {
        source,
        class: "VENOM".to_string(),
        mode: Mode::SingleRace,
        track: Some(track.entry_name()),
        no_effects: true,
        ..crate::Options::default()
    })
    .expect("loading a PSP race");
    let mut race = Race::start(loaded.setup, loaded.view, loaded.modules);
    // No driver touches the craft: they are held where each test puts them.
    race.core.sim.world.ship_count = 4;
    for ship in race.core.sim.world.ships.iter_mut().take(4) {
        ship.active = true;
    }
    Some(race)
}

/// The control point of `path` `distance` along it.
fn node_at(race: &Race, path: u16, distance: f32) -> usize {
    let spline = &race.core.sim.spline;
    let mut gone = 0.0;
    for node in 1..spline.control_count(path) {
        let step =
            |n: usize| Vec3::from_array(spline.control(path, n).expect("a node").lifted_pos());
        gone += step(node - 1).distance(step(node));
        if gone >= distance {
            return node;
        }
    }
    panic!("path {path} is shorter than {distance}");
}

fn point(race: &Race, path: u16, node: usize) -> &oag_vex::track::SplinePoint {
    race.core
        .sim
        .spline
        .control(path, node)
        .unwrap_or_else(|| panic!("path {path} has no node {node}"))
}

/// Just over the road `distance` along `path`.
fn over(race: &Race, path: u16, distance: f32) -> Vec3 {
    let node = node_at(race, path, distance);
    Vec3::from_array(point(race, path, node).lifted_pos()) + Vec3::Y
}

/// Holds the four craft at `at`, slot 0 facing along `tangent`, fires its Quake and holds them
/// for the wave's life. Returns each craft's highest lift.
fn quake_from(race: &mut Race, at: [Vec3; 4], tangent: Vec3) -> [f32; 4] {
    let mut peak = [0.0f32; 4];
    for_each_tick(race, at, tangent, |race| {
        for (peak, ship) in peak.iter_mut().zip(&race.core.sim.world.ships) {
            *peak = peak.max(ship.quake_lift);
        }
    });
    peak
}

/// The same race, `seen` after every tick the wave is in flight.
fn for_each_tick(race: &mut Race, at: [Vec3; 4], tangent: Vec3, mut seen: impl FnMut(&Race)) {
    for tick in 0..322 {
        for (ship, position) in race.core.sim.world.ships.iter_mut().zip(at) {
            ship.physics.body.position = position;
            ship.physics.body.linear_velocity = Vec3::ZERO;
            ship.physics.body.angular_velocity = Vec3::ZERO;
        }
        race.core.sim.world.ships[0].physics.body.orientation =
            Quat::from_rotation_arc(Vec3::NEG_Z, tangent.normalize());
        if tick == 2 {
            assert!(race.core.sim.launch_quake(0), "the Quake did not launch");
        }
        race.tick(&PlayerInputs::default());
        if race.core.sim.world.quake.is_some() {
            seen(race);
        }
    }
}

fn tangent_at(race: &Race, path: u16, distance: f32) -> Vec3 {
    Vec3::from_array(point(race, path, node_at(race, path, distance)).tangent)
}

/// Fired before the fork: the craft on each route is reached.
fn fired_before(race: &mut Race, fork: &Fork) {
    let spline = &race.core.sim.spline;
    let count = spline.control_count(fork.before);
    let firer = Vec3::from_array(point(race, fork.before, count - 30).lifted_pos()) + Vec3::Y;
    let tangent = Vec3::from_array(point(race, fork.before, count - 30).tangent);
    let (one, other) = (over(race, fork.one, 500.0), over(race, fork.other, 500.0));
    assert!(
        one.distance(other) > 40.0,
        "{}: routes too close",
        fork.track
    );

    let peak = quake_from(race, [firer, one, other, firer], tangent);

    assert!(peak[1] > 0.1, "{}: one route missed: {peak:?}", fork.track);
    assert!(
        peak[2] > 0.1,
        "{}: other route missed: {peak:?}",
        fork.track
    );
}

/// Fired on a route past the fork: the craft beside it is left alone, and the craft past the
/// join is reached again.
fn fired_on_a_route(race: &mut Race, fork: &Fork, route: u16, beside: u16) {
    let firer = over(race, route, fork.firer);
    let tangent = tangent_at(race, route, fork.firer);
    let ahead = over(race, route, fork.ahead);
    let across = over(race, beside, fork.ahead);
    let joined = over(race, fork.after, 150.0);
    assert!(
        !race.core.sim.on_road(route, across) && !race.core.sim.on_road(beside, ahead),
        "{}: the routes share road there",
        fork.track
    );

    let peak = quake_from(race, [firer, ahead, across, joined], tangent);

    assert!(
        peak[1] > 0.1,
        "{}: its own route missed: {peak:?}",
        fork.track
    );
    assert_eq!(peak[2], 0.0, "{}: route {beside} was reached", fork.track);
    assert!(
        peak[3] > 0.1,
        "{}: past the join missed: {peak:?}",
        fork.track
    );
}

/// Each case loads its own race: one wave a test, so no lift carries over.
fn check(image: &str, fork: &Fork) {
    let Some(mut race) = start(image, fork.track) else {
        return;
    };
    fired_before(&mut race, fork);
    for (route, beside) in [(fork.one, fork.other), (fork.other, fork.one)] {
        let Some(mut race) = start(image, fork.track) else {
            return;
        };
        fired_on_a_route(&mut race, fork, route, beside);
    }
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn a_pulse_wave_keeps_to_its_route_and_splits_at_a_fork() {
    check("pulse-psp-usa.chd", &PULSE_05);
}

#[test]
#[ignore = "needs data/images/pure-psp-usa.chd"]
fn a_pure_wave_keeps_to_its_route_and_splits_at_a_fork() {
    check("pure-psp-usa.chd", &PURE_SINUCIT);
}

/// Every forked circuit's walk splits and leaves one front again.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn every_pulse_fork_splits_the_wave_and_joins_it_again() {
    for id in PULSE {
        let Some(race) = start("pulse-psp-usa.chd", id) else {
            return;
        };
        assert!(race.core.sim.quake_forks(), "{id}: no fork");
        for backward in [false, true] {
            super::quake_forks::splits_and_joins(&race, id, backward);
        }
    }
}

#[test]
#[ignore = "needs data/images/pure-psp-usa.chd"]
fn both_of_pures_forks_split_the_wave_and_join_it_again() {
    let Some(race) = start("pure-psp-usa.chd", "Sinucit") else {
        return;
    };
    assert!(race.core.sim.quake_forks(), "no fork");
    for backward in [false, true] {
        super::quake_forks::splits_and_joins(&race, "Sinucit", backward);
    }
}

/// Past the fork each route has its own fire and emitter, and the road's ripple, which is drawn
/// along the course, leaves the route beside a single front alone.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn a_split_pulse_wave_is_drawn_and_heard_on_both_routes() {
    let fork = &PULSE_05;
    let Some(mut race) = start("pulse-psp-usa.chd", fork.track) else {
        return;
    };
    let count = race.core.sim.spline.control_count(fork.before);
    let firer = Vec3::from_array(point(&race, fork.before, count - 30).lifted_pos()) + Vec3::Y;
    let tangent = Vec3::from_array(point(&race, fork.before, count - 30).tangent);
    let mut twice = false;
    for_each_tick(&mut race, [firer; 4], tangent, |race| {
        let barred = race
            .view
            .ripple_wave(&race.core)
            .and_then(|wave| wave.barred);
        assert_eq!(
            barred, None,
            "a wave fired before the fork leaves no route out"
        );
        if let [Some(one), Some(other)] = race.quake_points()
            && one.distance(other) > 40.0
        {
            assert_eq!(race.core.quake_heard_from(), race.quake_points());
            twice = true;
        }
    });
    assert!(twice, "the fronts were never drawn apart");

    for (route, beside) in [(fork.one, fork.other), (fork.other, fork.one)] {
        let Some(mut race) = start("pulse-psp-usa.chd", fork.track) else {
            return;
        };
        let firer = over(&race, route, 300.0);
        let tangent = tangent_at(&race, route, 300.0);
        let mut ticks = 0;
        for_each_tick(&mut race, [firer; 4], tangent, |race| {
            ticks += 1;
            if ticks < 30 {
                let wave = race.view.ripple_wave(&race.core).expect("a wave");
                assert_eq!(wave.barred, Some(beside), "fired on route {route}");
            }
        });
    }
}
