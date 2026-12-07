//! A race on a track file with nothing from a disc (`crate::track_race`): on this project's
//! own oval (`oag_trackfile::fixture`), every craft is the AI's and laps, at most grazing a
//! wall at the octagon's corners, and its speed pad (`track_race::setup` arms the track's
//! pads) boosts every craft that crosses it.

use oag_gameplay::PlayerInputs;

use crate::{Spline, ViewSetup, track_race};

#[test]
fn every_craft_laps_a_track_file_with_no_disc() {
    let track = oag_trackfile::fixture::oval();
    let spline = Spline::from_track(&track.ai);
    let mut race = track_race::start(
        track_race::setup(track, track_race::ship(), 7),
        ViewSetup::headless(),
        3,
    );
    let n = usize::from(race.core.sim.world.ship_count);
    assert_eq!(n, 3);
    let mut last_index = vec![None; n];
    let mut wraps = vec![0u32; n];
    let mut walls = vec![0u32; n];
    let mut pads = vec![0u32; n];
    // A minute and a half: the oval is about 4,300 units round, half a minute a lap at the
    // ship's pace.
    for _ in 0..5400 {
        race.tick(&PlayerInputs::none());
        for cue in race.core.sim.drain_cues() {
            if cue.cue == oag_gameplay::cue::Cue::SpeedupPad {
                pads[usize::from(cue.slot)] += 1;
            }
        }
        race.core.sim.drain_mod_sounds();
        for slot in 0..n {
            let s = &race.core.sim.world.ships[slot].physics;
            walls[slot] += u32::from(s.wall_contact_prev);
            let index = spline.nearest(s.body.position).map(|(i, _, _)| i);
            if let (Some(before), Some(now)) = (last_index[slot], index)
                && now + spline.len() / 2 < before
            {
                wraps[slot] += 1;
            }
            last_index[slot] = index;
        }
    }
    for slot in 0..n {
        assert!(wraps[slot] >= 2, "slot {slot}: {} laps", wraps[slot]);
        assert!(walls[slot] < 30, "slot {slot}: {} wall ticks", walls[slot]);
        assert!(
            pads[slot] >= 2,
            "slot {slot}: {} speed pads taken",
            pads[slot]
        );
    }
}

/// A craft steered hard into the oval's wall reports the contact (`RaceSim::last_contact_of`):
/// on the tick it happened, a unit normal pointing back at the craft, a positive impulse. The
/// report is a per-tick output beside the wall counters: rewriting it leaves
/// `RaceSim::state_hash` as it was.
#[test]
fn a_wall_contact_is_reported_and_kept_out_of_the_state_hash() {
    use oag_gameplay::input::{Button, Input};
    use oag_gameplay::{Controller, InputSnapshot};

    let track = oag_trackfile::fixture::oval();
    let mut race = track_race::start(
        track_race::setup(track, track_race::ship(), 7),
        ViewSetup::headless(),
        1,
    );
    race.core.sim.set_autopilot(false);
    race.core.sim.world.controllers[0] = Controller::Local;
    let mut held = Input::new();
    let mut seen = None;
    for _ in 0..1200 {
        held.begin_frame(Button::Cross.bit());
        let mut inputs = PlayerInputs::none();
        inputs.set(
            0,
            InputSnapshot {
                buttons: held,
                stick_x: 1.0,
                ..InputSnapshot::default()
            },
        );
        race.tick(&inputs);
        race.core.sim.drain_cues();
        race.core.sim.drain_mod_sounds();
        let tick = race.core.sim.world.tick;
        if let Some(report) = race.core.sim.last_contact_of(0)
            && report.tick == tick
            && !report.craft
        {
            seen = Some(report);
            break;
        }
    }
    let report = seen.expect("a craft steered into the wall reports a wall contact");
    let body = race.core.sim.world.ships[0].physics.body.position;
    assert!((report.normal.length() - 1.0).abs() < 1e-3, "{report:?}");
    assert!(report.normal.dot(body - report.point) > 0.0, "{report:?}");
    assert!(report.impulse > 0.0, "{report:?}");

    let hash = race.core.sim.state_hash();
    race.core.sim.last_contact = [None; oag_gameplay::MAX_SHIPS];
    assert_eq!(race.core.sim.state_hash(), hash);
}

/// A barrel roll's payout (`ShipState::roll_payout_timer`) adds the no-disc ship's
/// `Engine::turbo` to its thrust: a craft held at full throttle down the start straight runs
/// faster half a second later with the payout running than without.
#[test]
fn the_no_disc_ship_is_boosted_by_a_rolls_payout() {
    use oag_gameplay::input::{Button, Input};
    use oag_gameplay::{Controller, InputSnapshot};

    let speed_after = |payout: f32| {
        let mut race = track_race::start(
            track_race::setup(oag_trackfile::fixture::oval(), track_race::ship(), 7),
            ViewSetup::headless(),
            1,
        );
        race.core.sim.set_autopilot(false);
        race.core.sim.world.controllers[0] = Controller::Local;
        let mut held = Input::new();
        let start = oag_race::COUNTDOWN_TICKS as u32;
        for tick in 0..start + 60 {
            if tick == start + 30 {
                race.core.sim.world.ships[0].physics.roll_payout_timer = payout;
            }
            held.begin_frame(Button::Cross.bit());
            let mut inputs = PlayerInputs::none();
            inputs.set(
                0,
                InputSnapshot {
                    buttons: held,
                    ..InputSnapshot::default()
                },
            );
            race.tick(&inputs);
            race.core.sim.drain_cues();
            race.core.sim.drain_mod_sounds();
        }
        let body = &race.core.sim.world.ships[0].physics.body;
        body.forward().dot(body.linear_velocity)
    };
    let (plain, boosted) = (speed_after(0.0), speed_after(1.0));
    assert!(
        boosted > plain + 2.0,
        "plain {plain}, with the payout {boosted}"
    );
}

/// Destroys slot 1 on the oval a few seconds in, then runs on: whether it came back, its
/// deaths, and how many times it then crossed the line.
fn destroyed_mid_race(respawn: bool) -> (oag_physics::CraftState, u32, u32) {
    let track = oag_trackfile::fixture::oval();
    let spline = Spline::from_track(&track.ai);
    let mut race = track_race::start(
        track_race::setup(track, track_race::ship(), 7),
        ViewSetup::headless(),
        3,
    );
    race.core.sim.set_respawn_destroyed(respawn);
    let mut last_index = None;
    let mut wraps_after = 0;
    for tick in 0..4800 {
        if tick == 600 {
            let ship = &mut race.core.sim.world.ships[1].physics;
            ship.shield = 0.0;
            ship.craft_state = oag_physics::CraftState::Destroyed;
            ship.state_timer = oag_physics::damage::DESTROYED_DURATION;
        }
        race.tick(&PlayerInputs::none());
        race.core.sim.drain_cues();
        race.core.sim.drain_mod_sounds();
        let position = race.core.sim.world.ships[1].physics.body.position;
        let index = spline.nearest(position).map(|(i, _, _)| i);
        if tick > 600
            && let (Some(before), Some(now)) = (last_index, index)
            && now + spline.len() / 2 < before
        {
            wraps_after += 1;
        }
        last_index = index;
    }
    let ship = &race.core.sim.world.ships[1];
    (ship.physics.craft_state, ship.standing.deaths, wraps_after)
}

/// `RaceSim::set_respawn_destroyed` brings a craft destroyed in a single race back as the
/// Eliminator does, and it laps on; without it the wreck stays down.
#[test]
fn a_destroyed_craft_respawns_and_laps_on_when_asked() {
    let (state, deaths, wraps) = destroyed_mid_race(true);
    assert_eq!(state, oag_physics::CraftState::Racing);
    assert_eq!(deaths, 1);
    assert!(wraps >= 2, "{wraps} laps after the respawn");

    let (state, deaths, wraps) = destroyed_mid_race(false);
    assert_eq!(state, oag_physics::CraftState::Eliminated);
    assert_eq!(deaths, 0);
    assert_eq!(wraps, 0);
}
