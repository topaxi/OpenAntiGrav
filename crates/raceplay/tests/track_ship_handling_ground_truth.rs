//! The disc-less ship (`oag_raceplay::track_race::ship`) against a Pulse craft, through the same
//! race: four step inputs on a flat floor with no walls, each measured the same way for both
//! (`docs/formats/track-file.md`, "A race with no disc, in code"). The reference is read off
//! the disc at run time; nothing of it is written down here.

use oag_core::math::Vec3;
use oag_gameplay::input::{Button, Input};
use oag_gameplay::{Controller, InputSnapshot, PlayerInputs};
use oag_physics::Handling;
use oag_physics::collide::{Surface, TriangleSoup};
use oag_raceplay::{self as race, SimSetup, ViewSetup, track_race};

const IMAGE: &str = "data/images/pulse-psp-eu.chd";
const TICK: f32 = 1.0 / 60.0;

/// A Pulse craft's handling and its class's grounded-gravity scale, as a race loads them.
fn pulse_craft(team: &str, class: &str) -> Option<(Handling, f32)> {
    let image = oag_testdata::image(IMAGE)?;
    let loaded = race::load(&race::Options {
        no_effects: true,
        source: image.display().to_string(),
        class: class.to_string(),
        team: Some(team.to_string()),
        ..race::Options::default()
    })
    .expect("loading the race");
    Some((loaded.setup.handling, loaded.setup.class_gravity_scale))
}

/// The disc-less race on the fixture oval with its collision swapped for one flat floor, so
/// nothing but the handling turns or slows the craft.
fn flat_race(handling: Handling, gravity_scale: f32) -> race::Race {
    let mut floor = oag_physics::CollisionWorld::new();
    floor.push(TriangleSoup::new(
        vec![
            [-20000.0, 0.0, -20000.0],
            [-20000.0, 0.0, 20000.0],
            [20000.0, 0.0, 0.0],
        ],
        vec![[0, 1, 2]],
        Vec::new(),
        Surface::Floor,
        0,
    ));
    let base = track_race::setup(oag_trackfile::fixture::oval(), handling, 7);
    // The floor runs far past the oval: no trigger may judge the craft lost out there.
    let t = base.reset_triggers;
    let reset_triggers = oag_race::recovery::ResetTriggers {
        reset_zone: t.reset_zone.enabled(false),
        airborne: t.airborne.enabled(false),
        distance: t.distance.enabled(false),
        cage: t.cage.enabled(false),
        beneath: t.beneath.enabled(false),
        stalled: t.stalled.enabled(false),
        ..t
    };
    let setup = SimSetup {
        collision: floor,
        class_gravity_scale: gravity_scale,
        reset_triggers,
        ..base
    };
    let mut race = track_race::start(setup, ViewSetup::headless(), 1);
    race.core.sim.set_autopilot(false);
    race.core.sim.world.controllers[0] = Controller::Local;
    race
}

#[derive(Clone, Copy, Default)]
struct Pad {
    thrust: bool,
    steer: f32,
    airbrake_left: f32,
}

#[derive(Clone, Copy, Debug)]
struct Sample {
    speed: f32,
    /// rad/s about the craft's up, positive to the left.
    yaw_rate: f32,
    /// Velocity along the craft's right.
    lateral: f32,
    /// Degrees between the velocity and the nose.
    drift: f32,
}

struct Driver {
    race: race::Race,
    held: Input,
    forward: Vec3,
}

impl Driver {
    fn new(handling: Handling, gravity_scale: f32) -> Self {
        let mut race = flat_race(handling, gravity_scale);
        let mut held = Input::new();
        for _ in 0..oag_race::COUNTDOWN_TICKS {
            held.begin_frame(0);
            race.tick(&PlayerInputs::none());
            race.core.sim.drain_cues();
            race.core.sim.drain_mod_sounds();
        }
        let forward = race.core.sim.world.ships[0].physics.body.forward();
        Self {
            race,
            held,
            forward,
        }
    }

    fn set_speed(&mut self, speed: f32) {
        let body = &mut self.race.core.sim.world.ships[0].physics.body;
        let f = body.forward();
        body.linear_velocity = Vec3::new(f.x, 0.0, f.z).normalize() * speed;
    }

    fn tick(&mut self, pad: Pad) -> Sample {
        self.held
            .begin_frame(if pad.thrust { Button::Cross.bit() } else { 0 });
        let before = self.race.core.sim.world.ships[0].physics.body;
        let mut inputs = PlayerInputs::none();
        inputs.set(
            0,
            InputSnapshot {
                buttons: self.held,
                stick_x: pad.steer,
                airbrake_left: pad.airbrake_left,
                ..InputSnapshot::default()
            },
        );
        self.race.tick(&inputs);
        self.race.core.sim.drain_cues();
        self.race.core.sim.drain_mod_sounds();
        let ship = &self.race.core.sim.world.ships[0].physics;
        let body = &ship.body;
        let step = (body.position - before.position).length();
        let bound = 2.0
            * TICK
            * before
                .linear_velocity
                .length()
                .max(body.linear_velocity.length());
        assert!(
            step <= bound.max(1.0),
            "the craft jumped {step} units in a tick: a reset, not the handling"
        );
        assert_eq!(ship.craft_state, oag_physics::CraftState::Racing);
        let forward = body.forward();
        let yaw_rate = Vec3::cross(self.forward, forward).dot(body.up()) / TICK;
        self.forward = forward;
        let v = body.linear_velocity;
        let flat = Vec3::new(v.x, 0.0, v.z);
        let nose = Vec3::new(forward.x, 0.0, forward.z).normalize();
        let drift = if flat.length() > 1.0 {
            (flat.normalize().dot(nose))
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees()
        } else {
            0.0
        };
        Sample {
            speed: flat.length(),
            yaw_rate,
            lateral: v.dot(body.right()),
            drift,
        }
    }
}

/// The four measures, one number each.
#[derive(Clone, Copy, Debug)]
struct Measures {
    /// Full lock from cruise: seconds to 90 % of the settled yaw rate.
    yaw_rise: f32,
    /// The settled yaw rate at full lock, rad/s.
    yaw_rate: f32,
    /// The lateral slip once that turn has settled, units/s.
    turn_slip: f32,
    /// Lock released after the turn settles: seconds until the slip, in its own direction,
    /// has fallen to 1/e of what it was.
    slip_decay: f32,
    /// Left airbrake held from cruise for one second: the largest drift angle, degrees.
    drift: f32,
    /// Speed that second costs against the same second without the airbrake, as a fraction
    /// of cruise.
    airbrake_loss: f32,
    /// Left airbrake and full left lock together from cruise for one second: the yaw rate
    /// at its end, rad/s.
    carve_yaw: f32,
    /// Speed that second costs against the same second without either, as a fraction of
    /// cruise.
    carve_loss: f32,
    /// Thrust held from rest: the speed it settles at.
    top_speed: f32,
    /// Seconds from rest to 63 % of that speed.
    thrust_rise: f32,
}

/// Ticks of held thrust from rest that settle every craft at cruise.
const SETTLE: usize = 1200;

fn thrust() -> Pad {
    Pad {
        thrust: true,
        ..Pad::default()
    }
}

/// A craft held at thrust from rest until it cruises, and the samples of that run.
fn cruising(handling: Handling, gravity_scale: f32) -> (Driver, Vec<Sample>) {
    let mut d = Driver::new(handling, gravity_scale);
    let run = (0..SETTLE).map(|_| d.tick(thrust())).collect();
    (d, run)
}

fn measure(handling: Handling, gravity_scale: f32) -> Measures {
    let (_, run) = cruising(handling, gravity_scale);
    let top_speed = run[SETTLE - 300..].iter().map(|s| s.speed).sum::<f32>() / 300.0;
    let thrust_rise = run
        .iter()
        .position(|s| s.speed >= (1.0 - 1.0 / std::f32::consts::E) * top_speed)
        .map_or(f32::NAN, |i| (i + 1) as f32 * TICK);

    let (mut d, _) = cruising(handling, gravity_scale);
    let turn: Vec<Sample> = (0..180)
        .map(|_| {
            d.tick(Pad {
                steer: 1.0,
                ..thrust()
            })
        })
        .collect();
    let yaw_rate = turn[120..].iter().map(|s| s.yaw_rate).sum::<f32>() / 60.0;
    let yaw_rise = turn
        .iter()
        .position(|s| s.yaw_rate.abs() >= 0.9 * yaw_rate.abs())
        .map_or(f32::NAN, |i| (i + 1) as f32 * TICK);
    let turn_slip = turn[120..].iter().map(|s| s.lateral).sum::<f32>() / 60.0;
    let release: Vec<Sample> = (0..240).map(|_| d.tick(thrust())).collect();
    let slip_decay = release
        .iter()
        .position(|s| s.lateral * turn_slip.signum() <= turn_slip.abs() / std::f32::consts::E)
        .map_or(f32::NAN, |i| (i + 1) as f32 * TICK);

    let (mut braked, _) = cruising(handling, gravity_scale);
    let (mut control, _) = cruising(handling, gravity_scale);
    let brake: Vec<Sample> = (0..60)
        .map(|_| {
            braked.tick(Pad {
                airbrake_left: 1.0,
                ..thrust()
            })
        })
        .collect();
    let free: Vec<Sample> = (0..60).map(|_| control.tick(thrust())).collect();
    let drift = brake.iter().map(|s| s.drift).fold(0.0, f32::max);
    let (mut carving, _) = cruising(handling, gravity_scale);
    let carve: Vec<Sample> = (0..60)
        .map(|_| {
            carving.tick(Pad {
                steer: -1.0,
                airbrake_left: 1.0,
                ..thrust()
            })
        })
        .collect();
    let carve_yaw = carve[59].yaw_rate;
    let carve_loss = (free[59].speed - carve[59].speed) / top_speed;
    let airbrake_loss = (free[59].speed - brake[59].speed) / top_speed;

    if std::env::var_os("OAG_SWEEP_TRACE").is_some() {
        for (i, s) in turn.iter().chain(&release).enumerate().step_by(6) {
            println!("  steer t={:.2} {s:?}", i as f32 * TICK);
        }
        for (i, s) in brake.iter().enumerate().step_by(6) {
            println!("  brake t={:.2} {s:?}", i as f32 * TICK);
        }
        for (i, s) in run.iter().enumerate().step_by(60) {
            println!("  thrust t={:.2} {s:?}", i as f32 * TICK);
        }
    }
    Measures {
        yaw_rise,
        yaw_rate,
        turn_slip,
        slip_decay,
        drift,
        airbrake_loss,
        carve_yaw,
        carve_loss,
        top_speed,
        thrust_rise,
    }
}

/// `OAG_FIT=field=value,...` over the disc-less ship, for the scratch sweep.
fn fitted() -> Handling {
    let mut h = track_race::ship();
    let Ok(spec) = std::env::var("OAG_FIT") else {
        return h;
    };
    for pair in spec.split(',').filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once('=').expect("field=value");
        let v: f32 = v.parse().expect("a number");
        let slot = match k {
            "grip_ground" => &mut h.antigrav.grip_ground,
            "grip_air" => &mut h.antigrav.grip_air,
            "turn_amount" => &mut h.turning.amount,
            "turn_gain" => &mut h.turning.gain,
            "turn_falloff" => &mut h.turning.falloff,
            "ab_amount" => &mut h.airbrake.amount,
            "ab_drag" => &mut h.airbrake.drag,
            "ab_turn" => &mut h.airbrake.turn,
            "ab_gain" => &mut h.airbrake.gain,
            "ab_falloff" => &mut h.airbrake.falloff,
            "ab_slidegrip" => &mut h.airbrake.slidegrip,
            "ab_sideshift" => &mut h.airbrake.sideshift,
            "accelcap" => &mut h.engine.accelcap,
            "engine_amount" => &mut h.engine.amount,
            "engine_gain" => &mut h.engine.gain,
            "engine_falloff" => &mut h.engine.falloff,
            other => panic!("no field {other}"),
        };
        *slot = v;
    }
    h
}

/// The mid-weight Pulse craft: every team's `mass` is 1, so "mid-weight" is the median of the
/// teams' full-lock yaw rates in the class whose cruise is nearest the disc-less ship's.
const REFERENCE: (&str, &str) = ("Qirex", "FLASH");

/// How far each of the disc-less ship's measures may sit from the reference craft's.
const TOLERANCE: f32 = 0.10;

#[test]
#[ignore = "needs the Pulse PSP EU image under data/images/"]
fn the_disc_less_ship_responds_to_four_step_inputs_as_a_mid_weight_pulse_craft_does() {
    let Some((handling, scale)) = pulse_craft(REFERENCE.0, REFERENCE.1) else {
        return;
    };
    let pulse = measure(handling, scale);
    let site = measure(track_race::ship(), 1.0);
    let pairs = [
        (
            "full lock: seconds to 90 % yaw rate",
            site.yaw_rise,
            pulse.yaw_rise,
        ),
        ("full lock: settled yaw rate", site.yaw_rate, pulse.yaw_rate),
        ("full lock: settled slip", site.turn_slip, pulse.turn_slip),
        (
            "lock released: slip decay to 1/e",
            site.slip_decay,
            pulse.slip_decay,
        ),
        ("airbrake: largest drift angle", site.drift, pulse.drift),
        (
            "airbrake: speed lost in a second",
            site.airbrake_loss,
            pulse.airbrake_loss,
        ),
        (
            "airbrake into the turn: yaw rate",
            site.carve_yaw,
            pulse.carve_yaw,
        ),
        (
            "airbrake into the turn: speed lost",
            site.carve_loss,
            pulse.carve_loss,
        ),
        ("thrust: settled speed", site.top_speed, pulse.top_speed),
        (
            "thrust: seconds to 63 %",
            site.thrust_rise,
            pulse.thrust_rise,
        ),
    ];
    let misses: Vec<String> = pairs
        .iter()
        .filter(|(_, ours, theirs)| ((ours - theirs) / theirs).abs() > TOLERANCE)
        .map(|(name, ours, theirs)| format!("{name}: ours {ours}, {} {theirs}", REFERENCE.0))
        .collect();
    for (name, ours, theirs) in pairs {
        println!("{name:40} ours {ours:9.4}  {} {theirs:9.4}", REFERENCE.0);
    }
    assert!(misses.is_empty(), "{misses:#?}");
}

#[test]
#[ignore = "scratch sweep: prints the four measures for the disc-less ship and Pulse's craft"]
fn sweep_handling_measures() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    println!("site {:?}", measure(fitted(), 1.0));
    if std::env::var_os("OAG_SWEEP_SITE_ONLY").is_some() {
        return;
    }
    for class in std::env::var("OAG_SWEEP_CLASSES")
        .unwrap_or_else(|_| "VENOM,FLASH,RAPIER,PHANTOM".into())
        .split(',')
    {
        for team in oag_pulse::race::TEAMS {
            let Some((handling, scale)) = pulse_craft(team, class) else {
                return;
            };
            println!("{team} {class} g{scale} {:?}", measure(handling, scale));
            if std::env::var_os("OAG_SWEEP_HANDLING").is_some() {
                println!("{handling:#?}");
            }
        }
    }
}
