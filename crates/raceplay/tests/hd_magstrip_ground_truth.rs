//! Chenghou Project reversed on HD lays a `Floor` under its magstrip on the strip's own corners,
//! and a craft over it is held by the strip (`docs/formats/collision.md`, "A floor under a
//! magstrip").
//!
//! `#[ignore]`d, needs the HD disc image.

use std::collections::BTreeSet;

use oag_core::math::{Mat3, Quat, Vec3};
use oag_gameplay::input::{Button, Input};
use oag_gameplay::{InputSnapshot, PlayerInputs};
use oag_physics::collide::{CollisionWorld, Ray, Raycaster, Tie};
use oag_physics::{Surface, TriangleSoup};
use oag_raceplay::{Options, Race, SimLoad, ViewSetup};

const HD: &str = "hdfury-ps3-eu-dec.iso";
const CHENGHOU_REVERSED: &str = "/data/environments/04_chenghou_project/track_reversed.vex";

/// Ticks to past the countdown and the release of the grid's hover cap (`hover-target.md`).
const SETTLED: usize = 1500;

fn load(source: &str, track: &str, mode: oag_race::Mode) -> anyhow::Result<SimLoad> {
    oag_raceplay::load_sim(&Options {
        source: source.to_string(),
        class: "VENOM".to_string(),
        mode,
        track: Some(track.to_string()),
        seed: Some(1),
        ..Options::default()
    })
}

fn start(mut loaded: SimLoad, tie: Option<Tie>) -> Race {
    if let Some(tie) = tie {
        loaded.setup.collision = loaded.setup.collision.with_tie(tie);
    }
    Race::start(loaded.setup, ViewSetup::headless(), loaded.modules)
}

/// `MagFloor` triangles that share all three corners with a `Floor` one, and all of them.
fn doubled(world: &CollisionWorld) -> (usize, usize) {
    let keys = |surface| {
        world
            .colliders()
            .iter()
            .filter(move |c| c.surface() == surface)
            .flat_map(|c: &TriangleSoup| (0..c.triangle_count()).filter_map(|t| c.triangle(t)))
            .map(|corners| {
                let mut key = corners.map(|v| v.to_array().map(f32::to_bits));
                key.sort_unstable();
                key
            })
    };
    let floor: BTreeSet<_> = keys(Surface::Floor).collect();
    (
        keys(Surface::MagFloor)
            .filter(|k| floor.contains(k))
            .count(),
        keys(Surface::MagFloor).count(),
    )
}

/// What a craft flown over the crest of the strip did: the ticks it spent above the strip, how
/// many of them with the lock full, and the highest it rode above the line.
struct Flight {
    over: usize,
    locked: usize,
    highest: f32,
}

/// Puts the player on the line 20 samples before the long strip at 120 units a second, holds
/// the throttle alone and flies it past the strip's end.
fn fly(tie: Option<Tie>) -> Option<Flight> {
    let image = oag_testdata::image(HD)?;
    let loaded = load(
        &image.display().to_string(),
        CHENGHOU_REVERSED,
        oag_race::Mode::TimeTrial,
    )
    .expect("loading the race");
    let mut race = start(loaded, tie);
    for _ in 0..SETTLED {
        race.tick_sim_only(&PlayerInputs::none());
    }

    let spline = race.core.sim.spline().clone();
    // The strip alone, whatever lies on it.
    let mut strip = CollisionWorld::new();
    for collider in race.core.sim.collision().colliders() {
        if collider.surface() == Surface::MagFloor {
            strip.push(collider.clone());
        }
    }
    let on_strip = |index: usize| {
        let sample = spline.sample(index)?;
        let down = Vec3::from_array(sample.down);
        let ray = Ray::new(Vec3::from_array(sample.pos) - down * 3.0, down, 6.0);
        strip.raycast(ray, None, false)
    };
    let stretch: Vec<usize> = (100..2000).filter(|&i| on_strip(i).is_some()).collect();
    assert!(stretch.len() > 150, "the long strip: {}", stretch.len());

    let begin = stretch[0] - 20;
    let sample = spline.sample(begin).expect("on the line");
    let next = spline.sample(begin + 1).expect("on the line");
    let position = Vec3::from_array(sample.pos);
    let up = -Vec3::from_array(sample.down).normalize();
    let along = Vec3::from_array(next.pos) - position;
    let forward = (along - up * along.dot(up)).normalize();
    let body = &mut race.core.sim.world.ships[0].physics.body;
    body.position = position + up * 3.0;
    body.orientation = Quat::from_mat3(&Mat3::from_cols(forward.cross(up), up, -forward));
    body.linear_velocity = forward * 120.0;
    body.angular_velocity = Vec3::ZERO;

    let mut flight = Flight {
        over: 0,
        locked: 0,
        highest: 0.0,
    };
    let mut buttons = Input::new();
    for tick in 0..400 {
        buttons.begin_frame(Button::Cross.bit());
        race.tick_sim_only(&PlayerInputs::single(InputSnapshot {
            buttons,
            ..InputSnapshot::new()
        }));
        let ship = &race.core.sim.world.ships[0].physics;
        let (index, sample, _) = spline.nearest(ship.body.position).expect("near the line");
        let height =
            (Vec3::from_array(sample.pos) - ship.body.position).dot(Vec3::from_array(sample.down));
        if tick % 10 == 0 {
            println!(
                "{tie:?} tick {tick} line {index} height {height:.2} lock {:.1} speed {:.1}",
                ship.mag_lock_blend,
                ship.body.linear_velocity.length()
            );
        }
        if index > stretch[stretch.len() - 1] {
            break;
        }
        if index >= stretch[0] {
            flight.over += 1;
            flight.locked += usize::from(ship.mag_lock_blend == 1.0);
            flight.highest = flight.highest.max(height);
        }
    }
    Some(flight)
}

/// The strip holds the craft over the crest, and does so because of the tie: with the floor
/// winning it, the same flight never locks and sails off the crest.
#[test]
#[ignore = "needs the HD disc image"]
fn the_chenghou_magstrip_holds_a_craft_over_the_floor_beneath_it() {
    let Some(held) = fly(None) else { return };
    assert!(held.over > 60, "only {} ticks over the strip", held.over);
    assert!(
        held.locked * 10 > held.over * 9,
        "locked {} of {} ticks",
        held.locked,
        held.over
    );
    assert!(held.highest < 5.0, "rode {} above the line", held.highest);

    let loose = fly(Some(Tie::FirstCollider)).expect("the image is there");
    assert_eq!(loose.locked, 0);
    assert!(
        loose.highest > 20.0,
        "rode {} above the line",
        loose.highest
    );
}

/// Every magstrip triangle a floor lies under answers `MagFloor` to a ray down its normal.
#[test]
#[ignore = "needs the HD disc image"]
fn every_doubled_magstrip_triangle_answers_as_the_strip() {
    let Some(image) = oag_testdata::image(HD) else {
        return;
    };
    for (track, twins) in [
        (CHENGHOU_REVERSED, (785, 788)),
        (
            "/data/environments/modesto_heights/track_reversed.vex",
            (48, 120),
        ),
    ] {
        let world = load(
            &image.display().to_string(),
            track,
            oag_race::Mode::TimeTrial,
        )
        .expect("loading the race")
        .setup
        .collision;
        assert_eq!(doubled(&world), twins, "{track}");
        let mut answers = [0usize; 2];
        for soup in world.colliders() {
            if soup.surface() != Surface::MagFloor {
                continue;
            }
            for [a, b, c] in (0..soup.triangle_count()).filter_map(|t| soup.triangle(t)) {
                let normal = (b - a).cross(c - a).normalize_or_zero();
                let ray = Ray::new((a + b + c) / 3.0 + normal * 3.0, -normal, 6.0);
                let hit = world.raycast(ray, None, false).map(|h| h.surface);
                answers[usize::from(hit == Some(Surface::MagFloor))] += 1;
            }
        }
        println!("{track}: [other, MagFloor] = {answers:?}");
        assert_eq!(answers, [0, twins.1], "{track}");
    }
}

/// Prints, per circuit, the doubled magstrip triangles and whether a race hashes the same under
/// either [`Tie`]. `OAG_TIE_SOURCE` names the image and `OAG_TIE_TRACKS` a file of track paths.
#[test]
#[ignore = "scratch sweep: OAG_SWEEP=1, needs data/images/"]
fn the_tie_across_circuits_sweep() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let source = std::env::var("OAG_TIE_SOURCE").expect("OAG_TIE_SOURCE");
    let list = std::env::var("OAG_TIE_TRACKS").expect("OAG_TIE_TRACKS");
    let ticks: usize = std::env::var("OAG_TICKS").map_or(3600, |t| t.parse().expect("OAG_TICKS"));
    for track in std::fs::read_to_string(list).expect("the list").lines() {
        let run = |tie| -> anyhow::Result<_> {
            let loaded = load(&source, track, oag_race::Mode::SingleRace)?;
            let twins = doubled(&loaded.setup.collision);
            let mut race = start(loaded, tie);
            let mut hashes = Vec::new();
            for tick in 1..=ticks {
                race.tick_sim_only(&PlayerInputs::none());
                if tick % 60 == 0 {
                    hashes.push(race.core.sim.state_hash());
                }
            }
            Ok((twins, hashes))
        };
        match (
            run(Some(Tie::FirstCollider)),
            run(Some(Tie::LastCollider)),
            run(None),
        ) {
            (Ok(first), Ok(last), Ok(own)) => {
                let split = first.1.iter().zip(&last.1).position(|(a, b)| a != b);
                let rule = [own.1 == first.1, own.1 == last.1];
                println!(
                    "TIE {track}: doubled {:?}, first/last part at second {split:?}, \
                     the title's own equals [first, last] {rule:?}",
                    first.0
                );
            }
            (first, ..) => println!("TIE {track}: not raced: {:#}", first.err().unwrap()),
        }
    }
}
