//! When each air brake sounds, and from where
//! (`docs/ghidra/functions/psp-pulse-usa/air-brake-sound.md`).

use super::*;
use oag_display::display::CameraView;
use oag_gameplay::PlayerInputs;
use oag_gameplay::input::Button;

/// A race one tick before its countdown lets go, the camera on `view`.
fn race(view: CameraView) -> Race {
    let mut race = Race::start(
        setup(hulled_handling()),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    );
    race.set_camera_view(view);
    race.core.sim.world.tick = oag_race::COUNTDOWN_TICKS - 2;
    race
}

fn running(view: CameraView) -> Race {
    let mut race = race(view);
    race.tick(&PlayerInputs::none());
    race.tick(&PlayerInputs::none());
    race
}

/// One tick with `buttons` held, and the sides that sound after it.
fn hold(race: &mut Race, buttons: &[Button]) -> [Option<i32>; 2] {
    let mask = buttons.iter().fold(0, |mask, button| mask | button.bit());
    race.tick(&PlayerInputs::single(HeldButtons::new(mask).snapshot()));
    race.core.sounding_air_brakes()[0]
}

#[test]
fn each_side_sounds_for_as_long_as_it_is_down() {
    let mut race = running(CameraView::Close);
    assert_eq!(hold(&mut race, &[]), [None, None]);
    for _ in 0..5 {
        assert_eq!(hold(&mut race, &[Button::L]), [Some(330), None]);
    }
    // The other side joins with a handle of its own, and each ends alone.
    assert_eq!(
        hold(&mut race, &[Button::L, Button::R]),
        [Some(330), Some(30)]
    );
    assert_eq!(hold(&mut race, &[Button::R]), [None, Some(30)]);
    assert_eq!(hold(&mut race, &[]), [None, None]);
    // Steering and thrust alone make none.
    assert_eq!(
        hold(&mut race, &[Button::Cross, Button::Left]),
        [None, None]
    );
}

#[test]
fn a_brake_held_through_the_countdown_sounds_when_the_race_runs() {
    let mut race = race(CameraView::Close);
    assert_eq!(hold(&mut race, &[Button::L]), [None, None]);
    assert_eq!(hold(&mut race, &[Button::L]), [Some(330), None]);
}

#[test]
fn the_view_sets_the_angle_when_the_brake_goes_down_and_not_after() {
    for (view, spread) in [
        (CameraView::Internal, 45),
        (CameraView::Close, 30),
        (CameraView::Far, 15),
    ] {
        let mut race = running(view);
        assert_eq!(
            hold(&mut race, &[Button::L, Button::R]),
            [Some(360 - spread), Some(spread)],
            "{view}"
        );
    }
    let mut race = running(CameraView::Far);
    assert_eq!(hold(&mut race, &[Button::R]), [None, Some(15)]);
    race.set_look_back(true);
    assert_eq!(hold(&mut race, &[Button::R]), [None, Some(15)]);
    assert_eq!(hold(&mut race, &[]), [None, None]);
    assert_eq!(hold(&mut race, &[Button::R]), [None, Some(45)]);
}

/// Novice has one brake button: the steering picks the side, and changes it in the hold.
#[test]
fn novice_sounds_the_side_the_steering_picks() {
    let mut race = running(CameraView::Close);
    race.core.sim.set_control_scheme(ControlScheme::Novice);
    assert_eq!(hold(&mut race, &[Button::R]), [Some(330), Some(30)]);
    assert_eq!(
        hold(&mut race, &[Button::R, Button::Left]),
        [Some(330), None]
    );
    assert_eq!(
        hold(&mut race, &[Button::R, Button::Right]),
        [None, Some(30)]
    );
}

#[test]
fn over_the_line_none_starts_and_a_held_one_goes_on() {
    let mut race = running(CameraView::Close);
    assert_eq!(hold(&mut race, &[Button::L]), [Some(330), None]);
    race.core.sim.world.race[0].finished = true;
    let inputs =
        PlayerInputs::single(HeldButtons::new(Button::L.bit() | Button::R.bit()).snapshot());
    race.follow_air_brakes(&inputs);
    assert_eq!(race.core.air_brakes[0], [Some(330), None]);
    race.follow_air_brakes(&PlayerInputs::none());
    assert_eq!(race.core.air_brakes[0], [None, None]);
}

#[test]
fn a_craft_nobody_here_flies_makes_none() {
    let mut race = running(CameraView::Close);
    let inputs = PlayerInputs::single(HeldButtons::new(Button::L.bit()).snapshot());
    race.core.sim.world.controllers[0] = oag_gameplay::Controller::Watched;
    race.follow_air_brakes(&inputs);
    assert_eq!(
        race.core.air_brakes,
        crate::air_brake_sound::Sides::default()
    );
}

#[test]
fn a_brake_held_over_the_line_sounds_while_the_pad_holds_it() {
    let mut race = running(CameraView::Close);
    assert_eq!(hold(&mut race, &[Button::L]), [Some(330), None]);
    race.core.sim.world.race[0].finished = true;
    race.note_brakes_under_the_end_screens(&PlayerInputs::single(
        HeldButtons::new(Button::L.bit()).snapshot(),
    ));
    // The ticks under the panels carry no input.
    race.follow_air_brakes(&PlayerInputs::none());
    assert_eq!(race.core.air_brakes[0], [Some(330), None]);
    race.note_brakes_under_the_end_screens(&PlayerInputs::none());
    race.follow_air_brakes(&PlayerInputs::none());
    assert_eq!(race.core.air_brakes[0], [None, None]);
}

#[test]
fn a_world_standing_still_sounds_neither_brake_nor_autopilot() {
    let mut race = running(CameraView::Close);
    assert_eq!(hold(&mut race, &[Button::L]), [Some(330), None]);
    race.core.sim.world.ships[0].autopilot_timer = 2.0;
    assert!(race.core.sounding_autopilot());
    // Finished with no line crossed under the panels: the world is not stepped.
    race.core.sim.world.race[0].finished = true;
    assert!(!race.core.runs_on_after_the_end());
    assert!(!race.core.sounding_autopilot());
    assert_eq!(
        race.core.sounding_air_brakes(),
        crate::air_brake_sound::Sides::default()
    );
}

/// The end screens' own ticks, on a race whose line was crossed: the world runs on.
#[test]
fn the_end_screens_ticks_keep_a_brake_the_pad_still_holds() {
    let mut race = running(CameraView::Close);
    let brake = PlayerInputs::single(HeldButtons::new(Button::L.bit()).snapshot());
    assert_eq!(hold(&mut race, &[Button::L]), [Some(330), None]);
    race.core.sim.world.race[0].finished = true;
    race.core.sim.world.ships[0].standing.finish_tick = Some(race.core.sim.world.tick);
    assert!(race.core.runs_on_after_the_end());
    for _ in 0..3 {
        race.note_brakes_under_the_end_screens(&brake);
        race.tick_finished();
        assert_eq!(race.core.sounding_air_brakes()[0], [Some(330), None]);
    }
    race.note_brakes_under_the_end_screens(&PlayerInputs::none());
    race.tick_finished();
    assert_eq!(race.core.sounding_air_brakes()[0], [None, None]);
}
