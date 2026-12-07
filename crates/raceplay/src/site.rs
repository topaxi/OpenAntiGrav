//! The website's race: three craft on a track this project generates, with a ship
//! this project authors, and nothing read from any disc.
//!
//! The track is `oag_trackfile::infinity`'s figure-eight, mapped into a [`SimSetup`]
//! exactly as a track file is (`load::track_inputs`, the foreign path). Everything a
//! disc would author for the ship is [`handling`], ours.

use oag_core::math::Vec3;
use oag_race::{Course, Mode};

use crate::{Race, SimSetup, Spline, ViewSetup};

/// How many craft race on the site.
pub const CRAFT: u8 = 3;

/// The ship the site's craft fly. **Chosen, not measured**: no title's numbers, tuned
/// so a craft laps the generated figure-eight, loop included.
#[must_use]
pub fn handling() -> oag_physics::Handling {
    use oag_physics::params::{
        Airbrake, Antigrav, Brakes, CameraLean, Dimensions, Engine, Physical, Pitch, SpeedupPads,
        SteerLean, Turning,
    };
    oag_physics::Handling {
        eliminator_flip_time: None,
        engine: Engine {
            accelcap: 40.0,
            amount: 0.6,
            falloff: 1.0,
            gain: 1.0,
            turbo: 0.0,
        },
        brakes: Brakes {
            amount: -0.5,
            falloff: 200.0,
            gain: 400.0,
        },
        turning: Turning {
            amount: 1.6,
            falloff: 200.0,
            gain: 400.0,
        },
        airbrake: Airbrake {
            amount: 0.002,
            drag: 5.0,
            falloff: 400.0,
            gain: 800.0,
            turn: 3.0,
            slidegrip: 0.005,
            sideshift: 6.0,
        },
        antigrav: Antigrav {
            grip_air: 1.0,
            grip_ground: 2.0,
            landing_rebound: 2.0,
            rebound: 1.0,
            rebound_jump_time: 0.0,
            ride_height: 12.0,
        },
        physical: Physical {
            flight_gravity: 30.0,
            mass: 1.0,
            normal_gravity: 30.0,
            track_gravity: 30.0,
        },
        pitch: Pitch {
            pitch_air: 0.02,
            pitch_ground: 0.005,
            pitch_damping: 3.0,
            antigrav_height_adjust: 0.0,
        },
        dimensions: Dimensions {
            height: 2.0,
            length: 8.0,
            width: 4.0,
            shield: 100.0,
            weight_distribution: 0.5,
        },
        speedup_pads: SpeedupPads {
            amount: 0.0,
            time: 0.0,
        },
        speedpad_jump: 0.0,
        turbo_jump: 0.0,
        roll_cost: 8.0,
        roll_speed: 1.5,
        roll_turbotime: 0.5,
        steer_lean: SteerLean::PULSE,
        camera_lean: CameraLean::PULSE,
    }
}

/// The site's race on `track`, before the first tick: every craft the AI's, slot 0
/// on the autopilot, as an attract demo has it (`Race::fly_as_demo`).
#[must_use]
pub fn setup(track: oag_trackfile::Track, handling: oag_physics::Handling, seed: u64) -> SimSetup {
    let spline = Spline::from_track(&track.ai);
    let course = Course::from_track(&track.ai, Some(Vec3::from(track.start.position)));
    let collision = oag_gameplay::collision::collision_world(&track.nodes);
    SimSetup {
        laps_override: Some(u32::MAX / 2),
        weapons_override: Some(false),
        spline,
        course,
        start_position: Some(track.start),
        collision,
        handling,
        ai: track.ai,
        ..SimSetup::headless(Mode::SingleRace, seed)
    }
}

/// Starts the site's race: [`CRAFT`] craft, all flown by the AI.
#[must_use]
pub fn start(setup: SimSetup, view: ViewSetup) -> Race {
    let mut race = Race::start(setup, view, crate::extensions::Prepared::default());
    race.core.sim.world.ship_count = CRAFT.min(race.core.sim.world.ship_count);
    race.core.sim.world.controllers = [oag_gameplay::Controller::Ai; oag_gameplay::MAX_PLAYERS];
    race.core.sim.set_autopilot(true);
    race
}
