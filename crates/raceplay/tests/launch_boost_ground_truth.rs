//! The launch boost against what Pulse PSP's own craft does off the line.
//!
//! **`#[ignore]`d and never run in CI**: it needs `data/images/pulse-psp-usa.chd`.
//!
//! Five launches were read off PPSSPP on 2026-10-01 with
//! `scripts/psp-launch-boost.py` (`RESTART RACE`, a breakpoint on
//! `Weapons_DispatchFire` once a frame, the craft's multiplier, grade, clock and
//! rigid body read each time). Time Trial, Venom, Assegai, `16_Track`. Thrust was
//! held through the countdown, or first pressed 10, 24, 30 and 80 frames after
//! the craft is released; the capture names the frame the thrust first landed
//! (`craft+0x2d5`) as the edge, and every figure below is the craft's speed along
//! its own forward axis that many frames after it. See `docs/physics/launch-boost.md`.

use oag_gameplay::PlayerInputs;
use oag_race::state::COUNTDOWN_TICKS;
use oag_raceplay as race;

const TRACK: &str = "Data\\Environments\\16_Track\\track.vex";

/// One captured launch: the frame, counted from the release frame, that thrust
/// first landed on, and the original's forward speed `offset` frames after it.
struct Launch {
    name: &'static str,
    edge: u64,
    speeds: &'static [(u64, f32)],
}

const LAUNCHES: [Launch; 5] = [
    Launch {
        name: "held through the countdown (stall, then the multiplier is dropped)",
        edge: 1,
        speeds: &[(20, 16.7227), (30, 26.9779), (60, 65.7823), (90, 90.7128)],
    },
    Launch {
        name: "first thrust 11 frames in (the perfect window)",
        edge: 12,
        speeds: &[(20, 25.5863), (30, 43.3182), (60, 88.3981), (120, 115.0564)],
    },
    Launch {
        name: "first thrust 25 frames in (the stall window after it)",
        edge: 26,
        speeds: &[(20, 16.7062), (30, 26.9680), (60, 59.5063), (90, 86.4195)],
    },
    Launch {
        name: "first thrust 31 frames in (after the stall window)",
        edge: 32,
        speeds: &[(20, 20.0983), (30, 32.2298), (60, 64.3404), (90, 89.7790)],
    },
    Launch {
        name: "first thrust 81 frames in (after the whole window)",
        edge: 82,
        speeds: &[(20, 13.1898), (30, 21.0137)],
    },
];

fn held(on: bool) -> oag_gameplay::InputSnapshot {
    let mut buttons = oag_gameplay::input::Input::new();
    if on {
        buttons.begin_frame(oag_gameplay::input::Button::Cross.bit());
        buttons.begin_frame(oag_gameplay::input::Button::Cross.bit());
    }
    oag_gameplay::InputSnapshot {
        buttons,
        ..oag_gameplay::InputSnapshot::new()
    }
}

fn start(track: &str) -> Option<race::Race> {
    let image = oag_testdata::image("data/images/pulse-psp-usa.chd")?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        track: Some(track.to_string()),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::TimeTrial,
        ..race::Options::default()
    })
    .expect("loading the race");
    Some(race::Race::start(loaded.setup, loaded.view, loaded.modules))
}

/// Forward speed and position after each tick from the release frame (tick
/// `COUNTDOWN_TICKS - 1`) on, with thrust first held at the release frame plus
/// `edge`.
fn fly(track: &str, edge: u64, frames: u64) -> Vec<(f32, oag_core::math::Vec3)> {
    let mut race = start(track).expect("an image");
    let release = COUNTDOWN_TICKS - 1;
    for _ in 0..release {
        race.tick(&PlayerInputs::single(held(false)));
    }
    (0..frames)
        .map(|frame| {
            race.tick(&PlayerInputs::single(held(frame >= edge)));
            let body = &race.core.ship().physics.body;
            (
                body.linear_velocity
                    .dot(body.orientation * oag_core::math::Vec3::NEG_Z),
                body.position,
            )
        })
        .collect()
}

/// How far ours may be from the original, as a fraction of its speed.
///
/// The original's step is `1/59.94` s and ours is `1/60`, a `0.1 %` difference in
/// every per-frame increment, and its craft rests `0.1` units off ours in `z`
/// on the grid; the worst figure below is `0.65 %`. Without the boost the same
/// comparison is `21 %` off at 20 frames (held through) and the test fails.
const TOLERANCE: f32 = 0.01;

#[test]
#[ignore = "needs a disc image in data/images/"]
fn each_launch_matches_the_original_off_the_line() {
    if oag_testdata::image("data/images/pulse-psp-usa.chd").is_none() {
        return;
    }
    for launch in &LAUNCHES {
        let last = launch.speeds.iter().map(|&(o, _)| o).max().unwrap_or(0);
        let ours: Vec<f32> = fly(TRACK, launch.edge, launch.edge + last + 2)
            .into_iter()
            .map(|(speed, _)| speed)
            .collect();
        for &(offset, original) in launch.speeds {
            // The capture's row is read after the frame's integration, which is
            // the speed after tick `edge + offset`.
            let at = (launch.edge + offset) as usize;
            let off = (ours[at] - original).abs() / original;
            println!(
                "{}: edge + {offset}: ours {:.3}, original {original}, {:.2} %",
                launch.name,
                ours[at],
                off * 100.0
            );
            assert!(
                off < TOLERANCE,
                "{}: {offset} frames after the first thrust ours is {:.3}, the original {original}",
                launch.name,
                ours[at]
            );
        }
    }
}

/// Thrust held through the countdown on two circuits: the original's speed and
/// the distance it has covered from the first thrust frame, 20, 60 and 120
/// frames on. `(offset, speed, distance)`.
///
/// The distance is the length of the displacement rather than a coordinate, so
/// the same table serves a start that runs along `+X` and one along `+Z`. This is
/// the comparison the previous lane's report called the largest term left: ours
/// was 18 units behind at 120 frames before the boost.
/// `(offset, speed, distance)` rows for one circuit.
type HeldRows = [(u64, f32, f32); 3];

const HELD: [(&str, HeldRows); 2] = [
    (
        "Data\\Environments\\16_Track\\track.vex",
        [
            (20, 16.721, 2.719),
            (60, 65.777, 29.217),
            (120, 106.637, 118.449),
        ],
    ),
    (
        "Data\\Environments\\01_Track\\track.vex",
        [
            (20, 16.749, 2.723),
            (60, 65.835, 29.260),
            (120, 106.450, 118.376),
        ],
    ),
];

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_held_through_launch_covers_the_originals_ground_on_two_circuits() {
    if oag_testdata::image("data/images/pulse-psp-usa.chd").is_none() {
        return;
    }
    for (track, rows) in HELD {
        let ours = fly(track, 1, 125);
        let origin = ours[1].1;
        for (offset, speed, distance) in rows {
            let (our_speed, position) = ours[(1 + offset) as usize];
            let our_distance = (position - origin).length();
            println!(
                "{track}: {offset} frames on: speed {our_speed:.3} against {speed}, \
                 distance {our_distance:.3} against {distance}"
            );
            assert!(
                (our_speed - speed).abs() / speed < TOLERANCE,
                "{track}: speed {offset} frames on is {our_speed}, the original {speed}"
            );
            assert!(
                (our_distance - distance).abs() / distance < 2.0 * TOLERANCE,
                "{track}: {offset} frames on ours has covered {our_distance}, the original {distance}"
            );
        }
    }
}

/// Every title that authors `<StartBoost>` flies it, and the loader says whose law it is: Pulse
/// PSP's own (measured), the carried-over law everywhere else, Pure's compiled-in boost its own.
/// Fails if a title's `start_boost` rule is dropped, or its report line stops naming the source.
#[test]
#[ignore = "needs disc images in data/images/"]
fn every_title_flies_a_launch_boost_and_names_its_source() {
    let psp = authored("data/images/pulse-psp-usa.chd").expect("the PSP disc");
    for (image, line, equals_psp) in [
        (
            "data/images/pulse-psp-usa.chd",
            "is measured on this title",
            true,
        ),
        (
            "data/images/pulse-psp-eu.chd",
            "is measured on this title",
            true,
        ),
        (
            "data/images/pulse-ps2-eu.chd",
            "inherited from Wipeout Pulse (PSP)",
            true,
        ),
        (
            "data/images/hdfury-ps3-eu-dec.iso",
            "inherited from Wipeout Pulse (PSP)",
            false,
        ),
        (
            "data/images/omega-ps4-eu.pkg",
            "inherited from Wipeout HD",
            false,
        ),
        (
            "data/test-vpk/2048-PCSF00007-dlc1.vpk",
            "inherited from Wipeout HD",
            false,
        ),
    ] {
        let Some((boost, report)) = authored(image) else {
            continue;
        };
        let boost = boost.unwrap_or_else(|| panic!("{image}: no launch boost"));
        assert!(
            report
                .iter()
                .any(|l| l.starts_with("<StartBoost>") && l.contains(line)),
            "{image}: report names no source ({line}): {report:?}"
        );
        println!("{image}: {boost:?} equals PSP's: {}", Some(boost) == psp.0);
        if equals_psp {
            assert_eq!(
                Some(boost),
                psp.0,
                "{image}: authors a different StartBoost"
            );
        }
    }
}

fn authored(image: &str) -> Option<(Option<oag_physics::launch::StartBoost>, Vec<String>)> {
    let path = oag_testdata::image(image)?;
    let loaded = race::load_sim(&race::Options {
        source: path.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        ..race::Options::default()
    })
    .unwrap_or_else(|e| panic!("{image}: loading the race: {e}"));
    Some((loaded.setup.start_boost, loaded.report))
}

/// On Pulse PS2 a correctly timed thrust at GO boosts and one held through the countdown stalls,
/// the PSP's graded law carried over (`start_boost_carried`). Ratios, not the PSP's absolute
/// speeds: the PS2 is unmeasured. Fails if the PS2 loses its launch boost (the two launches then
/// fly the same).
#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn pulse_ps2_times_its_launch_like_the_psp() {
    let Some(image) = oag_testdata::image("data/images/pulse-ps2-eu.chd") else {
        return;
    };
    let speed_after = |edge: u64, frames: u64| {
        let loaded = race::load_sim(&race::Options {
            source: image.display().to_string(),
            class: "VENOM".to_string(),
            mode: oag_race::Mode::TimeTrial,
            ..race::Options::default()
        })
        .expect("loading the PS2 race");
        let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
        for _ in 0..COUNTDOWN_TICKS - 1 {
            race.tick(&PlayerInputs::single(held(false)));
        }
        let mut speed = 0.0;
        for frame in 0..edge + frames {
            race.tick(&PlayerInputs::single(held(frame >= edge)));
            let body = &race.core.ship().physics.body;
            speed = body
                .linear_velocity
                .dot(body.orientation * oag_core::math::Vec3::NEG_Z);
        }
        speed
    };
    let perfect = speed_after(12, 30);
    let stalled = speed_after(1, 30);
    let late = speed_after(32, 30);
    println!(
        "PS2 30 frames after first thrust: perfect {perfect:.2}, held {stalled:.2}, late {late:.2}"
    );
    // PSP: 43.3 / 27.0 / 32.2.
    assert!(
        perfect > stalled * 1.4,
        "perfect {perfect} against stalled {stalled}"
    );
    assert!(late > stalled, "late {late} against stalled {stalled}");
    assert!(
        perfect > late * 1.25,
        "perfect {perfect} against late {late}"
    );
}

/// The perfect start's own effect (`ExhaustFlare_OnPerfectStart`, `0x08904fd4`,
/// read, confidence 85): on the edge tick of a perfect-window launch the
/// player's flare is armed like a pad's and `TURBO` is queued, once; a
/// held-through (stall) or a late (normal) launch fires neither. Fails if the
/// trigger is dropped or fires on the wrong grade.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn only_a_perfect_start_fires_the_flare_and_turbo() {
    for (edge, perfect) in [(12, true), (1, false), (32, false)] {
        let Some(mut race) = start(TRACK) else { return };
        for _ in 0..COUNTDOWN_TICKS - 1 {
            race.tick(&PlayerInputs::single(held(false)));
        }
        race.core.sim.drain_cues();
        let mut turbos = Vec::new();
        let mut armed_on_edge = false;
        for frame in 0..60 {
            race.tick(&PlayerInputs::single(held(frame >= edge)));
            let turbo = race
                .core
                .sim
                .drain_cues()
                .iter()
                .any(|event| event.cue == oag_gameplay::cue::Cue::Turbo);
            if turbo {
                turbos.push(frame);
            }
            if frame == edge {
                armed_on_edge = race.exhaust().boost_timer() > 0.7;
            }
        }
        if perfect {
            assert_eq!(turbos, vec![edge], "TURBO on the perfect edge only");
            assert!(armed_on_edge, "the flare is armed on the perfect edge");
        } else {
            assert!(turbos.is_empty(), "edge {edge}: TURBO on {turbos:?}");
            assert!(!armed_on_edge, "edge {edge}: the flare was armed");
        }
    }
}

/// One launch in `mode` on `image`: the forward speed `ticks` after the release frame, the
/// `TURBO` cues raised, and whether the player's flare was armed by a perfect start. Thrust first
/// lands `edge` ticks after the release frame, or never.
fn launch_in(
    image: &std::path::Path,
    mode: oag_race::Mode,
    edge: Option<u64>,
    ticks: u64,
) -> (f32, usize, bool) {
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode,
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    for _ in 0..COUNTDOWN_TICKS - 1 {
        race.tick(&PlayerInputs::single(held(false)));
    }
    race.core.sim.drain_cues();
    let (mut turbos, mut plume) = (0, false);
    for frame in 0..ticks {
        race.tick(&PlayerInputs::single(held(
            edge.is_some_and(|e| frame >= e),
        )));
        turbos += race
            .core
            .sim
            .drain_cues()
            .iter()
            .filter(|c| c.cue == oag_gameplay::cue::Cue::Turbo)
            .count();
        plume |= race.exhaust().boost_timer() > 0.7;
    }
    let body = &race.core.ship().physics.body;
    let speed = body
        .linear_velocity
        .dot(body.orientation * oag_core::math::Vec3::NEG_Z);
    (speed, turbos, plume)
}

/// A Zone race has no start boost on any title: the original's Zone race manager calls the
/// shared racing update with its grade flag cleared (Pulse `Zone_UpdateRacing`, `0x0882f37c`,
/// `a1 = 0`; HD `SPZone_UpdateRacing`, `0x00076548`, `r5 = 0`), so the launch grader never runs.
/// A press inside the perfect window plays no `TURBO`, arms no plume and moves no speed, while
/// the same press on an ordinary race does all three. Fails if the grader runs in Zone again
/// (`Mode::grades_launch`) or stops running in a race that has it.
#[test]
#[ignore = "needs disc images in data/images/"]
fn a_zone_start_has_no_perfect_start_and_an_ordinary_race_does() {
    for (image, ordinary) in [
        ("data/images/pulse-psp-usa.chd", oag_race::Mode::TimeTrial),
        (
            "data/images/hdfury-ps3-eu-dec.iso",
            oag_race::Mode::SingleRace,
        ),
    ] {
        let Some(path) = oag_testdata::image(image) else {
            continue;
        };
        // Tick 42 is 30 ticks after a press at 12, the perfect window's middle.
        let (pressed, turbos, plume) = launch_in(&path, oag_race::Mode::Zone, Some(12), 42);
        let (coasting, coast_turbos, coast_plume) =
            launch_in(&path, oag_race::Mode::Zone, None, 42);
        println!(
            "{image} Zone: pressed {pressed:.3} ({turbos} TURBO, plume {plume}), coasting {coasting:.3}"
        );
        assert_eq!(turbos, 0, "{image}: a Zone press played TURBO");
        assert!(!plume, "{image}: a Zone press armed the plume");
        assert_eq!((coast_turbos, coast_plume), (0, false));
        assert!(
            (pressed - coasting).abs() <= coasting * 0.001,
            "{image}: a Zone press moved the speed: {pressed} against {coasting} coasting"
        );

        let (perfect, turbos, plume) = launch_in(&path, ordinary, Some(12), 42);
        let (late, late_turbos, _) = launch_in(&path, ordinary, Some(32), 62);
        println!(
            "{image} {ordinary:?}: perfect {perfect:.3} ({turbos} TURBO, plume {plume}), late {late:.3}"
        );
        assert_eq!(
            turbos, 1,
            "{image}: an ordinary perfect press plays TURBO once"
        );
        assert!(plume, "{image}: an ordinary perfect press arms the plume");
        assert_eq!(late_turbos, 0);
        assert!(
            perfect > late * 1.15,
            "{image}: perfect {perfect} against late {late}"
        );
    }
}
