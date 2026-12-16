//! The sounds Wipeout 2048's touch screens call for, by the event
//! (`docs/ghidra/functions/vita-2048-eu-v104/menu-sounds.md`).

use super::wipeout2048::{a_forced_event, boot, boot_on, press, reach_the_grid, tick};
use super::*;
use crate::menu::nav::Nav;
use crate::pointer::Pointer;
use oag_gameplay::cue::TouchCue;

fn drain(frontend: &mut Frontend) -> Vec<TouchCue> {
    frontend
        .take_nav()
        .into_iter()
        .filter_map(|nav| match nav {
            Nav::Touch(cue) => Some(cue),
            _ => None,
        })
        .collect()
}

fn card_event() -> Vec<MapEvent> {
    let mut events = a_forced_event();
    events[0].card.objective = Some("FINISH".to_string());
    events[0].card.has_objective = true;
    events
}

#[test]
fn the_redirect_presses_the_title_screen_and_the_mode_tile_are_heard_once_each() {
    let mut frontend = boot(0);
    let mut input = Input::new();
    tick(&mut frontend, &mut input, 0);
    press(&mut frontend, &mut input, Button::Cross);
    tick(&mut frontend, &mut input, 0);
    assert_eq!(
        drain(&mut frontend),
        [TouchCue::Step, TouchCue::Reveal],
        "the logo's redirect, then the title screen up"
    );
    press(&mut frontend, &mut input, Button::Start);
    assert_eq!(
        drain(&mut frontend),
        [TouchCue::Step],
        "the title's redirect"
    );
    press(&mut frontend, &mut input, Button::Cross);
    assert_eq!(drain(&mut frontend), [TouchCue::Select]);
}

#[test]
fn a_card_opens_pages_closes_and_launches_with_the_originals_cues() {
    let mut frontend = boot(0);
    frontend.set_campaign(card_event());
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Cross);
    let _ = drain(&mut frontend);
    press(&mut frontend, &mut input, Button::Cross);
    assert_eq!(drain(&mut frontend), [TouchCue::Select, TouchCue::Reveal]);
    press(&mut frontend, &mut input, Button::Right);
    assert_eq!(drain(&mut frontend), [TouchCue::Change]);
    press(&mut frontend, &mut input, Button::Circle);
    assert_eq!(drain(&mut frontend), [TouchCue::Deny]);
    press(&mut frontend, &mut input, Button::Cross);
    let _ = drain(&mut frontend);
    press(&mut frontend, &mut input, Button::Cross);
    assert_eq!(drain(&mut frontend), [TouchCue::Confirm]);
}

#[test]
fn the_home_square_a_home_tile_and_the_back_tick_are_heard() {
    let mut frontend = boot(0);
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Cross);
    let _ = drain(&mut frontend);
    press(&mut frontend, &mut input, Button::Triangle);
    assert_eq!(drain(&mut frontend), [TouchCue::Select, TouchCue::Summary]);
    press(&mut frontend, &mut input, Button::Cross);
    assert_eq!(drain(&mut frontend), [TouchCue::Select], "the TEAM tile");
    press(&mut frontend, &mut input, Button::Right);
    assert_eq!(
        drain(&mut frontend),
        [TouchCue::Focus],
        "the focus cue, which 2048 names nothing for"
    );
    let click = Pointer {
        at: Some((1.0, 1.0)),
        clicked: true,
        ..Pointer::default()
    };
    frontend.pointer(&click);
    assert_eq!(drain(&mut frontend), [], "a tap on nothing is silent");
    press(&mut frontend, &mut input, Button::Circle);
    assert_eq!(drain(&mut frontend), [TouchCue::Select], "the tick");
}

/// A slider left at its default and pushed past its end changes nothing and says nothing.
#[test]
fn a_volume_slider_at_its_end_is_silent() {
    let xml = r#"<root><Screen name="OptionsAudio"/></root>"#;
    let mut frontend = boot_on(xml, 0);
    frontend
        .machine
        .fire(oag_2048::frontend::states::OPTIONS_AUDIO);
    frontend.machine.apply();
    let mut input = Input::new();
    press(&mut frontend, &mut input, Button::Right);
    assert_eq!(drain(&mut frontend), [], "100 percent is the end");
    press(&mut frontend, &mut input, Button::Left);
    assert_eq!(drain(&mut frontend), [TouchCue::Step]);
}

/// Every move of the focus is one [`TouchCue::Focus`], by pad or by pointer; a press that
/// moves nothing is none.
#[test]
fn a_focus_move_is_one_cue_by_pad_or_pointer() {
    let xml = r#"<root><Screen name="OptionsAudio"/></root>"#;
    let mut frontend = boot_on(xml, 0);
    frontend
        .machine
        .fire(oag_2048::frontend::states::OPTIONS_AUDIO);
    frontend.machine.apply();
    let mut input = Input::new();
    press(&mut frontend, &mut input, Button::Down);
    assert_eq!(drain(&mut frontend), [TouchCue::Focus], "music to SFX");
    press(&mut frontend, &mut input, Button::Down);
    assert_eq!(drain(&mut frontend), [], "already on SFX");
}
