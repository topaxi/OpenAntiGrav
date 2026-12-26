//! A scratch sweep: `oag_physics::step` against a step-by-step capture of the Omega Collection's
//! craft, read out of the original's memory while it ran (`docs/physics/omega-handling-ground-truth.md`,
//! "Method", has the columns and the law behind each).
//!
//! Two passes over the same rows. The **walk** seeds the body from every row and steps once with
//! the next row's own step length and controls, so each residual is one law's miss and nothing
//! accumulates. The **open loop** seeds the first row of each segment and flies the rest on the
//! recorded controls alone, which is what a player feels: speed, heading and height against the
//! original's at the same game time.
//!
//! The original takes one or two equal steps a frame, so a row is a frame and carries its count.
//!
//! Prints only. `#[ignore]`d, and returns early unless `OAG_SWEEP` is set:
//!
//! ```text
//! OAG_SWEEP=1 OAG_OMEGA_CSV=<capture.csv> \
//!     cargo nextest run -p oag-raceplay omega_pose_walk --run-ignored all --no-capture
//! ```
//!
//! `OAG_OMEGA_CLASS`, `OAG_OMEGA_TEAM` and `OAG_OMEGA_TRACK` name what the capture flew;
//! `OAG_OMEGA_OPEN=1` runs the open loop, `OAG_OMEGA_NUDGE=<units/s>` seeds each of its segments a hair off,
//! `OAG_OMEGA_RACE=<ticks>` flies our own race
//! instead, idle for that many ticks and then on the throttle, `OAG_OMEGA_EVERY=<n>` prints every nth row,
//! `OAG_OMEGA_LAWS=inherited` flies what Omega's craft flew before its own laws were read.

use oag_core::math::{Mat3, Quat, Vec3};
use oag_physics::maglock::TrackSample;
use oag_physics::{Environment, ShipControls, ShipState, step};

fn env_or(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_string())
}

struct Rows {
    header: Vec<String>,
    rows: Vec<Vec<f32>>,
}

impl Rows {
    fn read(path: &str) -> Self {
        let text = std::fs::read_to_string(path).expect("reading the capture");
        let mut lines = text.lines();
        let header = lines.next().expect("header").split(',');
        Self {
            header: header.map(str::to_string).collect(),
            rows: lines
                .map(|l| {
                    l.split(',')
                        .map(|v| v.parse().unwrap_or(f32::NAN))
                        .collect()
                })
                .collect(),
        }
    }

    fn get(&self, row: usize, name: &str) -> f32 {
        let at = self.header.iter().position(|h| h == name).expect(name);
        self.rows[row][at]
    }

    fn vec(&self, row: usize, name: &str) -> Vec3 {
        let part = |axis: &str| self.get(row, &format!("{name}{axis}"));
        Vec3::new(part("x"), part("y"), part("z"))
    }

    fn orientation(&self, row: usize) -> Quat {
        let up = self.vec(row, "u").normalize();
        let back = -self.vec(row, "f");
        let z = (back - up * back.dot(up)).normalize();
        Quat::from_mat3(&Mat3::from_cols(up.cross(z), up, z)).normalize()
    }

    /// The world angular velocity: `body+0x1b0` is the negated body-local rate.
    fn omega(&self, row: usize) -> Vec3 {
        let w = self.vec(row, "w");
        -(self.vec(row, "l") * w.x + self.vec(row, "u") * w.y + self.vec(row, "f") * w.z)
    }

    /// `OAG_OMEGA_NUDGE`: a hair on the seeded velocity, to see how far a run is from its own twin.
    fn nudge(state: &mut ShipState) {
        let by: f32 = env_or("OAG_OMEGA_NUDGE", "0").parse().expect("a number");
        state.body.linear_velocity += Vec3::splat(by);
    }

    /// Seeds everything a step reads from what the original held after `row`.
    fn seed(&self, row: usize, state: &mut ShipState) {
        let get = |name| self.get(row, name);
        state.body.position = self.vec(row, "p");
        state.body.orientation = self.orientation(row);
        state.body.linear_velocity = self.vec(row, "v");
        state.body.angular_velocity = self.omega(row);
        state.grounded = get("grounded");
        state.grounded_prev = get("grounded");
        state.steer = get("steer");
        state.airbrake_left = get("ab_l");
        state.airbrake_right = get("ab_r");
        state.brake = get("brake");
        state.time_since_landing = get("since_landing");
        state.time_airborne = get("airborne");
        state.mag_lock_blend = get("maglock");
        state.launch.multiplier = get("launch_mul");
        state.pad_timer = get("pad");
        state.pad_direction = self.vec(row, "pd");
        state.pad_fade_clock = get("pad_fade").min(1.0);
        state.sideshift_timers = [0.0; 2];
        state.clip.run = get("clips") as u32;
        state.clip.touching_secs = get("touching");
        // What the step's own contacts queued for the next one (`body+0x1e0`, negated like the rate).
        state.wall_torque = -self.vec(row, "q");
    }

    /// The original's located track sections, which its magnet lock and pitch gate read.
    fn sections(&self, row: usize) -> [Option<TrackSample>; 2] {
        let sample = |at: &str, down: &str| TrackSample {
            position: self.vec(row, at),
            down: self.vec(row, down),
        };
        // `-1024` is the original's own mark for no second section.
        let next = self.get(row, "two") != -1024.0;
        [
            Some(sample("a", "d")).filter(|s| s.position != Vec3::ZERO),
            next.then(|| sample("b", "e")),
        ]
    }

    /// The arrow of a speed pad the craft crossed on `row`'s first step: its timer started over.
    fn pad_hit(&self, row: usize) -> Option<Vec3> {
        let hit = self.get(row, "pad") > self.get(row - 1, "pad");
        hit.then(|| self.vec(row, "pd"))
    }

    /// The controls and per-step state the original read on the step that produced `row`.
    fn controls(&self, row: usize, state: &mut ShipState) -> ShipControls {
        let get = |name| self.get(row, name);
        state.on_grid = get("state") == 0.0;
        state.hover_cap = Some(get("cap"));
        // The sideshift pushes for as long as its flag stands; the gesture is not replayed.
        let flags = get("flags") as u32;
        state.shift_lockout = 1.0;
        for (timer, bit) in state.sideshift_timers.iter_mut().zip([0x80, 0x100]) {
            *timer = if flags & bit != 0 { 1.0 } else { 0.0 };
        }
        let up = state.body.up();
        let aligned = up.dot(-self.vec(row, "d")) > oag_physics::engine::PITCH_ALIGNMENT;
        ShipControls {
            steer_x: get("c_steer") / 100.0,
            thrust: get("throttle") / 100.0,
            airbrake_left: get("c_l") / 100.0,
            airbrake_right: get("c_r") / 100.0,
            steer_y: if aligned { get("c_pitch") / 100.0 } else { 0.0 },
            ..ShipControls::default()
        }
    }
}

/// Our own race from its own grid at its own fixed step: idle for `idle` ticks, then the throttle
/// held, printing the player's speed against the seconds since the throttle.
fn fly_our_own_race(race: &mut oag_raceplay::Race, idle: u64) {
    use oag_gameplay::input::{Button, Input};
    use oag_gameplay::{InputSnapshot, PlayerInputs};
    for _ in 0..idle {
        race.tick_sim_only(&PlayerInputs::none());
    }
    let mut buttons = Input::new();
    buttons.begin_frame(Button::Cross.bit());
    let held = InputSnapshot {
        buttons,
        ..InputSnapshot::new()
    };
    for tick in 0..=210 {
        let body = &race.core.sim.world.ships[0].physics.body;
        if tick % 15 == 0 {
            println!(
                "race {:.2} speed {:.3} at {:.2?}",
                tick as f32 / 60.0,
                body.linear_velocity.length(),
                body.position
            );
        }
        race.tick_sim_only(&PlayerInputs::single(held));
    }
}

#[test]
#[ignore = "scratch sweep: OAG_SWEEP=1 with OAG_OMEGA_CSV, needs data/images/"]
fn the_original_omega_capture_stepped_by_ours() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let rows = Rows::read(&env_or("OAG_OMEGA_CSV", ""));
    let image =
        oag_testdata::image(&env_or("OAG_OMEGA_IMAGE", "omega-ps4-us.pkg")).expect("the image");
    let loaded = oag_raceplay::load_sim(&oag_raceplay::Options {
        source: image.display().to_string(),
        class: env_or("OAG_OMEGA_CLASS", "VENOM"),
        mode: oag_race::Mode::SingleRace,
        track: Some(env_or(
            "OAG_OMEGA_TRACK",
            r"Data\environments\modesto_heights\track.vex",
        )),
        seed: Some(1),
        weapons_override: Some(false),
        team: Some(env_or("OAG_OMEGA_TEAM", "Feisar")),
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    let class_gravity_scale = loaded.setup.class_gravity_scale;
    let mut race = oag_raceplay::Race::start(
        loaded.setup,
        oag_raceplay::ViewSetup::headless(),
        loaded.modules,
    );
    if let Ok(idle) = std::env::var("OAG_OMEGA_RACE") {
        fly_our_own_race(&mut race, idle.parse().expect("a tick count"));
        return;
    }
    race.tick_sim_only(&oag_gameplay::PlayerInputs::none());
    let mut template = race.core.sim.world.ships[0].physics;
    let handling = race.core.sim.world.ships[0].handling;
    println!("handling {handling:?}");
    let mut laws = race.core.sim.physics_laws();
    if std::env::var("OAG_OMEGA_LAWS").as_deref() == Ok("inherited") {
        template.hover_rig = oag_physics::hover::Rig::TWO_POINT;
        template.steer_ramp_clamped = false;
        laws.bank_to_yaw = oag_physics::hover::BANK_TO_YAW_GAIN;
        laws.air = oag_physics::laws::AirLaws::NONE;
        laws.airbrake_never_pushes = false;
        laws.brakes_level = false;
        laws.local_forces_after_turn = false;
        laws.rolling_resistance_fades = false;
        laws.integrator_steps = oag_physics::SUBSTEPS;
        laws.momentum_rides_body = false;
        laws.vertical_damping_needs_air = false;
        laws.opening_clip = oag_physics::wall::OpeningClip::Back;
        laws.floor_restitution = None;
        laws.wall_point_rate_body_local = false;
        laws.hull_contacts = oag_physics::wall::HullContacts::EveryTriangle;
        template.inertia_frame = oag_physics::InertiaFrame::Body;
    }
    let env = Environment {
        class_gravity_scale,
        class_gravity_term: oag_physics::passive::ClassGravityTerm::Airborne,
        laws,
        ..Environment::default()
    };
    println!("gravity scale {class_gravity_scale} laws {:?}", env.laws);
    println!("rig {:?}", template.hover_rig);
    let world = race.core.sim.collision();
    let every: usize = env_or("OAG_OMEGA_EVERY", "1").parse().expect("a number");
    let count = rows.rows.len();
    if std::env::var_os("OAG_OMEGA_OPEN").is_some() {
        println!(
            "open seg t | speed ours | yaw ours | height ours | pitch ours | roll ours | off side fwd"
        );
        let mut state = template;
        let (mut segment, mut time) = (f32::NAN, 0.0);
        for row in 1..count {
            if rows.get(row, "seg") != segment {
                segment = rows.get(row, "seg");
                rows.seed(row, &mut state);
                Rows::nudge(&mut state);
                time = 0.0;
                continue;
            }
            let dt = rows.get(row, "dt");
            time += dt * rows.get(row, "n");
            let controls = rows.controls(row, &mut state);
            for nth in 0..rows.get(row, "n") as u32 {
                let [track_sample, track_sample_next] = rows.sections(row);
                let env = Environment {
                    track_sample,
                    track_sample_next,
                    pad_hit: rows.pad_hit(row).filter(|_| nth == 0),
                    ..env
                };
                let _ = step(&mut state, &controls, &handling, &env, world, dt);
            }
            if row % every != 0 {
                continue;
            }
            let (v, f, u) = (rows.vec(row, "v"), rows.vec(row, "f"), rows.vec(row, "u"));
            let left = rows.vec(row, "l");
            let of = state.body.forward();
            let heading = |f: Vec3| f.x.atan2(f.z).to_degrees();
            let off = state.body.position - rows.vec(row, "p");
            println!(
                "open {segment} {time:.4} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3}",
                v.length(),
                state.body.linear_velocity.length(),
                heading(f),
                heading(of),
                rows.vec(row, "p").y,
                state.body.position.y,
                f.y.asin().to_degrees(),
                of.y.asin().to_degrees(),
                left.y.asin().to_degrees(),
                (-state.body.right()).y.asin().to_degrees(),
                off.dot(left),
                off.dot(f),
                off.dot(u),
            );
        }
        return;
    }
    println!(
        "walk row seg dt n grounded | dv_up dv_fwd dv_left | dw_pitch dw_yaw dw_roll | dp_up | h_ours h_theirs dp wall"
    );
    for row in 0..count - 1 {
        if rows.get(row, "seg") != rows.get(row + 1, "seg") || row % every != 0 {
            continue;
        }
        let dt = rows.get(row + 1, "dt");
        let mut state = template;
        rows.seed(row, &mut state);
        let controls = rows.controls(row + 1, &mut state);
        let steps = rows.get(row + 1, "n");
        let [track_sample, track_sample_next] = rows.sections(row + 1);
        let hit = Environment {
            track_sample,
            track_sample_next,
            pad_hit: rows.pad_hit(row + 1),
            ..env
        };
        let mut ev = step(&mut state, &controls, &handling, &hit, world, dt);
        for _ in 1..steps as u32 {
            let env = Environment {
                pad_hit: None,
                ..hit
            };
            ev = step(&mut state, &controls, &handling, &env, world, dt);
        }
        let (left, up, f) = (rows.vec(row, "l"), rows.vec(row, "u"), rows.vec(row, "f"));
        let dv = state.body.linear_velocity - rows.vec(row + 1, "v");
        if ev.wall.contacts > 0 {
            println!(
                "wall {row} floor {} of {} dv {:.3?} escape {:.3?} hover escape {:.3}",
                ev.wall.floor_contacts,
                ev.wall.contacts,
                ev.wall.velocity_delta,
                ev.wall.escape,
                ev.hover.escape.dot(up),
            );
        }
        let dw = (state.body.angular_velocity - rows.omega(row + 1)) / (dt * steps);
        let dp = state.body.position - rows.vec(row + 1, "p");
        let active = ev.hover.active();
        let mean = active.iter().map(|p| p.height).sum::<f32>() / active.len().max(1) as f32;
        println!(
            "walk {row} {} {dt:.5} {steps} {} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} {mean:.3} {:.3} {:.5} {}",
            rows.get(row, "seg"),
            state.grounded,
            dv.dot(up),
            dv.dot(f),
            dv.dot(left),
            dw.dot(left),
            dw.dot(up),
            dw.dot(f),
            dp.dot(up),
            rows.get(row + 1, "height"),
            dp.length(),
            ev.wall.contacts,
        );
    }
}
