use super::*;
use crate::pad::{PadState, TriggerConfig, resolve};

/// What the slot every one of `pads` shares resolves to for one tick.
fn tick(guard: &mut RestGuard<u8>, pads: &[(u8, Sample)]) -> (PadState, ViewRaw) {
    let mut reading = Reading::default();
    let mut view = ViewRaw::default();
    for (id, sample) in pads {
        guard.add(*id, *sample, &mut reading, &mut view);
    }
    (resolve(reading, TriggerConfig::default()), view)
}

fn x(value: f32) -> Sample {
    Sample {
        left: (Some(value), None),
        ..Sample::default()
    }
}

#[test]
fn an_axis_resting_at_its_end_is_ignored_until_it_has_been_at_centre() {
    let mut guard = RestGuard::default();
    for _ in 0..3 {
        assert_eq!(tick(&mut guard, &[(0, x(1.0))]).0.stick_x, 0.0);
    }
    assert_eq!(tick(&mut guard, &[(0, x(0.0))]).0.stick_x, 0.0);
    assert_eq!(tick(&mut guard, &[(0, x(1.0))]).0.stick_x, 1.0);
}

#[test]
fn a_pad_that_has_reported_nothing_has_not_been_at_centre() {
    let mut guard = RestGuard::default();
    assert_eq!(tick(&mut guard, &[(0, Sample::default())]).0.stick_x, 0.0);
    assert_eq!(tick(&mut guard, &[(0, x(1.0))]).0.stick_x, 0.0);
}

#[test]
fn a_healthy_first_push_counts_on_its_own_tick() {
    let mut guard = RestGuard::default();
    tick(&mut guard, &[(0, x(0.0))]);
    assert_eq!(tick(&mut guard, &[(0, x(1.0))]).0.stick_x, 1.0);
}

#[test]
fn a_report_passed_through_within_a_tick_counts() {
    let mut guard = RestGuard::default();
    guard.observe(0, Channel::LeftX, 0.2);
    assert_eq!(tick(&mut guard, &[(0, x(1.0))]).0.stick_x, 1.0);
}

#[test]
fn a_bad_pad_does_not_spoil_a_good_one_on_the_same_slot() {
    let mut guard = RestGuard::default();
    let bad = (
        0,
        Sample {
            left: (Some(1.0), Some(-1.0)),
            ..Sample::default()
        },
    );
    tick(&mut guard, &[bad, (1, x(0.0))]);
    let state = tick(&mut guard, &[bad, (1, x(-0.8))]).0;
    assert!(state.stick_x < -0.7, "{state:?}");
    assert_eq!(state.stick_y, 0.0);
}

#[test]
fn a_reconnected_pad_is_looked_at_afresh() {
    let mut guard = RestGuard::default();
    tick(&mut guard, &[(0, x(0.0))]);
    guard.forget(0);
    assert_eq!(tick(&mut guard, &[(0, x(1.0))]).0.stick_x, 0.0);
}

#[test]
fn a_resting_pulled_trigger_neither_brakes_nor_thrusts() {
    let mut guard = RestGuard::default();
    let pulled = Sample {
        l2: Some(1.0),
        r2: Some(0.5),
        ..Sample::default()
    };
    let (state, view) = tick(&mut guard, &[(0, pulled)]);
    assert_eq!(state, PadState::default());
    assert_eq!((view.l2, view.r2), (0.0, 0.0));
    let released = Sample {
        l2: Some(0.0),
        r2: Some(0.0),
        ..Sample::default()
    };
    tick(&mut guard, &[(0, released)]);
    let state = tick(&mut guard, &[(0, pulled)]).0;
    assert_eq!(state.airbrake_left, 1.0);
    assert!(state.airbrake_right > 0.0);
}

#[test]
fn a_digital_trigger_counts_on_its_first_press() {
    let mut guard = RestGuard::default();
    guard.trust(0, Channel::L2);
    let pressed = Sample {
        l2: Some(1.0),
        ..Sample::default()
    };
    assert_eq!(tick(&mut guard, &[(0, pressed)]).0.airbrake_left, 1.0);
}

#[test]
fn the_right_stick_is_held_back_from_the_view_screens_too() {
    let mut guard = RestGuard::default();
    let stuck = Sample {
        right: (Some(1.0), Some(1.0)),
        ..Sample::default()
    };
    assert_eq!(tick(&mut guard, &[(0, stuck)]).1.right, (0.0, 0.0));
}

#[test]
fn only_a_channel_that_stays_off_its_rest_is_reported_and_once() {
    let held = |guard: &mut RestGuard<u8>, value| {
        let (mut reading, mut view) = (Reading::default(), ViewRaw::default());
        guard.add(0, x(value), &mut reading, &mut view).1
    };
    let mut guard = RestGuard::default();
    let reports: Vec<(u16, Held)> = (1..=REPORT_AFTER * 4)
        .flat_map(|tick| {
            held(&mut guard, 1.0)
                .into_iter()
                .map(move |held| (tick, held))
        })
        .collect();
    let stuck = Held {
        channel: Channel::LeftX,
        value: 1.0,
    };
    assert_eq!(reports, [(REPORT_AFTER, stuck)]);

    let mut guard = RestGuard::default();
    for _ in 0..30 {
        assert!(held(&mut guard, 1.0).is_empty());
    }
    for _ in 0..REPORT_AFTER * 2 {
        assert!(held(&mut guard, 0.0).is_empty());
    }
}
