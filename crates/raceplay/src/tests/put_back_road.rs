//! A craft put back on an arm of a fork drives on along that arm, and one put back on the ring
//! is told it is on the ring (`docs/gameplay/ai.md`, "A craft put down on a route").

use super::*;
use oag_gameplay::PlayerInputs;
use oag_vex::track::{Junction, Path, SplinePoint};
use std::ops::Range;

use crate::breadcrumbs::{self, Breadcrumbs};

/// How far a route's sample must be from every ring sample to count as its own road.
const APART: f32 = 30.0;
/// The five seconds after a put-back that are watched.
const WATCHED: usize = 300;
/// Ticks of racing before the put-back, past the countdown.
const SETTLE: usize = 500;

/// Each route's own samples that lie well away from the ring, by route number.
fn arms(sim: &RaceSim) -> Vec<(u16, Vec<Vec3>)> {
    let ring: Vec<Vec3> = sim
        .ai_order
        .iter()
        .filter_map(|&i| sim.spline.sample(i as usize))
        .map(|s| Vec3::from_array(s.pos))
        .collect();
    sim.routes
        .iter()
        .zip(1..)
        .map(|(route, number)| {
            let apart = (route.kept..route.order.len())
                .filter_map(|i| sim.spline.sample(route.order[i] as usize))
                .map(|s| Vec3::from_array(s.pos))
                .filter(|&p| ring.iter().all(|r| r.distance(p) >= APART))
                .collect();
            (number, apart)
        })
        .collect()
}

/// A quarter, half and three quarters along each arm, as `(route number, position)`.
fn arm_places(sim: &RaceSim) -> Vec<(u16, Vec3)> {
    arms(sim)
        .into_iter()
        .flat_map(|(route, apart)| {
            (1..4).filter_map(move |quarter| {
                apart
                    .get(apart.len() * quarter / 4)
                    .map(|&place| (route, place))
            })
        })
        .collect()
}

/// Puts slot 0 back from a crumb at `crumb`, as a `Reset` contact would.
fn put_back_from(race: &mut Race, crumb: Vec3) {
    let mut crumbs = Breadcrumbs::seeded(crumb);
    // Latched at racing pace, as a fall's is: with none the craft is launched too slowly for
    // a gap just ahead.
    crumbs.lay(crumb, 200.0, 1.0, 0);
    race.core.sim.breadcrumbs[0] = crumbs;
    race.reset(0, None);
}

/// What slot 0 did in the [`WATCHED`] ticks after now.
#[derive(Debug, Default, Clone, Copy)]
struct Watched {
    /// Ticks moving against the road it is on.
    against: usize,
    /// Ticks touching a wall.
    wall: usize,
}

fn watch(race: &mut Race) -> Watched {
    let mut seen = Watched::default();
    for _ in 0..WATCHED {
        race.tick(&PlayerInputs::none());
        let physics = &race.core.sim.world.ships[0].physics;
        // The spline's nearest sample rather than the lap tracker's road, whose memory is
        // still of the place the craft was taken from. Beside an arm it is the arm's.
        let against = race
            .core
            .sim
            .spline
            .nearest(physics.body.position)
            .is_some_and(|(_, sample, _)| {
                physics
                    .body
                    .linear_velocity
                    .dot(Vec3::from_array(sample.tangent))
                    < -20.0
            });
        seen.against += usize::from(against);
        seen.wall += usize::from(physics.wall_contact_prev);
    }
    seen
}

fn settled(mut race: Race) -> Race {
    race.core.sim.set_autopilot(true);
    for _ in 0..SETTLE {
        race.tick(&PlayerInputs::none());
    }
    race
}

/// Every ring sample's put-back, by either way of placing one, reads as the ring.
fn the_ring_stays_the_ring(name: &str, sim: &RaceSim) {
    let mut read_as_a_route = Vec::new();
    for &i in sim.ai_order.iter() {
        let Some(sample) = sim.spline.sample(i as usize) else {
            continue;
        };
        let reset = breadcrumbs::relocate(&sim.spline, Vec3::from_array(sample.pos), 50.0)
            .expect("a track has samples");
        let respawn = Pose::from_sample(sample, sample.racing_line, 4.0);
        for position in [reset.pose.position, respawn.position] {
            if sim.route_under(position).is_some() {
                read_as_a_route.push((i, position));
            }
        }
    }
    assert!(
        read_as_a_route.is_empty(),
        "{name}: {} ring put-backs read as a route, first {:?}",
        read_as_a_route.len(),
        read_as_a_route.first()
    );
}

/// A single race on `entry`, ready to start as often as wanted, each past the countdown.
pub(super) fn circuit(name: &str, image: &str, entry: &str) -> impl Fn() -> Race {
    let setup = crate::load(&crate::Options {
        source: image.to_string(),
        class: "VENOM".to_string(),
        mode: Mode::SingleRace,
        track: Some(entry.to_string()),
        seed: Some(1),
        no_effects: true,
        ..crate::Options::default()
    })
    .unwrap_or_else(|e| panic!("{name}: {e}"))
    .setup;
    move || {
        settled(Race::start(
            setup.clone(),
            crate::tests::fixture_view(),
            crate::extensions::Prepared::default(),
        ))
    }
}

/// Puts slot 0 back on each arm of `circuit`'s forks and watches it for five seconds.
fn every_arm_is_driven_on(name: &str, image: &str, entry: &str) {
    let start = circuit(name, image, entry);
    let mut race = start();
    the_ring_stays_the_ring(name, &race.core.sim);
    let places = arm_places(&race.core.sim);
    assert!(!places.is_empty(), "{name}: no arm stands apart");
    let mut failed = Vec::new();
    for (route, place) in places {
        race = start();
        put_back_from(&mut race, place);
        let seated = race.core.sim.world.ships[0].driver.branching.route;
        let against = watch(&mut race).against;
        println!("{name}: route {route} at {place:?}: seated on {seated}, {against} ticks against");
        // Another route's line may share the sample (a fork inside a fork).
        if seated == 0 || against > 0 {
            failed.push((route, seated, against));
        }
    }
    assert!(
        failed.is_empty(),
        "{name}: (route, seated on, ticks against the lap) {failed:?}"
    );
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_craft_put_back_on_a_pulse_fork_arm_drives_on_along_it() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    for track in ["05_Track", "07_Track", "14_Track"] {
        let entry = format!(r"Data\Environments\{track}\track.vex");
        every_arm_is_driven_on(track, &image.display().to_string(), &entry);
    }
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn a_craft_put_back_on_an_hd_fork_arm_drives_on_along_it() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    every_arm_is_driven_on(
        "anulpha_pass",
        &image.display().to_string(),
        r"Data\Environments\15_anulpha_pass\track.vex",
    );
}

#[test]
#[ignore = "needs the decrypted 2048 packages in data/extracted/vita/"]
fn a_craft_put_back_on_a_2048_fork_arm_drives_on_along_it() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let source = source.display().to_string();
    let entry = mall_entry(&source);
    every_arm_is_driven_on("mall", &source, &entry);
}

fn mall_entry(source: &str) -> String {
    let mut archives = oag_2048::open(source).expect("mounting 2048");
    let mut names = vec![oag_2048::TITLE.plugin_definition];
    names.extend(oag_2048::TITLE.track_plugin_definition);
    let documents = crate::catalogue::documents(&mut archives, &names);
    crate::catalogue::every_track(&documents)
        .into_iter()
        .find(|t| t.id == "mall")
        .expect("2048 ships mall")
        .entry_name()
}

/// Every tenth sample of every arm, not the three the tests take. Prints, asserts nothing:
/// `docs/gameplay/ai.md`, "A craft put down on a route".
#[test]
#[ignore = "a scratch sweep: set OAG_SWEEP=1, read the table"]
fn put_back_road_sweep() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let pulse = oag_testdata::image("pulse-psp-eu.chd").map(|p| p.display().to_string());
    let hd = oag_testdata::image("hdfury-ps3-eu-dec.iso").map(|p| p.display().to_string());
    let vita =
        oag_testdata::exact("data/extracted/vita/PCSF00007").map(|p| p.display().to_string());
    let (Some(pulse), Some(hd), Some(vita)) = (pulse, hd, vita) else {
        return;
    };
    let mall = mall_entry(&vita);
    let mut list: Vec<(&str, &str, String)> = ["05_Track", "07_Track", "14_Track"]
        .iter()
        .map(|&t| {
            (
                t,
                pulse.as_str(),
                format!(r"Data\Environments\{t}\track.vex"),
            )
        })
        .collect();
    list.push((
        "anulpha_pass",
        &hd,
        r"Data\Environments\15_anulpha_pass\track.vex".to_string(),
    ));
    list.push(("mall", &vita, mall));
    for (name, image, entry) in list {
        let start = circuit(name, image, &entry);
        let places: Vec<Vec3> = arms(&start().core.sim)
            .into_iter()
            .flat_map(|(_, apart)| apart.into_iter().step_by(10))
            .collect();
        let (mut against, mut wall, mut put_backs) = (0, 0, 0);
        for &place in &places {
            let mut race = start();
            put_back_from(&mut race, place);
            let before = race.core.sim.respawns[0];
            let seen = watch(&mut race);
            against += seen.against;
            wall += seen.wall;
            put_backs += race.core.sim.respawns[0] - before;
        }
        println!(
            "{name}: {} places, {against} ticks against, {wall} wall ticks, {put_backs} further put-backs",
            places.len()
        );
    }
}

/// The paths of [`forked_oval`].
const SPLIT: usize = 8;
const MERGE: usize = 24;
/// How far out its arm swings.
const SWING: f32 = 80.0;

/// Our own oval with its second stretch forked: an arm swinging [`SWING`] out to the side of
/// the ring, with its own floor, and no wall along either road of the fork.
pub(super) fn forked_oval() -> oag_trackfile::Track {
    forked_oval_at(SPLIT)
}

/// [`forked_oval`] with the fork's mouth at point `split`.
pub(super) fn forked_oval_at(split: usize) -> oag_trackfile::Track {
    let (mut track, ring) = open_oval();
    let arm = lay_arm(&mut track, &ring, split..MERGE, SWING);
    let path = path_like(&track.ai.paths[0]);
    track.ai.paths = vec![
        path(&ring[..split], 0, 1),
        path(&ring[split..MERGE], 1, 2),
        path(&ring[MERGE..], 2, 0),
        path(&arm, 1, 2),
    ];
    track.ai.junctions = vec![
        junction([Some(2), None], [Some(0), None]),
        junction([Some(0), None], [Some(1), Some(3)]),
        junction([Some(1), Some(3)], [Some(2), None]),
    ];
    track
}

/// The oval forked twice, the second fork inside the first one's stretch: route 1 leaves the
/// ring at point `outer.start` to one side and comes back at `outer.end`, route 2 leaves it
/// between those two, at `inner.start`, to the other side.
pub(super) fn twice_forked_oval(outer: Range<usize>, inner: Range<usize>) -> oag_trackfile::Track {
    let (mut track, ring) = open_oval();
    let far = lay_arm(&mut track, &ring, outer.clone(), SWING);
    let near = lay_arm(&mut track, &ring, inner.clone(), -SWING);
    let path = path_like(&track.ai.paths[0]);
    track.ai.paths = vec![
        path(&ring[..outer.start], 0, 1),
        path(&ring[outer.start..inner.start], 1, 2),
        path(&ring[inner.clone()], 2, 3),
        path(&ring[inner.end..outer.end], 3, 4),
        path(&ring[outer.end..], 4, 0),
        path(&far, 1, 4),
        path(&near, 2, 3),
    ];
    track.ai.junctions = vec![
        junction([Some(4), None], [Some(0), None]),
        junction([Some(0), None], [Some(1), Some(5)]),
        junction([Some(1), None], [Some(2), Some(6)]),
        junction([Some(2), Some(6)], [Some(3), None]),
        junction([Some(3), Some(5)], [Some(4), None]),
    ];
    track
}

fn junction(prev: [Option<usize>; 2], next: [Option<usize>; 2]) -> Junction {
    Junction { prev, next }
}

fn path_like(whole: &Path) -> impl Fn(&[SplinePoint], usize, usize) -> Path + use<> {
    let max_spacing = whole.max_spacing;
    move |points, entry, exit| Path {
        points: points.to_vec(),
        max_spacing,
        entry: Some(entry),
        exit: Some(exit),
    }
}

/// The oval without its walls, and its ring's points.
fn open_oval() -> (oag_trackfile::Track, Vec<SplinePoint>) {
    let mut track = oag_trackfile::fixture::oval();
    track
        .nodes
        .retain(|n| n.kind != oag_vex::collision::SurfaceKind::Wall);
    let ring = track.ai.paths[0].points.clone();
    (track, ring)
}

/// A road beside the ring's points `stretch`, `swing` out at its middle, with its floor laid.
fn lay_arm(
    track: &mut oag_trackfile::Track,
    ring: &[SplinePoint],
    stretch: Range<usize>,
    swing: f32,
) -> Vec<SplinePoint> {
    let long = (stretch.len() - 1) as f32;
    let arm: Vec<_> = stretch
        .enumerate()
        .map(|(k, i)| {
            let mut point = ring[i];
            let t = k as f32 / long;
            let out = swing * 4.0 * t * (1.0 - t);
            for k in 0..3 {
                point.pos[k] += point.lateral[k] * out;
            }
            point
        })
        .collect();
    let edge = |p: &SplinePoint, side: f32| {
        Vec3::from_array(p.pos) + Vec3::from_array(p.lateral) * (side * p.half_width_left)
    };
    let floor = track
        .nodes
        .iter_mut()
        .find(|n| n.kind == oag_vex::collision::SurfaceKind::Floor)
        .expect("the oval has a floor");
    let mesh = &mut floor.geometry.meshes[0];
    for w in arm.windows(2) {
        let k = mesh.vertices.len() as u16;
        let quad = [
            edge(&w[0], -1.0),
            edge(&w[0], 1.0),
            edge(&w[1], -1.0),
            edge(&w[1], 1.0),
        ];
        mesh.vertices.extend(quad.map(|v| v.to_array()));
        mesh.vertex_scalars.extend([1.0; 4]);
        mesh.triangles.push([k, k + 1, k + 2]);
        mesh.triangles.push([k + 1, k + 3, k + 2]);
    }
    arm
}

#[test]
fn a_craft_put_back_on_a_track_files_fork_arm_drives_on_along_it() {
    let start = || {
        settled(crate::track_race::start(
            crate::track_race::setup(forked_oval(), crate::track_race::ship(), 7),
            ViewSetup::headless(),
            1,
        ))
    };
    let mut race = start();
    the_ring_stays_the_ring("forked oval", &race.core.sim);
    let places = arm_places(&race.core.sim);
    assert!(!places.is_empty(), "the arm stands apart from the ring");
    for (route, place) in places {
        race = start();
        put_back_from(&mut race, place);
        assert_eq!(race.core.sim.world.ships[0].driver.branching.route, route);
        // Two seconds on it is still on the arm, not steering back at the ring.
        for _ in 0..120 {
            race.tick(&PlayerInputs::none());
        }
        let position = race.core.sim.world.ships[0].physics.body.position;
        let line = race.core.sim.line_of(0);
        let near = (0..line.len())
            .map(|i| line.point(i).distance(position))
            .fold(f32::MAX, f32::min);
        assert!(near < 25.0, "{near} units off its line");
        assert_eq!(watch(&mut race).against, 0);
    }
}

/// A craft whose driver holds the ring, set down on `route`'s road beside where it is, two
/// thirds of the way along the inner fork. Returns the route its driver holds a round of the
/// round robin and a half later. Two craft, since a lone one's race learns no plans, and our
/// driver is offered a road by its plan.
fn knocked_onto(route: u16, outer: Range<usize>, inner: Range<usize>) -> u16 {
    let track = twice_forked_oval(outer, inner);
    let mut race = crate::track_race::start(
        crate::track_race::setup(track, crate::track_race::ship(), 7),
        ViewSetup::headless(),
        2,
    );
    race.core.sim.set_autopilot(true);
    let mut left = 4_000;
    loop {
        race.tick(&PlayerInputs::none());
        left -= 1;
        assert!(left > 0, "the craft never came past on the ring");
        let sim = &race.core.sim;
        let split = |r: &crate::routes::RouteLine| (r.merge + r.kept) % sim.ai_order.len();
        let (from, to) = (split(&sim.routes[1]), sim.routes[1].merge);
        let driver = &sim.world.ships[0].driver;
        let there = driver.index as usize == from + (to - from) * 2 / 3;
        if driver.branching.route == 0 && there {
            break;
        }
        // Held to the ring, whatever the coins say.
        race.core.sim.world.ships[0].driver.branching.route = 0;
        race.core.sim.world.ships[0].driver.branching.pending = 0;
    }
    let sim = &mut race.core.sim;
    let position = sim.world.ships[0].physics.body.position;
    let ring = sim
        .line_of(0)
        .point(sim.world.ships[0].driver.index as usize);
    let (at, _) = sim.routes[usize::from(route) - 1]
        .nearest_own_sample(position)
        .expect("the route has samples");
    let road = sim.routes[usize::from(route) - 1].line.point(at);
    sim.world.ships[0].physics.body.position = position + (road - ring);
    for _ in 0..12 {
        race.tick(&PlayerInputs::none());
    }
    race.core.sim.world.ships[0].driver.branching.route
}

#[test]
fn a_craft_knocked_onto_the_inner_of_two_forks_follows_it() {
    assert_eq!(knocked_onto(2, 4..30, 10..24), 2);
}

#[test]
fn the_fork_searched_is_the_one_passed_last() {
    let search = |forks: &[(u16, usize, usize)], ring| {
        crate::routes::fork_behind(forks.iter().copied(), ring, 1000)
    };
    // Fork 2 inside fork 1.
    let inside = [(1, 100, 800), (2, 400, 600)];
    assert_eq!(search(&inside, 50), None);
    assert_eq!(search(&inside, 100), Some(1));
    assert_eq!(search(&inside, 399), Some(1));
    assert_eq!(search(&inside, 400), Some(2));
    assert_eq!(search(&inside, 600), Some(1), "past the inner merge");
    assert_eq!(search(&inside, 800), None);
    // Fork 9 runs over the start line, with fork 1 inside it past the line.
    let over_the_line = [(1, 100, 300), (9, 900, 500)];
    for forks in [over_the_line, [over_the_line[1], over_the_line[0]]] {
        assert_eq!(search(&forks, 950), Some(9));
        assert_eq!(search(&forks, 50), Some(9));
        assert_eq!(
            search(&forks, 200),
            Some(1),
            "the larger split is not the later one"
        );
        assert_eq!(search(&forks, 400), Some(9));
    }
    // Both over the line, and a stretch that ends on it.
    assert_eq!(search(&[(8, 800, 200), (9, 900, 100)], 50), Some(9));
    assert_eq!(search(&[(8, 800, 200), (9, 900, 100)], 150), Some(8));
    assert_eq!(search(&[(8, 700, 0), (9, 800, 0)], 850), Some(9));
    // The same split: the first in the list.
    assert_eq!(search(&[(5, 100, 300), (6, 100, 500)], 200), Some(5));
}
