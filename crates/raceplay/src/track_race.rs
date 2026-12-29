//! A race on an [`oag_trackfile::Track`] with nothing read from any disc: the track is
//! mapped into a [`SimSetup`] exactly as a track file is (`load::track_inputs`, the foreign
//! path), and everything a disc would author for the ship is the caller's ([`ship`] is one)
//! (`docs/formats/track-file.md`, "A race with no disc, in code").

use oag_core::math::Vec3;
use oag_race::{Course, Mode};

use crate::{Race, SimSetup, Spline, ViewSetup};

/// A ship for a race with no disc: no title's table, sized and weighted in the proportions
/// of a Pulse craft on a Pulse road (a hull about a quarter of a 40-wide road long, hovering
/// about 4.5 above it, falling at about 90 units/s² in the air). Its grip, steering ramp,
/// airbrake and engine response are fitted so four step inputs (full lock, lock released,
/// one airbrake, thrust from rest) land within 10 % of a mid-weight Pulse craft's through
/// the same race (`docs/formats/track-file.md`, "A race with no disc, in code"); speed pads
/// and a barrel roll's payout boost it, and a mag floor holds it through a vertical loop.
#[must_use]
pub fn ship() -> oag_physics::Handling {
    use oag_physics::params::{
        Airbrake, Antigrav, Brakes, CameraLean, Dimensions, Engine, Physical, Pitch, SpeedupPads,
        SteerLean, Turning,
    };
    oag_physics::Handling {
        eliminator_flip_time: None,
        immovability: 0.0,
        engine: Engine {
            accelcap: 19.0,
            amount: 0.6,
            falloff: 1.0,
            gain: 1.0,
            turbo: 200.0,
        },
        brakes: Brakes {
            amount: -0.5,
            falloff: 200.0,
            gain: 400.0,
        },
        turning: Turning {
            amount: 1.6,
            falloff: 700.0,
            gain: 500.0,
        },
        airbrake: Airbrake {
            amount: 0.002,
            drag: 2.0,
            falloff: 400.0,
            gain: 800.0,
            turn: 10.0,
            slidegrip: 0.008,
            sideshift: 6.0,
        },
        antigrav: Antigrav {
            grip_air: 1.0,
            grip_ground: 11.0,
            landing_rebound: 2.0,
            rebound: 1.0,
            rebound_jump_time: 0.0,
            ride_height: 6.0,
        },
        physical: Physical {
            flight_gravity: 90.0,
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
            height: 3.0,
            length: 12.0,
            width: 5.0,
            shield: 100.0,
            weight_distribution: 0.5,
        },
        speedup_pads: SpeedupPads {
            amount: 120.0,
            time: 0.25,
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

/// The race's setup on `track`: endless laps, no weapons, `handling` for every craft, the
/// track's speed pads armed and its weapon pads too, which stay dropped while `weapons_override` is off.
#[must_use]
pub fn setup(
    mut track: oag_trackfile::Track,
    handling: oag_physics::Handling,
    seed: u64,
) -> SimSetup {
    let spline = Spline::from_track(&track.ai);
    let course = Course::from_track(&track.ai, Some(Vec3::from(track.start.position)));
    let (collision, movers) = crate::movers::Movers::take(&mut track);
    SimSetup {
        laps_override: Some(u32::MAX / 2),
        weapons_override: Some(false),
        spline,
        course,
        start_position: Some(track.start),
        speedup_pads: track.speedup_pads,
        weapon_pads: track.weapon_pads,
        collision,
        movers,
        handling,
        ai: track.ai,
        ..SimSetup::headless(Mode::SingleRace, seed)
    }
}

/// Starts the race with at most `craft` craft, every one flown by the AI and slot 0 on the
/// autopilot, as an attract demo has it (`Race::fly_as_demo`).
#[must_use]
pub fn start(setup: SimSetup, view: ViewSetup, craft: u8) -> Race {
    start_with(setup, view, craft, oag_title::demo::CameraCraft::Autopilot)
}

/// [`start`] with slot 0 flown as `slot0` says: the autopilot, or a plain opponent.
#[must_use]
pub fn start_with(
    setup: SimSetup,
    view: ViewSetup,
    craft: u8,
    slot0: oag_title::demo::CameraCraft,
) -> Race {
    let mut race = Race::start(setup, view, crate::extensions::Prepared::default());
    race.core.sim.world.ship_count = craft.min(race.core.sim.world.ship_count);
    race.fly_camera_craft_as(slot0);
    race
}
