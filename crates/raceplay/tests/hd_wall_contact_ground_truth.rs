//! Wipeout HD's wall contact against the original's, one step at a time and one minute at a time
//! (`docs/ghidra/functions/ps3-hdfury-eu/wall-response.md`, "The contact against the original").
//!
//! The captures are `scripts/rpcs3-hd-wall-contacts.py` runs on RPCS3: Racebox Time Trial,
//! Talon's Junction, Venom, Feisar's concept craft, throttle held, the stick swung on the game's
//! own clock. Nothing here is flown by an autopilot.
//!
//! A capture of your own is walked by `walk_a_capture`: `scripts/rpcs3-hd-wall-contacts.py
//! --flatten <capture>` writes the rows it reads, `OAG_HD_WALL=<file>` names them.

use oag_core::buttons::{Button, Input};
use oag_core::math::{Mat3, Quat, Vec3};
use oag_gameplay::cue::Cue;
use oag_gameplay::{InputSnapshot, PlayerInputs};
use oag_physics::pilot_assist::Level;
use oag_physics::{Evaluated, ShipControls, ShipState};
use oag_raceplay as race;
use oag_raceplay::Race;

const IMAGE: &str = "data/images/hdfury-ps3-eu-dec.iso";

/// The captured race: a time trial draws no opponents and no weapons.
fn started() -> Option<Race> {
    let image = oag_testdata::image(IMAGE)?;
    let loaded = race::load_sim(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::TimeTrial,
        weapons_override: Some(false),
        track: Some(oag_hd::race::DEFAULT_TRACK.to_string()),
        team: Some("Feisar_c1".to_string()),
        ..race::Options::default()
    })
    .expect("loading the race");
    Some(Race::start(
        loaded.setup,
        race::ViewSetup::headless(),
        loaded.modules,
    ))
}

/// A body as the original stores it: `rate` is `-R^T omega` on the rows `up x forward`, `up`,
/// `forward` (`body+0x1a0`, `+0x1d0`..`+0x1f0`).
struct Pose {
    position: Vec3,
    velocity: Vec3,
    rate: Vec3,
    up: Vec3,
    forward: Vec3,
}

impl Pose {
    fn omega(&self) -> Vec3 {
        let side = self.up.cross(self.forward);
        -(side * self.rate.x + self.up * self.rate.y + self.forward * self.rate.z)
    }

    fn seat(&self, body: &mut oag_physics::Body) {
        let up = self.up.normalize();
        let back = (-self.forward - up * (-self.forward).dot(up)).normalize();
        body.position = self.position;
        body.orientation = Quat::from_mat3(&Mat3::from_cols(up.cross(back), up, back)).normalize();
        body.linear_velocity = self.velocity;
        body.angular_velocity = self.omega();
    }
}

/// Steps one captured frame of the race once.
struct Walk {
    race: Race,
    template: ShipState,
}

impl Walk {
    fn new() -> Option<Self> {
        let mut race = started()?;
        race.tick_sim_only(&PlayerInputs::none());
        let mut template = race.core.sim.world.ships[0].physics;
        // The capture is 9 s past GO: neither the grid's hover clamp nor its missing bank-to-yaw.
        template.hover_cap = None;
        template.on_grid = false;
        Some(Self { race, template })
    }

    fn step(
        &self,
        pose: &Pose,
        queued: Vec3,
        grounded: bool,
        controls: &ShipControls,
        dt: f32,
    ) -> (ShipState, Evaluated) {
        let mut state = self.template;
        pose.seat(&mut state.body);
        // `body+0x180` is stored negated, as the rate is.
        state.wall_torque = -queued;
        state.grounded = f32::from(u8::from(grounded));
        state.grounded_prev = state.grounded;
        state.thrust = controls.thrust * 100.0;
        let sim = &self.race.core.sim;
        let evaluated = oag_physics::step(
            &mut state,
            controls,
            &sim.world.ships[0].handling,
            &sim.step_environment(),
            sim.collision(),
            dt,
        );
        (state, evaluated)
    }
}

fn v3(row: &[f32], at: usize) -> Vec3 {
    Vec3::new(row[at], row[at + 1], row[at + 2])
}

/// Captured steps of the centred-stick run with Pilot Assist off, the throttle held:
/// `dt`, then the body before the step (queued torque `+0x180`, velocity, rate, up, forward,
/// position) and after it (velocity, rate, position), then the step's largest impulse
/// (`ship+0x690c`, `0` where the original made no contact).
const STEPS: [[f32; 29]; 10] = [
    [
        0.016_638_713,
        0.0,
        0.0,
        0.0,
        116.110_17,
        6.857_287_4,
        -1.711_705_9,
        0.028_867_945,
        0.047_504_548,
        -0.186_527_24,
        -0.055_963_993,
        0.988_798_26,
        0.138_369_32,
        0.998_264_25,
        0.057_960_846,
        -0.010_441_088,
        201.470_43,
        -43.463_326,
        -202.568_73,
        112.040_46,
        5.750_138_3,
        3.950_957_5,
        -0.011_136_304,
        0.128_472_69,
        -0.143_806_96,
        203.398_42,
        -43.367_23,
        -202.485_93,
        7.120_474,
    ],
    [
        0.016_667_05,
        -1.580_504_8,
        27.703_09,
        3.964_758_4,
        112.040_46,
        5.750_138_3,
        3.950_957_5,
        -0.011_136_304,
        0.128_472_69,
        -0.143_806_96,
        -0.056_386_273,
        0.988_338_65,
        0.141_447_19,
        0.998_251_6,
        0.058_324_62,
        -0.009_592_202,
        203.398_42,
        -43.367_23,
        -202.485_93,
        108.305_6,
        5.438_693_5,
        4.658_154_5,
        -0.040_076_12,
        0.139_682_1,
        -0.134_246_59,
        205.265_15,
        -43.274_05,
        -202.404_33,
        4.261_075_5,
    ],
    [
        0.016_702_7,
        -0.095_513_314,
        2.641_173_6,
        0.461_823_8,
        67.452_965,
        3.218_919_3,
        5.620_268_3,
        0.001_914_125_4,
        0.024_395_503,
        -0.076_324_9,
        -0.035_600_156,
        0.984_430_2,
        0.172_133_06,
        0.999_365_1,
        0.034_823_7,
        0.007_529_377,
        229.691_39,
        -42.105_19,
        -200.819_81,
        65.931_69,
        3.097_905_9,
        5.847_141_3,
        0.010_641_099,
        0.028_092_982,
        -0.072_678_84,
        230.817_41,
        -42.052_96,
        -200.718_4,
        2.635_755_3,
    ],
    [
        0.016_629_463,
        -0.135_940_45,
        2.437_743,
        0.510_398_1,
        40.801_414,
        1.513_591_9,
        5.708_420_3,
        0.014_869_54,
        0.070_861_27,
        -0.046_874_683,
        -0.054_500_245,
        0.977_322,
        0.204_625_04,
        0.998_195_35,
        0.048_151_568,
        0.035_881_765,
        257.968_32,
        -40.915_25,
        -197.526_86,
        40.394_062,
        1.423_544_9,
        5.956_69,
        0.016_802_944,
        0.075_558_97,
        -0.044_903_394,
        258.646_33,
        -40.890_858,
        -197.428_62,
        1.786_783_3,
    ],
    [
        0.016_646_938,
        0.0,
        0.0,
        0.0,
        -29.405_783,
        1.031_020_2,
        40.528_3,
        0.151_222_3,
        0.279_596_57,
        -0.034_912_206,
        -0.391_923_2,
        0.876_137_2,
        -0.280_677_38,
        -0.518_936_93,
        0.041_388_173,
        0.853_809_95,
        586.123_84,
        5.053_308_5,
        190.051_01,
        -30.751_35,
        -0.241_793_27,
        38.388_634,
        0.127_653_08,
        0.316_048_47,
        -0.015_695_913,
        585.626_83,
        5.064_778,
        190.719_28,
        3.833_820_6,
    ],
    [
        0.016_697_5,
        0.0,
        0.0,
        0.0,
        -52.903_68,
        -4.788_866_5,
        24.514_95,
        0.105_348_684,
        0.208_333_33,
        0.130_228_27,
        -0.238_037_5,
        0.924_607_4,
        -0.297_387_6,
        -0.868_556_86,
        -0.065_610_75,
        0.491_227_27,
        500.377_14,
        -1.214_742_9,
        254.837_98,
        -52.404_938,
        -5.137_498_4,
        22.754_763,
        0.097_355_1,
        0.218_375_37,
        0.137_167_5,
        499.492_77,
        -1.295_765_3,
        255.244_69,
        3.043_660_6,
    ],
    [
        0.016_685_85,
        0.0,
        0.0,
        0.0,
        -52.811_14,
        -4.217_859_7,
        20.442_404,
        0.098_416_04,
        0.200_885_65,
        0.117_289_856,
        -0.202_886_28,
        0.937_690_73,
        -0.282_087_36,
        -0.895_885_35,
        -0.061_471_2,
        0.440_012_2,
        487.201_26,
        -2.411_687_9,
        260.270_87,
        -52.265_812,
        -4.508_092,
        18.753_025,
        0.092_328_124,
        0.212_602_45,
        0.128_034_79,
        486.316_16,
        -2.486_673,
        260.599_43,
        3.001_516,
    ],
    [
        0.016_643_476,
        -0.248_874_86,
        1.521_791_5,
        0.204_976_59,
        22.837_698,
        1.805_372,
        15.469_065,
        -0.011_731_53,
        0.033_642_247,
        0.034_121_484,
        -0.159_989_31,
        0.978_284_36,
        0.131_769_3,
        0.872_637_7,
        0.077_770_82,
        0.482_136_07,
        404.094_5,
        -29.981_928,
        -134.085_7,
        23.892_977,
        1.952_957_3,
        15.710_187,
        -0.001_305_995_4,
        0.034_744_695,
        0.032_791_797,
        404.474_6,
        -29.951_88,
        -133.828_23,
        0.0,
    ],
    [
        0.016_678_737,
        -0.163_818_09,
        1.665_021,
        0.182_713_72,
        25.883_654,
        0.513_161,
        18.495_808,
        -0.083_468_445,
        0.024_083_69,
        0.038_716_54,
        -0.097_336_5,
        0.989_312_65,
        0.108_563_8,
        0.859_477_5,
        0.028_555_421,
        0.510_375_4,
        437.556_73,
        -27.855_322,
        -110.793_495,
        27.005_836,
        0.554_238_26,
        18.766_706,
        -0.068_790_39,
        0.025_292_726,
        0.037_301_74,
        437.988_43,
        -27.846_764,
        -110.485_01,
        0.0,
    ],
    [
        0.016_635_574,
        -2.642_011_2,
        6.929_366_6,
        -0.241_114_77,
        3.722_205_9,
        2.670_826,
        27.239_22,
        0.040_389_847,
        0.202_619_25,
        -0.014_838_075,
        -0.356_072_37,
        0.933_893_14,
        -0.032_495_815,
        0.301_284_67,
        0.147_652_1,
        0.942_033_1,
        617.785_5,
        -0.014_792_407,
        94.908_49,
        4.551_21,
        3.060_699,
        28.015_423,
        0.057_492_94,
        0.197_073_4,
        -0.019_736_359,
        617.847_5,
        0.029_638_316,
        95.361_63,
        0.0,
    ],
];

/// One step of ours from each captured pose lands where the original's own step did, through the
/// wall's impulse, its push-out and the rate the hit leaves.
///
/// The last rows are near misses: poses from which three sub-steps of `dt / 3` reach the wall and
/// one Euler step does not.
#[test]
#[ignore = "needs the HD/Fury disc image"]
fn one_step_into_a_wall_lands_where_the_originals_does() {
    let Some(walk) = Walk::new() else {
        return;
    };
    let controls = ShipControls {
        thrust: 1.0,
        ..ShipControls::default()
    };
    for (index, row) in STEPS.iter().enumerate() {
        let before = Pose {
            velocity: v3(row, 4),
            rate: v3(row, 7),
            up: v3(row, 10),
            forward: v3(row, 13),
            position: v3(row, 16),
        };
        let (state, evaluated) = walk.step(&before, v3(row, 1), true, &controls, row[0]);
        let impulse = evaluated.wall.impulse_largest;
        let velocity = state.body.linear_velocity - v3(row, 19);
        let position = state.body.position - v3(row, 25);
        let after = Pose {
            rate: v3(row, 22),
            ..before
        };
        let omega = state.body.angular_velocity - after.omega();
        println!(
            "{index}: impulse {impulse:.4} against {:.4}, off by {:.4} units/s, {:.5} units, {:.5} rad/s",
            row[28],
            velocity.length(),
            position.length(),
            omega.length()
        );
        assert_eq!(evaluated.wall.contacts > 0, row[28] > 0.0, "row {index}");
        assert!((impulse - row[28]).abs() < 0.02, "row {index}: {impulse}");
        assert!(velocity.length() < 0.02, "row {index}: {velocity:?}");
        assert!(position.length() < 0.001, "row {index}: {position:?}");
        assert!(omega.length() < 0.02, "row {index}: {omega:?}");
    }
}

/// A minute's wall contact of the player's craft.
#[derive(Debug)]
struct Minute {
    /// Steps with a wall contact.
    steps: usize,
    /// Unbroken runs of them.
    episodes: usize,
    longest: usize,
    median: usize,
    /// `.GRIND` and `.COLLISIONS` starts.
    grinds: usize,
    hits: usize,
    /// The mean speed, units/s.
    speed: f32,
}

/// Flies a minute from the captures' own start pose: the throttle held, the stick swung as
/// `amplitude * sin` with a 2.5 s period.
fn fly_a_minute(level: Level, amplitude: f32) -> Option<Minute> {
    const TICKS: usize = 3600;
    let mut race = started()?;
    race.core.sim.set_pilot_assist(level);
    for _ in 0..(oag_race::COUNTDOWN_TICKS + 540) {
        race.tick_sim_only(&PlayerInputs::none());
    }
    Pose {
        position: Vec3::new(16.616_2, -50.031_26, -196.315_84),
        velocity: Vec3::ZERO,
        rate: Vec3::ZERO,
        up: Vec3::new(-0.006_125, 0.999_842_2, -0.016_676_7),
        forward: Vec3::new(0.999_264_1, 0.005_488_3, -0.037_962_2),
    }
    .seat(&mut race.core.sim.world.ships[0].physics.body);
    race.core.sim.drain_cues();

    let mut touching = Vec::with_capacity(TICKS);
    let mut speed = 0.0;
    let (mut grinds, mut hits) = (0, 0);
    let mut seen = race.core.sim.wall_contact_ticks_of(0);
    for tick in 0..TICKS {
        let mut buttons = Input::new();
        buttons.begin_frame(Button::Cross.bit());
        let phase = tick as f32 / 150.0 * std::f32::consts::TAU;
        race.tick(&PlayerInputs::single(InputSnapshot {
            buttons,
            stick_x: amplitude * phase.sin(),
            ..InputSnapshot::EMPTY
        }));
        let sim = &mut race.core.sim;
        for event in sim.drain_cues() {
            match event.cue {
                Cue::Grind => grinds += 1,
                Cue::Collision => hits += 1,
                _ => {}
            }
        }
        let now = sim.wall_contact_ticks_of(0);
        touching.push(now > seen);
        seen = now;
        speed += sim.world.ships[0].physics.body.linear_velocity.length();
    }
    let mut lengths: Vec<usize> = touching
        .chunk_by(|a, b| a == b)
        .filter(|run| run[0])
        .map(<[bool]>::len)
        .collect();
    lengths.sort_unstable();
    Some(Minute {
        steps: lengths.iter().sum(),
        episodes: lengths.len(),
        longest: lengths.last().copied().unwrap_or(0),
        median: lengths.get(lengths.len() / 2).copied().unwrap_or(0),
        grinds,
        hits,
        speed: speed / TICKS as f32,
    })
}

/// Pilot Assist on, as the captured profile has it, the stick swung to its stops: the original
/// touches a wall 7 or 8 steps of the minute in 5 or 6 episodes of at most 2, starts 5 grinds and
/// 2 or 3 hits, and averages 111 units/s.
#[test]
#[ignore = "needs the HD/Fury disc image"]
fn a_weaving_minute_with_pilot_assist_barely_touches_a_wall() {
    let Some(minute) = fly_a_minute(Level::Extreme, 1.0) else {
        return;
    };
    println!("{minute:?}");
    assert!((1..=16).contains(&minute.steps), "{minute:?}");
    assert!((1..=10).contains(&minute.episodes), "{minute:?}");
    assert!(minute.longest <= 6, "{minute:?}");
    assert!(minute.grinds <= 12, "{minute:?}");
    assert!(minute.hits <= 6, "{minute:?}");
    assert!((105.0..118.0).contains(&minute.speed), "{minute:?}");
}

/// Pilot Assist off, the same stick: the original's two runs touch a wall 652 and 708 steps in
/// 430 and 444 episodes, the longest 27 and 46, start 473 and 513 grinds and 37 and 27 hits, and
/// average 64 and 62 units/s.
#[test]
#[ignore = "needs the HD/Fury disc image"]
fn a_weaving_minute_without_it_scrapes_as_the_original_does() {
    let Some(minute) = fly_a_minute(Level::Off, 1.0) else {
        return;
    };
    println!("{minute:?}");
    assert!((500..=850).contains(&minute.steps), "{minute:?}");
    assert!((340..=520).contains(&minute.episodes), "{minute:?}");
    assert!(minute.longest <= 60, "{minute:?}");
    assert_eq!(minute.median, 1, "{minute:?}");
    assert!((380..=620).contains(&minute.grinds), "{minute:?}");
    assert!((15..=60).contains(&minute.hits), "{minute:?}");
    assert!((55.0..70.0).contains(&minute.speed), "{minute:?}");
}

/// Pilot Assist off, the stick centred: the craft leans on the wall and hops along it. The
/// original touches 2,762 steps in 326 episodes, the longest 575 and the median 1, starts 1,500
/// grinds and averages 42 units/s. A craft that sinks into the wall and stays there makes a
/// handful of long ones instead.
#[test]
#[ignore = "needs the HD/Fury disc image"]
fn a_centred_minute_without_it_hops_along_the_wall_as_the_original_does() {
    let Some(minute) = fly_a_minute(Level::Off, 0.0) else {
        return;
    };
    println!("{minute:?}");
    assert!((2200..=3000).contains(&minute.steps), "{minute:?}");
    assert!((250..=450).contains(&minute.episodes), "{minute:?}");
    assert_eq!(minute.median, 1, "{minute:?}");
    assert!((1200..=1800).contains(&minute.grinds), "{minute:?}");
    assert!((38.0..50.0).contains(&minute.speed), "{minute:?}");
}

/// Prints one step of ours against each step of a capture, and a tally at the end.
#[test]
#[ignore = "a printing walk: set OAG_HD_WALL to a flattened capture"]
fn walk_a_capture() {
    let Some(path) = std::env::var_os("OAG_HD_WALL") else {
        return;
    };
    let Some(walk) = Walk::new() else {
        return;
    };
    let rows: Vec<Vec<f32>> = std::fs::read_to_string(path)
        .expect("reading the capture")
        .lines()
        .map(|line| {
            line.split(' ')
                .map(|v| v.parse().expect("a number"))
                .collect()
        })
        .collect();
    let (mut stepped, mut same) = (0, 0);
    for (index, pair) in rows.windows(2).enumerate() {
        let (from, to) = (&pair[0], &pair[1]);
        let dt = to[1];
        // A frame the poll missed is two steps of the original.
        if (to[0] - from[0] - dt).abs() > 1e-3 {
            continue;
        }
        let before = Pose {
            velocity: v3(from, 10),
            rate: v3(from, 13),
            up: v3(from, 19),
            forward: v3(from, 22),
            position: v3(from, 25),
        };
        let controls = ShipControls {
            steer_x: to[2] / 100.0,
            thrust: to[30] / 100.0,
            airbrake_left: to[4] / 100.0,
            airbrake_right: to[5] / 100.0,
            steer_y: to[6] / 100.0,
            ..ShipControls::default()
        };
        let grounded = from[29] as u32 & 1 != 0;
        let (state, evaluated) = walk.step(&before, v3(from, 7), grounded, &controls, dt);
        let (theirs, ours) = (to[31] as u32, evaluated.wall.contacts);
        stepped += 1;
        same += u32::from(theirs == ours);
        println!(
            "{index}: speed {:.1} contacts {theirs}/{ours} impulse {:.3}/{:.3} velocity {:.4} position {:.5}",
            before.velocity.length(),
            to[28],
            evaluated.wall.impulse_largest,
            (state.body.linear_velocity - v3(to, 10)).length(),
            (state.body.position - v3(to, 25)).length(),
        );
    }
    println!("{stepped} steps, the same number of contacts on {same}");
}
