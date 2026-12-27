//! A craft put back on an arm of a fork drives on along that arm, and one put back on the ring
//! is told it is on the ring (`docs/gameplay/ai.md`, "A craft put down on a route").

use super::*;
use oag_gameplay::PlayerInputs;
use oag_vex::track::{AiTrack, Junction, Path};

use crate::breadcrumbs::{self, Breadcrumbs};

/// How far a route's sample must be from every ring sample to count as its own road.
const APART: f32 = 30.0;
/// The five seconds after a put-back that are watched.
const WATCHED: usize = 300;
/// Ticks of racing before the put-back, past the countdown.
const SETTLE: usize = 500;

/// A route's own samples that lie well away from the ring, a quarter, half and three quarters
/// along the stretch of them, as `(route number, position)`.
fn arm_places(sim: &RaceSim) -> Vec<(u16, Vec3)> {
    let ring: Vec<Vec3> = sim
        .ai_order
        .iter()
        .filter_map(|&i| sim.spline.sample(i as usize))
        .map(|s| Vec3::from_array(s.pos))
        .collect();
    let mut places = Vec::new();
    for (k, route) in sim.routes.iter().enumerate() {
        let apart: Vec<Vec3> = (route.kept..route.order.len())
            .filter_map(|i| sim.spline.sample(route.order[i] as usize))
            .map(|s| Vec3::from_array(s.pos))
            .filter(|&p| ring.iter().all(|r| r.distance(p) >= APART))
            .collect();
        for quarter in 1..4 {
            if let Some(&p) = apart.get(apart.len() * quarter / 4) {
                places.push((k as u16 + 1, p));
            }
        }
    }
    places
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

/// Of the [`WATCHED`] ticks after now, how many slot 0 spends moving against the road it is on.
fn ticks_against_the_lap(race: &mut Race) -> usize {
    (0..WATCHED)
        .filter(|_| {
            race.tick(&PlayerInputs::none());
            let body = &race.core.sim.world.ships[0].physics.body;
            // The spline's nearest sample rather than the lap tracker's road, whose memory
            // is still of the place the craft was taken from. Beside an arm it is the arm's.
            race.core
                .sim
                .spline
                .nearest(body.position)
                .is_some_and(|(_, sample, _)| {
                    body.linear_velocity.dot(Vec3::from_array(sample.tangent)) < -20.0
                })
        })
        .count()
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

/// Puts slot 0 back on each arm of `circuit`'s forks and watches it for five seconds.
fn every_arm_is_driven_on(name: &str, image: &str, entry: &str) {
    let loaded = crate::load(&crate::Options {
        source: image.to_string(),
        class: "VENOM".to_string(),
        mode: Mode::SingleRace,
        track: Some(entry.to_string()),
        seed: Some(1),
        no_effects: true,
        ..crate::Options::default()
    })
    .unwrap_or_else(|e| panic!("{name}: {e}"));
    let setup = loaded.setup;
    let start = || {
        settled(Race::start(
            setup.clone(),
            crate::tests::fixture_view(),
            crate::extensions::Prepared::default(),
        ))
    };
    let mut race = start();
    the_ring_stays_the_ring(name, &race.core.sim);
    let places = arm_places(&race.core.sim);
    assert!(!places.is_empty(), "{name}: no arm stands apart");
    let mut failed = Vec::new();
    for (route, place) in places {
        race = start();
        put_back_from(&mut race, place);
        let seated = race.core.sim.world.ships[0].driver.branching.route;
        let against = ticks_against_the_lap(&mut race);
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
    let mut archives = oag_2048::open(&source).expect("mounting 2048");
    let mut names = vec![oag_2048::TITLE.plugin_definition];
    names.extend(oag_2048::TITLE.track_plugin_definition);
    let documents = crate::catalogue::documents(&mut archives, &names);
    let entry = crate::catalogue::every_track(&documents)
        .into_iter()
        .find(|t| t.id == "mall")
        .expect("2048 ships mall")
        .entry_name();
    every_arm_is_driven_on("mall", &source, &entry);
}

/// The paths of [`forked_oval`].
const SPLIT: usize = 8;
const MERGE: usize = 24;
/// How far out its arm swings.
const SWING: f32 = 80.0;

/// Our own oval with its second stretch forked: an arm swinging [`SWING`] out to the side of
/// the ring, with its own floor, and no wall along either road of the fork.
fn forked_oval() -> oag_trackfile::Track {
    let mut track = oag_trackfile::fixture::oval();
    let ring = track.ai.paths[0].points.clone();
    let max_spacing = track.ai.paths[0].max_spacing;
    let path = |points: &[oag_vex::track::SplinePoint], entry, exit| Path {
        points: points.to_vec(),
        max_spacing,
        entry: Some(entry),
        exit: Some(exit),
    };
    let arm: Vec<_> = (SPLIT..MERGE)
        .map(|i| {
            let mut point = ring[i];
            let t = (i - SPLIT) as f32 / (MERGE - 1 - SPLIT) as f32;
            let out = SWING * 4.0 * t * (1.0 - t);
            for k in 0..3 {
                point.pos[k] += point.lateral[k] * out;
            }
            point
        })
        .collect();
    let floor: Vec<[Vec3; 4]> = arm
        .windows(2)
        .map(|w| {
            let edge = |p: &oag_vex::track::SplinePoint, side: f32| {
                Vec3::from_array(p.pos) + Vec3::from_array(p.lateral) * (side * p.half_width_left)
            };
            [
                edge(&w[0], -1.0),
                edge(&w[0], 1.0),
                edge(&w[1], -1.0),
                edge(&w[1], 1.0),
            ]
        })
        .collect();
    let floor_node = &mut track.nodes[0];
    let mesh = &mut floor_node.geometry.meshes[0];
    for quad in floor {
        let k = mesh.vertices.len() as u16;
        mesh.vertices.extend(quad.map(|v| v.to_array()));
        mesh.vertex_scalars.extend([1.0; 4]);
        mesh.triangles.push([k, k + 1, k + 2]);
        mesh.triangles.push([k + 1, k + 3, k + 2]);
    }
    track
        .nodes
        .retain(|n| n.kind != oag_vex::collision::SurfaceKind::Wall);
    track.ai = AiTrack {
        version: track.ai.version,
        paths: vec![
            path(&ring[..SPLIT], 0, 1),
            path(&ring[SPLIT..MERGE], 1, 2),
            path(&ring[MERGE..], 2, 0),
            path(&arm, 1, 2),
        ],
        junctions: vec![
            Junction {
                prev: [Some(2), None],
                next: [Some(0), None],
            },
            Junction {
                prev: [Some(0), None],
                next: [Some(1), Some(3)],
            },
            Junction {
                prev: [Some(1), Some(3)],
                next: [Some(2), None],
            },
        ],
    };
    track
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
        assert_eq!(ticks_against_the_lap(&mut race), 0);
    }
}
