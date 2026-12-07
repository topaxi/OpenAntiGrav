//! A race on an [`oag_trackfile::Track`] with nothing read from any disc: the track is
//! mapped into a [`SimSetup`] exactly as a track file is (`load::track_inputs`, the foreign
//! path), and everything a disc would author for the ship is the caller's ([`ship`] is one)
//! (`docs/formats/track-file.md`, "A race with no disc, in code").

use oag_core::math::Vec3;
use oag_race::{Course, Mode};

use crate::{Race, SimSetup, Spline, ViewSetup};

/// A ship for a race with no disc. **Chosen, not measured**: no title's numbers, sized and
/// weighted in the proportions of a Pulse craft on a Pulse road (a hull about a quarter of a
/// 40-wide road long, hovering about 4.5 above it, falling at about 90 units/s² in the air:
/// `docs/formats/track-file.md`, "A race with no disc, in code"), tuned so the AI laps at
/// about 150 units a second and a mag floor holds it through a vertical loop. Speed pads
/// and a barrel roll's payout boost it.
#[must_use]
pub fn ship() -> oag_physics::Handling {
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
            turbo: 0.3,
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
/// track's speed pads armed.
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
        speedup_pads: track.speedup_pads,
        collision,
        handling,
        ai: track.ai,
        ..SimSetup::headless(Mode::SingleRace, seed)
    }
}

/// The original opponent's tables for a race with no disc, read out of documents the caller
/// authors in the shape a disc's `AIRaceStats_<class>.xml` and `AIControlStats.xml` take,
/// through the same readers (`oag_tables::ai_race_stats`, `oag_tables::ai_control_stats`).
/// `element` is the class element both carry (`VenomStats`). Pulse's laws. Put the result in
/// [`SimSetup::original_tables`] and call [`crate::RaceSim::use_original_ai`] after the start
/// (`docs/formats/track-file.md`, "A race with no disc, in code").
pub fn original_tables(
    race_stats: &str,
    control_stats: &str,
    element: &str,
) -> Result<crate::OriginalTables, String> {
    let race = oag_tables::ai_race_stats::parse_class_race(race_stats, element)
        .map_err(|e| format!("race stats: {e}"))?;
    let row = oag_tables::ai_control_stats::parse_element(control_stats, element)
        .map_err(|e| format!("control stats: {e}"))?;
    Ok(crate::OriginalTables {
        throttle: crate::Throttle::Formation(race),
        controller: oag_ai::original::Controller::from_disc(&row),
        laws: oag_ai::original::Laws::PULSE,
    })
}

/// Starts the race with at most `craft` craft, every one flown by the AI and slot 0 on the
/// autopilot, as an attract demo has it (`Race::fly_as_demo`).
#[must_use]
pub fn start(setup: SimSetup, view: ViewSetup, craft: u8) -> Race {
    let mut race = Race::start(setup, view, crate::extensions::Prepared::default());
    race.core.sim.world.ship_count = craft.min(race.core.sim.world.ship_count);
    race.core.sim.world.controllers = [oag_gameplay::Controller::Ai; oag_gameplay::MAX_PLAYERS];
    race.core.sim.set_autopilot(true);
    race
}
