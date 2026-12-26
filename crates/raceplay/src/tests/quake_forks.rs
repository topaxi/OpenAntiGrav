//! A Quake on a forked 2048 circuit: it starts on the firer's own route, runs down both routes
//! of a fork and joins again (`docs/ghidra/functions/vita-2048-eu-v104/quake-wave.md`, "Forks").
//!
//! `altima` forks twice off its ring `0, 1, 3, 5`: after path `3` into `1` and `4`, after path `5`
//! into `0` and `2`.

use super::*;
use oag_gameplay::PlayerInputs;

const ALTIMA: &str = r"data\art\published\environments\altima\track.vex";

/// Every 2048 circuit whose track forks, `mall`'s chains and nested forks among them.
const FORKED: [&str; 12] = [
    ALTIMA,
    r"data\art\published\environments\arena\track.vex",
    r"data\art\published\environments\bridge\track.vex",
    r"data\art\published\environments\mall\track.vex",
    r"data\art\published\environments\park\track.vex",
    r"data\art\published\environments\sol\track.vex",
    r"data\art\published\environments\square\track.vex",
    r"data\art\published\environments\subway\track.vex",
    r"data\art\published\environments\tower\track.vex",
    r"data\art\published\DLC1\environments\zone_3\track.vex",
    r"data\art\published\DLC1\environments\anulpha_pass\track.vex",
    r"data\art\published\DLC1\environments\ubermall\track.vex",
];

/// The ring path before the first fork, the route it keeps and the side route.
const BEFORE: u16 = 3;
const MAIN: u16 = 1;
const SIDE: u16 = 4;

fn altima() -> Option<Race> {
    start(ALTIMA)
}

fn start(track: &str) -> Option<Race> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/extracted/vita/PCSF00007");
    if !path.join("patch-v104").exists() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {} is missing",
            path.display()
        );
        return None;
    }
    let loaded = crate::load(&crate::Options {
        source: path.display().to_string(),
        class: "VENOM".to_string(),
        mode: Mode::SingleRace,
        track: Some(track.to_string()),
        no_effects: true,
        ..crate::Options::default()
    })
    .expect("loading a 2048 race");
    let mut race = Race::start(loaded.setup, loaded.view, loaded.modules);
    // No driver touches the craft: they are held where each test puts them.
    race.core.sim.world.ship_count = 3;
    for ship in race.core.sim.world.ships.iter_mut().take(3) {
        ship.active = true;
    }
    Some(race)
}

/// Just over the road at control point `node` of `path`.
fn over(race: &Race, path: u16, node: usize) -> Vec3 {
    let point = race
        .core
        .sim
        .spline
        .control(path, node)
        .unwrap_or_else(|| panic!("path {path} has no node {node}"));
    Vec3::from_array(point.lifted_pos()) + Vec3::Y
}

/// Holds the three craft at `at` for `ticks`, returning the highest lift each reached.
fn hold(race: &mut Race, at: [Vec3; 3], ticks: usize) -> [f32; 3] {
    let mut peak = [0.0f32; 3];
    for _ in 0..ticks {
        for (ship, position) in race.core.sim.world.ships.iter_mut().zip(at) {
            ship.physics.body.position = position;
            ship.physics.body.linear_velocity = Vec3::ZERO;
            ship.physics.body.angular_velocity = Vec3::ZERO;
        }
        race.tick(&PlayerInputs::default());
        for (peak, ship) in peak.iter_mut().zip(&race.core.sim.world.ships) {
            *peak = peak.max(ship.quake_lift);
        }
    }
    peak
}

/// Fires slot 0's Quake with the three craft at `at`, then holds them there for the wave's life.
fn quake_from(race: &mut Race, at: [Vec3; 3]) -> [f32; 3] {
    hold(race, at, 2);
    assert!(race.core.sim.launch_quake(0), "the Quake did not launch");
    hold(race, at, 320)
}

/// `true` where the two routes stand far enough apart that a wave on one cannot reach the other.
fn apart(a: Vec3, b: Vec3) -> bool {
    a.distance(b) > 120.0
}

#[test]
#[ignore = "needs the unpacked 2048 packages in data/extracted/"]
fn a_wave_fired_before_a_fork_runs_down_both_routes() {
    let Some(mut race) = altima() else {
        return;
    };
    let spline = &race.core.sim.spline;
    let firer = over(&race, BEFORE, spline.control_count(BEFORE) - 40);
    let main = over(&race, MAIN, spline.control_count(MAIN) / 2);
    let side = over(&race, SIDE, spline.control_count(SIDE) / 2);
    assert!(apart(main, side), "the routes are too close to tell apart");

    let peak = quake_from(&mut race, [firer, main, side]);
    assert!(peak[1] > 0.1, "the main route was not reached: {peak:?}");
    assert!(peak[2] > 0.1, "the side route was not reached: {peak:?}");
}

#[test]
#[ignore = "needs the unpacked 2048 packages in data/extracted/"]
fn a_wave_fired_on_the_main_route_past_a_fork_stays_off_the_side_route() {
    let Some(mut race) = altima() else {
        return;
    };
    let spline = &race.core.sim.spline;
    let count = spline.control_count(MAIN);
    let firer = over(&race, MAIN, count / 4);
    let main = over(&race, MAIN, count * 3 / 4);
    let side = over(&race, SIDE, spline.control_count(SIDE) / 2);
    assert!(apart(main, side), "the routes are too close to tell apart");

    let peak = quake_from(&mut race, [firer, main, side]);
    assert!(peak[1] > 0.1, "its own route was not reached: {peak:?}");
    assert!(peak[2] <= 0.1, "the side route was reached: {peak:?}");
}

#[test]
#[ignore = "needs the unpacked 2048 packages in data/extracted/"]
fn a_wave_fired_on_a_side_route_runs_along_it_and_not_the_other() {
    let Some(mut race) = altima() else {
        return;
    };
    let spline = &race.core.sim.spline;
    let count = spline.control_count(SIDE);
    let firer = over(&race, SIDE, count / 5);
    let side = over(&race, SIDE, count * 3 / 5);
    let main = over(&race, MAIN, spline.control_count(MAIN) / 2);
    assert!(apart(main, side), "the routes are too close to tell apart");

    let peak = quake_from(&mut race, [firer, side, main]);
    assert!(peak[1] > 0.1, "its own route was not reached: {peak:?}");
    assert!(peak[2] <= 0.1, "it ran along the other route: {peak:?}");
}

/// The road's lift, the fire and the `~QUAKETRAVEL` emitter each have one per front.
#[test]
#[ignore = "needs the unpacked 2048 packages in data/extracted/"]
fn a_split_wave_is_drawn_and_heard_on_both_routes() {
    let Some(mut race) = altima() else {
        return;
    };
    let count = race.core.sim.spline.control_count(BEFORE);
    let firer = over(&race, BEFORE, count - 40);
    let at = [firer; 3];
    hold(&mut race, at, 2);
    assert!(race.core.sim.launch_quake(0), "the Quake did not launch");
    let mut twice = false;
    for _ in 0..320 {
        hold(&mut race, at, 1);
        if let [Some(one), Some(other)] = race.quake_points()
            && apart(one, other)
        {
            let waves = race.quake_waves();
            assert!(waves.iter().all(|wave| wave.point_b[3] > 0.0), "{waves:?}");
            assert_eq!(race.core.quake_heard_from(), race.quake_points());
            twice = true;
        }
    }
    assert!(twice, "the fronts were never drawn apart");
}

/// Walks a front into each of `race`'s forks: it splits, and later there is one again. A
/// `backward` wave forks where the routes join.
pub(super) fn splits_and_joins(race: &Race, track: &str, backward: bool) {
    let spline = &race.core.sim.spline;
    let mut forks = 0;
    for path in 0..u16::MAX {
        if spline.control_count(path) == 0 {
            break;
        }
        use oag_weapons::projectile::quake::fronts::Paths;
        let ahead = if backward {
            Paths::prev(&**spline, path)
        } else {
            Paths::next(&**spline, path)
        };
        if ahead[1].is_none() {
            continue;
        }
        forks += 1;
        let mut fronts = oag_weapons::projectile::quake::fronts::Fronts {
            lead: oag_weapons::projectile::quake::fronts::Cursor {
                path,
                node: if backward {
                    1
                } else {
                    u16::try_from(spline.control_count(path) - 2).expect("a node")
                },
                past: 0.0,
            },
            second: None,
        };
        let (mut split, mut joined) = (false, false);
        // 270 units a second for two minutes, well past any lap.
        for _ in 0..7200 {
            fronts.walk(&**spline, 4.5, backward);
            split |= fronts.second.is_some();
            if split && fronts.second.is_none() {
                joined = true;
                break;
            }
        }
        assert!(split, "{track}: path {path}'s fork never split the wave");
        assert!(joined, "{track}: path {path}'s fronts never joined");
    }
    assert!(forks > 0, "{track}: no fork");
}

/// Every fork of every forked circuit splits the walk and later leaves one front again, the
/// shorter route's and the longer's alike.
#[test]
#[ignore = "needs the unpacked 2048 packages in data/extracted/"]
fn every_2048_fork_splits_the_wave_and_joins_it_again() {
    for track in FORKED {
        let Some(race) = start(track) else {
            return;
        };
        splits_and_joins(&race, track, false);
    }
}

/// The screen flash starts from the front beside the player, not from whichever was drawn last.
#[test]
fn the_flash_is_the_nearer_fronts() {
    use crate::quake_road::nearest_flash;
    let eye = Vec3::new(100.0, 0.0, 0.0);
    let beside = (Vec3::new(110.0, 0.0, 0.0), Vec3::new(111.0, 0.0, 0.0));
    let away = (Vec3::new(400.0, 0.0, 0.0), Vec3::new(401.0, 0.0, 0.0));
    for fronts in [[Some(beside), Some(away)], [Some(away), Some(beside)]] {
        assert_eq!(nearest_flash(fronts, eye), Some(beside.1));
    }
    assert_eq!(nearest_flash([None, None], eye), None);
}

/// The HD circuits that fork, on HD's own disc.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn every_hd_fork_splits_the_wave_and_joins_it_again() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    for track in super::emp_fork::FORKED {
        let loaded = crate::load(&crate::Options {
            source: image.display().to_string(),
            class: "VENOM".to_string(),
            mode: Mode::SingleRace,
            track: Some(track.to_string()),
            no_effects: true,
            ..crate::Options::default()
        })
        .expect("loading an HD race");
        let race = Race::start(loaded.setup, loaded.view, loaded.modules);
        assert!(
            race.core.sim.quake_forks(),
            "{track}: the wave does not fork"
        );
        splits_and_joins(&race, track, false);
    }
}

/// A road two routes share at no point is one route's alone: every control point away from
/// the joins stands on its own path, across the road's whole width.
#[test]
#[ignore = "needs the unpacked 2048 packages in data/extracted/"]
fn a_craft_anywhere_across_a_route_is_on_its_road() {
    for track in FORKED {
        let Some(race) = start(track) else {
            return;
        };
        let spline = &race.core.sim.spline;
        let paths = (0..u16::MAX).take_while(|&path| spline.control_count(path) > 0);
        for path in paths {
            for node in 0..spline.control_count(path) {
                let point = spline.control(path, node).expect("a node");
                let lateral = Vec3::from_array(point.lateral);
                for off in [
                    -0.9 * point.half_width_left,
                    0.0,
                    0.9 * point.half_width_right,
                ] {
                    let at = Vec3::from_array(point.lifted_pos()) + lateral * off + Vec3::Y * 2.0;
                    assert!(
                        race.core.sim.on_road(path, at),
                        "{track}: path {path} node {node} offset {off}"
                    );
                }
            }
        }
    }
}
