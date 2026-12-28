//! [`Race::take_live_choices`]: each row changed under a pause is what the next tick uses,
//! rows left alone change nothing, and the recording reproduces the change.

use super::reconcile_predict::fixture;
use super::*;
use crate::LiveChoices;
use crate::timeline::{Pass, Timeline};
use oag_display::display::{CameraView, ChaseCamera, Fov};
use oag_gameplay::input::{Button, Input};
use oag_gameplay::{ControlScheme, InputSnapshot, PlayerInputs};
use oag_physics::pilot_assist::Level;
use oag_replay::{Header, Replay};

const TITLE: &oag_title::Title = oag_pulse::TITLE;

/// The tick `L` is tapped, and the tick after it the rows change: inside the double-tap window.
const TAP: u64 = oag_race::COUNTDOWN_TICKS + 60;
const CHANGE: u64 = TAP + 4;
const TICKS: u64 = CHANGE + 120;

fn started() -> Race {
    let mut race = Race::start(
        fixture(),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    );
    race.start_recording(Header::new("fixture", "t", "m", "c", "d", 0));
    race
}

/// The rows as the race already holds them.
fn as_started(race: &Race) -> LiveChoices {
    LiveChoices {
        scheme: race.core.sim.control_scheme(),
        pilot_assist: race.core.sim.pilot_assist_level(),
        camera_view: race.camera_view(),
        chase_camera: ChaseCamera::default(),
        fov: Fov::AUTHORED,
        in_room: false,
    }
}

/// Cross held, `L` tapped at [`TAP`], and after [`CHANGE`] Novice's sideshift gesture (`L`
/// held, then the stick flicked), which Veteran reads as nothing but one tap.
fn inputs(tick: u64, pad: &mut Input) -> PlayerInputs {
    let mut held = Button::Cross.bit();
    if tick == TAP || (CHANGE + 30..CHANGE + 40).contains(&tick) {
        held |= Button::L.bit();
    }
    pad.begin_frame(held);
    PlayerInputs::single(InputSnapshot {
        buttons: *pad,
        stick_x: if (CHANGE + 34..CHANGE + 40).contains(&tick) {
            -1.0
        } else {
            0.0
        },
        ..InputSnapshot::default()
    })
}

/// A run of [`TICKS`] that calls `at_change` before tick [`CHANGE`], with its text at the end.
fn run(mut race: Race, at_change: impl Fn(&mut Race)) -> (Replay, String) {
    let mut pad = Input::new();
    for tick in 0..TICKS {
        if tick == CHANGE {
            at_change(&mut race);
        }
        let inputs = inputs(tick, &mut pad);
        race.tick(&inputs);
        race.core.sim.drain_cues();
    }
    (
        race.recorded().expect("recording"),
        format!("{:?}", race.core.sim),
    )
}

fn played(replay: Replay) -> (Pass, String) {
    let mut timeline = Timeline::open(
        fixture(),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
        replay,
    )
    .expect("the race it records");
    let pass = timeline.wait();
    let text = match timeline.prefix() {
        Some(end) => {
            timeline.seek(end).expect("in the prefix");
            format!("{:?}", timeline.probe().core.sim)
        }
        None => String::new(),
    };
    (pass, text)
}

#[test]
fn rows_left_alone_change_and_record_nothing() {
    let (plain, text) = run(started(), |_| {});
    let (taken, after) = run(started(), |race| {
        let choices = as_started(race);
        race.take_live_choices(&choices, TITLE);
    });
    assert_eq!(after, text);
    assert_eq!(taken.hashes, plain.hashes);
    assert!(taken.events.is_empty());
}

#[test]
fn a_sideshift_change_drops_the_half_made_gesture_and_plays_back() {
    let (replay, text) = run(started(), |race| {
        assert_eq!(race.core.sim.control_scheme(), ControlScheme::Veteran);
        assert!(
            race.core.ship().physics.shift_tap_windows[0] > 0.0,
            "the tap window must be open, or the change proves nothing"
        );
        let mut choices = as_started(race);
        choices.scheme = ControlScheme::Novice;
        race.take_live_choices(&choices, TITLE);
        assert_eq!(race.core.sim.control_scheme(), ControlScheme::Novice);
        assert_eq!(race.core.ship().physics.shift_tap_windows, [0.0; 2]);
    });
    assert_eq!(replay.events.len(), 1);
    let (pass, played_text) = played(replay.clone());
    assert_eq!(pass, Pass::Complete);
    assert_eq!(played_text, text);

    let mut stripped = replay;
    stripped.events.clear();
    assert_ne!(
        played(stripped).0,
        Pass::Complete,
        "the event is what reproduces it"
    );
}

#[test]
fn a_pilot_assist_change_is_flown_from_the_next_tick() {
    let (replay, _) = run(started(), |race| {
        let mut choices = as_started(race);
        choices.pilot_assist = Level::Extreme;
        race.take_live_choices(&choices, TITLE);
        assert_eq!(race.core.sim.pilot_assist_level(), Level::Extreme);
    });
    assert_eq!(replay.events.len(), 1);
}

#[test]
fn a_camera_row_reaches_the_picture_and_is_not_recorded() {
    let (replay, _) = run(started(), |race| {
        let mut choices = as_started(race);
        choices.camera_view = CameraView::Internal;
        race.take_live_choices(&choices, TITLE);
        assert_eq!(race.camera_view(), CameraView::Internal);
    });
    assert!(replay.events.is_empty());
}

#[test]
fn a_network_room_keeps_its_scheme_and_assist_and_takes_the_camera() {
    let (replay, _) = run(started(), |race| {
        let mut choices = as_started(race);
        choices.scheme = ControlScheme::Novice;
        choices.pilot_assist = Level::Extreme;
        choices.camera_view = CameraView::Internal;
        choices.in_room = true;
        race.take_live_choices(&choices, TITLE);
        assert_eq!(race.core.sim.control_scheme(), ControlScheme::Veteran);
        assert_eq!(race.core.sim.pilot_assist_level(), Level::Off);
        assert_eq!(race.camera_view(), CameraView::Internal);
    });
    assert!(replay.events.is_empty());
}
