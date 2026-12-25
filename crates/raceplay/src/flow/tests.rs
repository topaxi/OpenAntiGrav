use super::*;

use Step::{Loading, Menu, Paused, Race, Results};

/// Menu, race setup, start, pause, restart, finish, results, race again, back.
#[test]
fn the_scripted_walk_enters_these_steps() {
    let mut flow = Flow::default();
    // Race setup is the menu's own: no press of the walk until the pick is taken.
    assert_eq!(flow.press(Press::Down), None);
    assert_eq!(flow.press(Press::Confirm), None);
    assert_eq!(flow.press(Press::Start), Some(Command::Load));
    flow.loaded();
    assert_eq!(flow.press(Press::Start), Some(Command::Pause));
    assert_eq!(flow.press(Press::Down), None);
    assert_eq!(flow.press(Press::Confirm), Some(Command::Restart));
    flow.loaded();
    flow.finished();
    assert_eq!(flow.again(), Command::Restart);
    flow.loaded();
    flow.finished();
    assert_eq!(flow.leave(), Command::Leave);
    assert_eq!(
        flow.take_log(),
        [
            Menu, Loading, Race, Paused, Loading, Race, Results, Loading, Race, Results, Menu
        ]
    );
    assert!(flow.take_log().is_empty());
}

#[test]
fn a_finished_race_is_never_paused_and_start_advances_like_accept() {
    for press in [Press::Start, Press::Confirm] {
        let mut flow = Flow::at(Race);
        flow.finished();
        assert_eq!(flow.step(), Results);
        assert_eq!(flow.press(press), Some(Command::Leave));
        assert_eq!(flow.take_log(), [Race, Results, Menu]);
    }
    let mut flow = Flow::at(Results);
    assert_eq!(flow.press(Press::Back), None);
    assert_eq!(flow.step(), Results);
}

#[test]
fn the_pause_list_wraps_and_opens_on_its_first_row() {
    let mut flow = Flow::at(Race);
    flow.press(Press::Start);
    flow.press(Press::Up);
    assert_eq!(flow.row(), 2);
    flow.press(Press::Down);
    flow.press(Press::Down);
    assert_eq!(flow.row(), 1);
    assert_eq!(flow.press(Press::Back), Some(Command::Resume));
    flow.press(Press::Start);
    assert_eq!(flow.row(), 0);
    assert_eq!(flow.choose(Pause::Quit), Some(Command::Leave));
    assert_eq!(flow.step(), Menu);
    assert_eq!(flow.choose(Pause::Restart), None);
}

#[test]
fn a_race_that_does_not_load_goes_back_to_the_menu() {
    let mut flow = Flow::default();
    flow.press(Press::Start);
    flow.failed();
    assert_eq!(flow.take_log(), [Menu, Loading, Menu]);
    assert_eq!(flow.press(Press::Restart), None);
}

#[test]
fn the_results_are_entered_once_and_from_the_pause_too() {
    let mut flow = Flow::at(Race);
    flow.finished();
    flow.finished();
    assert_eq!(flow.take_log(), [Race, Results]);
    let mut flow = Flow::at(Race);
    flow.press(Press::Start);
    flow.finished();
    assert_eq!(flow.step(), Results);
    assert_eq!(flow.choose(Pause::Quit), None);
}

#[test]
fn a_second_press_in_the_same_tick_does_not_act_on_the_step_left() {
    let mut flow = Flow::at(Race);
    assert_eq!(flow.press(Press::Restart), Some(Command::Restart));
    assert_eq!(flow.press(Press::Start), None);
    assert_eq!(flow.press(Press::Restart), None);
    assert_eq!(flow.take_log(), [Race, Loading]);
}

#[test]
fn a_finish_off_the_track_opens_no_results() {
    for step in [Menu, Loading] {
        let mut flow = Flow::at(step);
        flow.finished();
        assert_eq!(flow.step(), step);
    }
}
