//! The craft the Select Team hull is loaded ahead for is the one the screen opens on.

use super::wipeout2048::{boot, press, reach_the_grid};
use super::*;
use oag_2048::frontend::states as w2048;

/// The menus up to `Home`, whose Team tile opens Select Team.
fn at_home() -> (Frontend, Input) {
    let mut frontend = boot(0);
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Triangle);
    (frontend, input)
}

#[test]
fn the_hull_asked_for_ahead_is_the_hull_the_screen_opens_on() {
    let (mut frontend, mut input) = at_home();
    assert!(frontend.machine().is(w2048::HOME));
    let ahead = frontend.team_hull_ahead();
    assert_eq!(frontend.team_hull(), None, "no hull off the screen");
    press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.machine().is(w2048::TEAM));
    assert!(ahead.is_some());
    assert_eq!(frontend.team_hull(), ahead);
    assert_eq!(
        frontend.team_hull_ahead(),
        None,
        "nothing ahead on the screen itself"
    );

    // Move to another craft, leave, and the screen opens on that one again.
    press(&mut frontend, &mut input, Button::Right);
    let moved = frontend.team_hull();
    assert_ne!(moved, ahead);
    press(&mut frontend, &mut input, Button::Circle);
    assert!(!frontend.machine().is(w2048::TEAM));
    assert_eq!(frontend.team_hull_ahead(), moved);
}
