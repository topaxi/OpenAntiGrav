//! The original's distance trigger (`0x08841cec`) and the shield charge its reset
//! state (and every other entry to it) costs a person's craft.

use super::*;
use oag_gameplay::PlayerInputs;
use oag_race::recovery::{DISTANCE_RESET_TICKS, DISTANCE_RESET_UNITS};

fn far_race() -> (Race, Vec3) {
    let mut race = Race::start(
        setup(hulled_handling()),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    );
    let away = Vec3::new(20.0, 6.0, 5_000.0);
    assert!(
        race.core.sim.spline().distance_to(away).expect("a sample") > DISTANCE_RESET_UNITS,
        "the fixture does not put the craft beyond the distance"
    );
    race.core.sim.world.ships[0].physics.body.position = away;
    (race, away)
}

/// Half a second beyond 200 units from the located sample resets the craft, and a
/// tick short of it does not.
#[test]
fn a_craft_held_beyond_200_units_for_30_ticks_resets_and_not_at_29() {
    let (mut race, away) = far_race();
    for _ in 0..DISTANCE_RESET_TICKS - 1 {
        race.tick(&PlayerInputs::none());
        race.core.sim.world.ships[0].physics.body.position = away;
    }
    assert_eq!(race.core.sim.respawns(), 0, "reset before the 30th tick");
    race.tick(&PlayerInputs::none());
    assert_eq!(race.core.sim.respawns(), 1, "not reset on the 30th tick");
    assert_eq!(
        race.core.sim.last_respawn_cause_of(0),
        Some(RespawnCause::Distance),
        "something else put the craft back"
    );
}

/// The count is consecutive: a tick inside the distance starts it again.
#[test]
fn coming_back_inside_zeroes_the_distance_dwell() {
    let (mut race, away) = far_race();
    for _ in 0..DISTANCE_RESET_TICKS - 1 {
        race.tick(&PlayerInputs::none());
        race.core.sim.world.ships[0].physics.body.position = away;
    }
    assert_eq!(race.core.sim.distant_ticks[0], DISTANCE_RESET_TICKS - 1);
    let start = race.core.sim.spline.start().expect("a sample").pos;
    race.core.sim.world.ships[0].physics.body.position = Vec3::from_array(start);
    race.tick(&PlayerInputs::none());
    assert_eq!(race.core.sim.distant_ticks[0], 0);
}

fn shield_after_a_reset(shield: f32) -> f32 {
    let mut handling = hulled_handling();
    handling.dimensions.shield = 100.0;
    let mut race = Race::start(
        setup(handling),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    );
    race.core.sim.weapons_on = true;
    race.core.sim.world.ships[0].physics.shield = shield;
    race.reset(0, None);
    race.core.sim.world.ships[0].physics.shield
}

/// `min(5, shield - 1)`, floored at zero.
#[test]
fn a_reset_costs_a_person_min_5_and_shield_less_1() {
    assert_eq!(shield_after_a_reset(100.0), 95.0);
    assert_eq!(shield_after_a_reset(4.0), 1.0);
    assert_eq!(shield_after_a_reset(3.0), 1.0);
    assert_eq!(shield_after_a_reset(1.0), 1.0);
}

/// An AI craft pays nothing for the same state.
#[test]
fn a_reset_costs_an_opponent_nothing() {
    let mut handling = hulled_handling();
    handling.dimensions.shield = 100.0;
    let mut race = Race::start(
        setup(handling),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    );
    race.core.sim.weapons_on = true;
    race.core.sim.world.ships[3].physics.shield = 50.0;
    let before = race.core.sim.world.ships[3].physics.shield;
    race.reset(3, None);
    assert_eq!(race.core.sim.world.ships[3].physics.shield, before);
}

/// The enable is the race's: with the distance row off the craft stays where it is put,
/// and the dwell still counts so arming the row later does not start from nothing.
#[test]
fn a_disabled_distance_trigger_never_resets_the_craft() {
    let (mut race, away) = far_race();
    race.core.sim.reset_triggers.distance.enabled = false;
    for _ in 0..DISTANCE_RESET_TICKS * 3 {
        race.tick(&PlayerInputs::none());
        race.core.sim.world.ships[0].physics.body.position = away;
    }
    assert_eq!(race.core.sim.respawns(), 0);
    assert!(race.core.sim.distant_ticks[0] >= DISTANCE_RESET_TICKS);
}

/// A row's own gates: the airborne row honours the give-up gate and not the cooldown, as
/// the original's clock does; the cage row honours neither.
#[test]
fn each_row_reads_its_own_gates() {
    use oag_race::recovery::ResetTriggers;
    let t = ResetTriggers::PULSE;
    assert!(t.airborne.armed(10, false));
    assert!(!t.airborne.armed(0, true));
    assert!(!t.reset_zone.armed(10, false));
    assert!(t.reset_zone.armed(0, false));
    assert!(t.cage.armed(10, true));
    assert!(!t.cage.enabled(false).armed(0, false));
}

/// A title's enables reach the race's table: Pulse's own turns everything on and a title
/// with a trigger off switches only that row.
#[test]
fn a_titles_enables_set_the_races_rows() {
    use crate::respawn::reset_triggers_for;
    use oag_race::recovery::ResetTriggers;
    use oag_title::pre_race::Sourced;
    use oag_title::recovery::{ResetClocks, ResetEnables};
    assert_eq!(
        reset_triggers_for(&ResetEnables::PULSE, ResetClocks::PULSE, None),
        ResetTriggers::PULSE
    );
    let mut enables = ResetEnables::PULSE;
    enables.airborne = Sourced::chosen(false);
    let triggers = reset_triggers_for(&enables, ResetClocks::PULSE, None);
    assert!(!triggers.airborne.enabled);
    assert!(triggers.distance.enabled && triggers.cage.enabled);
}

/// The tick of the race's first put-back of slot 0, and why, with the craft held `up` units over
/// the start sample (its roof down when `over`), or `None` in ten seconds.
fn put_back_when_held(
    clocks: oag_title::recovery::ResetClocks,
    air_seconds: Option<f32>,
    up: f32,
    over: bool,
) -> Option<(u32, RespawnCause)> {
    let mut race = Race::start(
        setup(hulled_handling()),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    );
    race.core.sim.reset_triggers = crate::respawn::reset_triggers_for(
        &oag_title::recovery::ResetEnables::PULSE,
        clocks,
        air_seconds,
    );
    let sample = *race.core.sim.spline().start().expect("a sample");
    let road_up = -Vec3::from_array(sample.down).normalize_or_zero();
    let place = Vec3::from_array(sample.pos) + road_up * up;
    let upright = race.core.sim.world.ships[0].physics.body.orientation;
    let roll = oag_core::math::Quat::from_axis_angle(
        Vec3::from_array(sample.tangent).normalize_or_zero(),
        std::f32::consts::PI,
    );
    for tick in 1..=600 {
        let body = &mut race.core.sim.world.ships[0].physics.body;
        body.position = place;
        body.orientation = if over { roll * upright } else { upright };
        body.linear_velocity = Vec3::ZERO;
        body.angular_velocity = Vec3::ZERO;
        race.tick(&PlayerInputs::none());
        if race.core.sim.respawns() > 0 {
            return race.core.sim.last_respawn_cause_of(0).map(|c| (tick, c));
        }
    }
    None
}

fn seconds(put_back: Option<(u32, RespawnCause)>) -> (f32, RespawnCause) {
    let (tick, cause) = put_back.expect("never put back in ten seconds");
    ((tick as f32 / 6.0).round() / 10.0, cause)
}

/// Eight seconds upright near the road on 2048's circuits, four on HD's, and a track file's own
/// time in either.
#[test]
fn a_craft_in_the_air_waits_its_circuits_time() {
    use oag_title::recovery::ResetClocks;
    let upright = |clocks, own| seconds(put_back_when_held(clocks, own, 60.0, false));
    let air = RespawnCause::Airborne;
    assert_eq!(upright(ResetClocks::OWN_2048, None), (8.0, air));
    assert_eq!(upright(ResetClocks::HD_EVENTS, None), (4.0, air));
    assert_eq!(upright(ResetClocks::PULSE, None), (4.0, air));
    assert_eq!(upright(ResetClocks::PULSE, Some(6.5)), (6.5, air));
    assert_eq!(upright(ResetClocks::OWN_2048, Some(3.0)), (3.0, air));
}

/// 2048's circuits put back a craft upside down over its road after two seconds in the air; the
/// others do not ask.
#[test]
fn upside_down_ends_after_two_seconds_on_2048s_circuits() {
    use oag_title::recovery::ResetClocks;
    let over = |clocks| seconds(put_back_when_held(clocks, None, 60.0, true));
    let air = RespawnCause::Airborne;
    assert_eq!(over(ResetClocks::OWN_2048), (2.0, air));
    assert_eq!(over(ResetClocks::HD_EVENTS), (4.0, air));
}

/// How far, and for how long: 250 units is far on 2048's circuits and not in its HD events, and
/// 2048's waits for two seconds in the air.
#[test]
fn the_distance_and_its_time_are_the_circuits() {
    use oag_title::recovery::ResetClocks;
    let far = |clocks, up| seconds(put_back_when_held(clocks, None, up, false));
    let (air, distance) = (RespawnCause::Airborne, RespawnCause::Distance);
    assert_eq!(far(ResetClocks::PULSE, 250.0), (0.5, distance));
    assert_eq!(far(ResetClocks::HD_EVENTS, 250.0), (4.0, air));
    assert_eq!(far(ResetClocks::HD_EVENTS, 330.0), (0.7, distance));
    assert_eq!(far(ResetClocks::OWN_2048, 250.0), (2.0, distance));
}

/// On the ground a craft is not put back for its distance where the distance waits for the air.
#[test]
fn the_distance_waits_for_the_air_on_2048s_circuits() {
    let (mut race, away) = far_race();
    race.core.sim.reset_triggers.distance_waits_for = Some(2.0);
    for _ in 0..DISTANCE_RESET_TICKS * 6 {
        race.core.sim.world.ships[0].physics.body.position = away;
        race.core.sim.world.ships[0].physics.time_airborne = 0.0;
        race.tick(&PlayerInputs::none());
    }
    assert_eq!(race.core.sim.respawns(), 0);
}

/// A mixed room compares when a craft is put back.
#[test]
fn the_reset_clocks_move_the_rules_hash() {
    let (mut race, _) = far_race();
    let plain = race.core.sim.rules_hash();
    assert_eq!(race.core.sim.rules_hash(), plain);
    race.core.sim.reset_triggers.airborne_seconds = 8.0;
    assert_ne!(race.core.sim.rules_hash(), plain);
}

/// A race over nothing under `clocks`, where every craft falls until its clock puts it back.
fn falling_race(clocks: oag_title::recovery::ResetClocks) -> Race {
    let mut setup = setup(hulled_handling());
    setup.reset_triggers =
        crate::respawn::reset_triggers_for(&oag_title::recovery::ResetEnables::PULSE, clocks, None);
    Race::start(
        setup,
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    )
}

/// A recording through a put-back by 2048's clock plays back to the same states on the same
/// rules, and is caught on HD's.
#[test]
fn a_recording_plays_back_on_the_clocks_it_was_made_with() {
    use oag_title::recovery::ResetClocks;
    let mut race = falling_race(ResetClocks::OWN_2048);
    race.start_recording(oag_replay::Header::new(
        "2048",
        "default",
        "time_trial",
        "venom",
        "default",
        1,
    ));
    for _ in 0..900 {
        race.tick(&PlayerInputs::none());
    }
    let causes: Vec<_> = (0..race.core.sim.ship_count() as usize)
        .map(|slot| {
            (
                race.core.sim.respawns_of(slot),
                race.core.sim.last_respawn_cause_of(slot),
            )
        })
        .collect();
    println!("{causes:?}");
    assert!(
        causes.iter().any(|(count, cause)| *count > 0
            && matches!(cause, Some(RespawnCause::Airborne | RespawnCause::Distance))),
        "{causes:?}"
    );
    let replay = race.recorded().expect("a recording");
    let play = |clocks| {
        let mut again = falling_race(clocks);
        let hash = again.core.sim.state_hash();
        oag_replay::Verifier::run(&replay, hash, |_, inputs| {
            again.tick(inputs);
            again.core.sim.state_hash()
        })
    };
    assert_eq!(play(ResetClocks::OWN_2048).expect("the same states"), 900);
    assert!(play(ResetClocks::HD_EVENTS).is_err());
}

/// Pulse, Pure and HD/Fury race on the table they always did, on any circuit.
#[test]
fn the_older_titles_keep_pulses_table() {
    for title in [&oag_pulse::TITLE, &oag_pure::TITLE, &oag_hd::TITLE] {
        for circuit in [title.race.track, "foreign:x"] {
            assert_eq!(
                crate::respawn::reset_triggers_for(
                    &title.reset_enables,
                    title.reset_clocks.on(circuit),
                    None
                ),
                oag_race::recovery::ResetTriggers::PULSE,
                "{} on {circuit}",
                title.name
            );
        }
        assert!(title.reset_clocks.by_circuit.is_empty(), "{}", title.name);
    }
}
