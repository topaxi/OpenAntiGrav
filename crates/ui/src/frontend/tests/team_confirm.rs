//! The Select Team screen's confirm tick, on the fixture of `wipeout2048`.

use super::wipeout2048::{team_screen, tick};
use super::*;

use crate::pointer::Pointer;
use oag_2048::frontend::states as w2048;

/// The confirm tick on the team screen answers a click as Cross does: it leaves the screen
/// keeping the chosen team, and a click beside it does not.
#[test]
fn a_tap_on_the_team_screens_confirm_tick_leaves_it_with_the_choice_kept() {
    let (mut frontend, mut input) = team_screen(Vec::new());
    let click = |at| Pointer {
        at: Some(at),
        moved: true,
        clicked: true,
        ..Pointer::default()
    };
    assert!(frontend.pointer(&click((190.0, 370.0))));
    assert!(frontend.pointer(&click((700.0, 480.0))));
    tick(&mut frontend, &mut input, 0);
    assert!(
        frontend.machine().is(w2048::TEAM),
        "a click beside the tick stays"
    );
    // The tick's rect is 822,432 122x96.
    assert!(frontend.pointer(&click((880.0, 480.0))));
    tick(&mut frontend, &mut input, 0);
    assert!(
        !frontend.machine().is(w2048::TEAM),
        "the tick leaves the team screen"
    );
    assert_eq!(frontend.team_choice(), Some(("Qirex2048", "4")));
}
