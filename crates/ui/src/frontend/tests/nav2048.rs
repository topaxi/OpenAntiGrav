//! Coming back the way you came: the campaign map, `Home` and the mode grid.

use super::wipeout2048::{boot, press, reach_the_grid, tick};
use super::*;
use crate::frontend::nav2048::GRID_HOME_RECT;
use crate::pointer::Pointer;
use crate::roles::Roles;
use oag_2048::frontend::states as w2048;

fn at(frontend: &Frontend) -> &str {
    frontend.machine().current().unwrap_or("none")
}

fn on_grid() -> (Frontend, Input) {
    let mut frontend = boot(0);
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    (frontend, input)
}

fn tap(frontend: &mut Frontend, at: (f32, f32)) {
    assert!(frontend.pointer(&Pointer {
        at: Some(at),
        moved: true,
        clicked: true,
        ..Default::default()
    }));
    let mut input = Input::new();
    tick(frontend, &mut input, 0);
}

fn middle([x, y, w, h]: [f32; 4]) -> (f32, f32) {
    (x + w * 0.5, y + h * 0.5)
}

/// The tick of the fixture's `Home`, bottom right.
const TICK: [f32; 4] = [822.0, 432.0, 122.0, 96.0];
/// The map's house square.
const MAP_HOUSE: [f32; 4] = [16.0, 16.0, 44.0, 44.0];

#[test]
fn the_help_button_opens_home_from_the_grid_and_back_returns_to_it() {
    let (mut frontend, mut input) = on_grid();
    press(&mut frontend, &mut input, Button::Triangle);
    assert_eq!(at(&frontend), w2048::HOME);
    press(&mut frontend, &mut input, Button::Circle);
    assert_eq!(at(&frontend), w2048::GAME_MODE_CHOICE);
}

#[test]
fn the_grids_house_opens_home_and_the_homes_tick_returns_to_it() {
    let (mut frontend, _input) = on_grid();
    tap(&mut frontend, middle(GRID_HOME_RECT));
    assert_eq!(at(&frontend), w2048::HOME);
    tap(&mut frontend, middle(TICK));
    assert_eq!(at(&frontend), w2048::GAME_MODE_CHOICE);
}

#[test]
fn home_opened_from_the_map_returns_to_the_map_by_pad_and_by_tap() {
    let (mut frontend, mut input) = on_grid();
    press(&mut frontend, &mut input, Button::Cross);
    assert_eq!(at(&frontend), w2048::NEW_FE_SHELL);
    press(&mut frontend, &mut input, Button::Triangle);
    assert_eq!(at(&frontend), w2048::HOME);
    press(&mut frontend, &mut input, Button::Circle);
    assert_eq!(at(&frontend), w2048::NEW_FE_SHELL, "by pad");
    tap(&mut frontend, middle(MAP_HOUSE));
    assert_eq!(at(&frontend), w2048::HOME);
    tap(&mut frontend, middle(TICK));
    assert_eq!(at(&frontend), w2048::NEW_FE_SHELL, "by tap");
}

#[test]
fn a_trip_through_a_home_destination_still_returns_to_the_opener() {
    let (mut frontend, mut input) = on_grid();
    press(&mut frontend, &mut input, Button::Triangle);
    // The Team tile is first: its screen's tick is `PreviousScreen`.
    press(&mut frontend, &mut input, Button::Cross);
    assert_eq!(at(&frontend), w2048::TEAM);
    press(&mut frontend, &mut input, Button::Cross);
    assert_eq!(at(&frontend), w2048::HOME);
    press(&mut frontend, &mut input, Button::Circle);
    assert_eq!(at(&frontend), w2048::GAME_MODE_CHOICE);
}

#[test]
fn a_menu_back_on_triangle_leaves_circle_to_open_home() {
    let (mut frontend, mut input) = on_grid();
    frontend.set_roles(Roles {
        back: Button::Triangle,
        help: Button::Circle,
    });
    press(&mut frontend, &mut input, Button::Triangle);
    assert_eq!(at(&frontend), w2048::GAME_MODE_CHOICE, "back on the root");
    press(&mut frontend, &mut input, Button::Circle);
    assert_eq!(at(&frontend), w2048::HOME);
    press(&mut frontend, &mut input, Button::Triangle);
    assert_eq!(at(&frontend), w2048::GAME_MODE_CHOICE);
}

#[test]
fn the_original_controls_give_the_grid_no_house_and_no_way_to_home() {
    let (mut frontend, mut input) = on_grid();
    let house = |frontend: &Frontend| {
        frontend
            .draw_list()
            .iter()
            .any(|draw| matches!(draw, Draw::Fill { rect, .. } if *rect == GRID_HOME_RECT))
    };
    assert!(house(&frontend));
    frontend.use_original_controls();
    assert!(!house(&frontend));
    press(&mut frontend, &mut input, Button::Triangle);
    tap(&mut frontend, middle(GRID_HOME_RECT));
    assert_eq!(at(&frontend), w2048::GAME_MODE_CHOICE);
}

fn hint_line(frontend: &Frontend) -> Option<String> {
    frontend.draw_list().iter().find_map(|draw| match draw {
        Draw::Text { text, .. } | Draw::FacedText { text, .. } if text.starts_with('ε') => {
            Some(text.clone())
        }
        _ => None,
    })
}

#[test]
fn each_screen_names_what_its_buttons_do_and_the_original_controls_name_none() {
    let (mut frontend, mut input) = on_grid();
    assert_eq!(
        hint_line(&frontend).as_deref(),
        Some("ε FE_SELECT   β FE_HOME")
    );
    press(&mut frontend, &mut input, Button::Cross);
    assert_eq!(
        hint_line(&frontend).as_deref(),
        Some("ε FE_SELECT   γ FE_GAME_MODE   β FE_HOME")
    );
    press(&mut frontend, &mut input, Button::Triangle);
    assert_eq!(
        hint_line(&frontend).as_deref(),
        Some("ε FE_SELECT   γ FE_BACK")
    );
    frontend.use_original_controls();
    assert_eq!(hint_line(&frontend), None);
}
