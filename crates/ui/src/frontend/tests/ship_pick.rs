//! A launch the event's craft bar refuses opens Select Team on the allowed craft, and picking
//! one launches the event (`docs/formats/2048-campaign.md`, "Craft restrictions").

use super::wipeout2048::{a_forced_event, a_restricted_event, boot, press, reach_the_shell};
use super::*;

use oag_2048::frontend::states as w2048;

/// The shell, on `a_restricted_event` (bars `Feisar2048\3`), flying `Feisar2048\3`, with Launch
/// pressed on the card: Select Team is up.
fn refused() -> (Frontend, Input) {
    let mut frontend = boot(0);
    frontend.set_campaign(a_restricted_event());
    frontend.seed_craft("Feisar2048\\3".to_string());
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Cross);
    (frontend, input)
}

#[test]
fn a_refused_launch_opens_select_team_on_an_allowed_craft() {
    let (frontend, _) = refused();
    assert!(!frontend.is_finished(), "the event did not start");
    assert!(frontend.machine().is(w2048::TEAM));
    assert!(
        frontend.team_hidden(2, 2),
        "Feisar speed is the barred craft"
    );
    assert!(!frontend.team_hidden(2, 0));
    assert_eq!(
        frontend.team_hull().map(|(team, _)| team),
        Some("Feisar2048")
    );
    let (team, suffix) = frontend
        .team_choice()
        .expect("the cursor moved off the bar");
    assert_ne!(
        (team, suffix),
        ("Feisar2048", "3"),
        "the cursor does not rest on the barred craft"
    );
}

#[test]
fn confirming_the_pick_launches_the_event_with_that_craft() {
    let (mut frontend, mut input) = refused();
    press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.is_finished());
    assert_eq!(
        frontend.launch(),
        Some(&Launch::Event("2048 - Event 1".to_string()))
    );
    assert_ne!(frontend.team_choice(), Some(("Feisar2048", "3")));
}

#[test]
fn backing_out_of_the_pick_starts_nothing_and_keeps_the_craft() {
    let (mut frontend, mut input) = refused();
    press(&mut frontend, &mut input, Button::Circle);
    assert!(!frontend.is_finished());
    assert!(frontend.machine().is(w2048::NEW_FE_SHELL));
    assert_eq!(frontend.team_choice(), None, "the earlier choice is back");
}

#[test]
fn a_bar_that_would_leave_nothing_hides_nothing() {
    let mut events = a_restricted_event();
    events[0].refused_craft = NATIVE_ALL.iter().map(|id| (*id).to_string()).collect();
    let mut frontend = boot(0);
    frontend.set_campaign(events);
    frontend.seed_craft("Feisar2048\\3".to_string());
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.machine().is(w2048::TEAM));
    assert!((0..5).all(|team| (0..4).all(|craft| !frontend.team_hidden(team, craft))));
}

#[test]
fn a_forced_event_never_opens_the_pick() {
    let mut frontend = boot(0);
    frontend.set_campaign(a_forced_event());
    frontend.seed_craft("Feisar2048\\3".to_string());
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.is_finished());
    assert!(!frontend.machine().is(w2048::TEAM));
}

#[test]
fn the_screen_opens_on_the_craft_the_profile_already_flies() {
    let mut frontend = boot(0);
    frontend.set_campaign(a_restricted_event());
    frontend.seed_craft("Qirex2048\\4".to_string());
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Square);
    assert!(frontend.machine().is(w2048::TEAM));
    assert_eq!(frontend.team_hull(), Some(("Qirex2048", "4")));
    assert_eq!(frontend.team_choice(), None, "seeding is not a choice");
}

const NATIVE_ALL: [&str; 20] = [
    "Feisar2048\\1",
    "Feisar2048\\2",
    "Feisar2048\\3",
    "Feisar2048\\4",
    "AG_Systems2048\\1",
    "AG_Systems2048\\2",
    "AG_Systems2048\\3",
    "AG_Systems2048\\4",
    "Qirex2048\\1",
    "Qirex2048\\2",
    "Qirex2048\\3",
    "Qirex2048\\4",
    "Auricom2048\\1",
    "Auricom2048\\2",
    "Auricom2048\\3",
    "Auricom2048\\4",
    "Piranha2048\\1",
    "Piranha2048\\2",
    "Piranha2048\\3",
    "Piranha2048\\4",
];
