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

/// A grid that stands a craft aimed at the wall teaches the speed plan nothing there: the
/// launch is the grid's geometry, which a player meets too, not a corner taken too fast
/// (`docs/gameplay/ai.md`, "The climb from the grid"). Slot 1 stands on the oval's line at
/// sample 40, turned 75 degrees towards the outer wall, and meets it a sample on at about 43
/// u/s. Every ceiling stays unlimited, the plan verifies, the race follows it, and its flying
/// lap is the lap of the craft gridded straight; the learner used to put the floor ceiling
/// (16 u/s) on samples 40 and 41, and the flying lap braked to it, 2,178 ticks against 1,804.
#[test]
fn a_craft_gridded_into_the_wall_learns_no_ceiling_from_its_launch() {
    let plan_from = |yaw_degrees: f32| {
        let setup = track_race::setup(oag_trackfile::fixture::oval(), track_race::ship(), 7);
        let mut race = track_race::start(setup, ViewSetup::headless(), 3);
        let sim = &mut race.core.sim;
        let at = 40;
        let sample = sim
            .spline
            .sample(sim.ai_order[at] as usize)
            .expect("the oval's line sample");
        let ship = &mut sim.world.ships[1];
        let height =
            oag_gameplay::spawn::rig_spawn_height(&ship.handling, None, &ship.physics.hover_rig);
        let mut pose = oag_gameplay::spawn::Pose::on_racing_line(sample, height);
        pose.orientation =
            oag_core::math::Quat::from_rotation_y(yaw_degrees.to_radians()) * pose.orientation;
        ship.place_at(pose);
        ship.driver.index = at as u32;
        let (_, report) = sim.build_speed_plan(1);
        let followed = race.core.speed_plan().cloned();
        (report, followed)
    };
    let (straight, _) = plan_from(0.0);
    let (aimed, followed) = plan_from(75.0);
    assert_eq!(aimed.lowerings, 0, "{aimed:?}");
    assert!(
        aimed.verify_contacts > 0,
        "the launch meets the wall: {aimed:?}"
    );
    assert_eq!(
        (aimed.verify_failures, aimed.verify_respawns),
        (0, 0),
        "{aimed:?}"
    );
    let plan = followed.expect("the race follows the plan");
    assert!(
        (0..plan.len()).all(|i| plan.ceiling(i).is_infinite()),
        "a ceiling was learned"
    );
    let (Some(aimed_lap), Some(straight_lap)) = (aimed.verify_lap_ticks, straight.verify_lap_ticks)
    else {
        panic!("both laps complete: {aimed:?} {straight:?}");
    };
    assert!(
        aimed_lap.abs_diff(straight_lap) <= 5,
        "flying lap {aimed_lap} ticks aimed at the wall, {straight_lap} gridded straight"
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

/// Slot 0 flown as a plain opponent (`track_race::start_with`) laps the oval, takes the weapon pad
/// and fires what it is handed, as every other craft does; under the autopilot it holds what it took.
#[test]
fn slot_zero_as_an_opponent_laps_takes_a_pad_and_fires() {
    use oag_title::demo::CameraCraft;
    let run = |slot0: CameraCraft| {
        let track = oag_trackfile::fixture::oval();
        let spline = Spline::from_track(&track.ai);
        let mut setup = track_race::setup(track, track_race::ship(), 7);
        setup.weapons = Some(super::wall_fixture_weapons_table());
        setup.weapons_override = Some(true);
        let mut race = track_race::start_with(setup, ViewSetup::headless(), 3, slot0);
        assert_eq!(
            race.core.sim.world.primary_slot(),
            0,
            "the camera stays on slot 0"
        );
        let (mut wraps, mut walls, mut granted, mut fired) = (0u32, 0u32, false, false);
        let mut last = None;
        for _ in 0..5400 {
            race.tick(&PlayerInputs::none());
            let ship = &race.core.sim.world.ships[0];
            granted |= ship.pickup.last.is_some();
            fired |= granted && ship.pickup.weapon.is_none();
            walls += u32::from(ship.physics.wall_contact_prev);
            let index = spline
                .nearest(ship.physics.body.position)
                .map(|(i, _, _)| i);
            if let (Some(before), Some(now)) = (last, index)
                && now + spline.len() / 2 < before
            {
                wraps += 1;
            }
            last = index;
        }
        (wraps, walls, granted, fired)
    };
    let (wraps, walls, granted, fired) = run(CameraCraft::Opponent);
    assert!(wraps >= 2, "{wraps} laps");
    assert!(walls < 30, "{walls} wall ticks");
    assert!(granted, "slot 0 took a weapon pad");
    assert!(fired, "slot 0 fired what it took");
    let (_, _, _, fired) = run(CameraCraft::Autopilot);
    assert!(!fired, "the autopilot fires nothing");
}
