//! The campaign map's ship button, its count and the "unlocked a new ship" callout.

use super::wipeout2048::{boot, reach_the_shell, three_events, tick};
use super::*;
use crate::pointer::Pointer;
use oag_2048::frontend::states as w2048;

const FEISAR: usize = 0;

/// The map with `unseen` craft new out of `open` the law opens.
fn on_map(unseen: usize, open: usize) -> (Frontend, Input) {
    let mut frontend = boot(0);
    frontend.set_campaign(three_events());
    frontend.set_team_unlocks(
        Vec::new(),
        (0..unseen).map(|craft| (FEISAR, craft)).collect(),
        open,
    );
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    for _ in 0..30 {
        tick(&mut frontend, &mut input, 0);
    }
    (frontend, input)
}

fn texts(frontend: &Frontend) -> Vec<String> {
    frontend
        .draw_list()
        .into_iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

fn shows(frontend: &Frontend, text: &str) -> bool {
    texts(frontend).iter().any(|drawn| drawn == text)
}

#[test]
fn a_fresh_profile_has_no_ship_button_and_no_callout() {
    let (frontend, _) = on_map(0, 1);
    assert_eq!(frontend.map_ship_count(), None);
    assert!(!frontend.map_ship_callout());
    assert!(!shows(&frontend, "FE_UNLOCKED_SHIP"));
}

#[test]
fn the_first_unlock_wears_the_count_and_the_callout() {
    let (frontend, _) = on_map(1, 2);
    assert_eq!(frontend.map_ship_count(), Some(1));
    assert!(shows(&frontend, "1"), "the count in the circle");
    assert!(shows(&frontend, "FE_UNLOCKED_SHIP"));
}

#[test]
fn a_craft_already_looked_at_ends_the_callout_but_not_the_button() {
    // Three open: the starting one, one looked at and one new.
    let (frontend, _) = on_map(1, 3);
    assert_eq!(frontend.map_ship_count(), Some(1));
    assert!(shows(&frontend, "1"));
    assert!(!shows(&frontend, "FE_UNLOCKED_SHIP"));
}

#[test]
fn two_craft_nobody_looked_at_keep_the_callout() {
    let (frontend, _) = on_map(2, 3);
    assert_eq!(frontend.map_ship_count(), Some(2));
    assert!(shows(&frontend, "FE_UNLOCKED_SHIP"));
}

#[test]
fn a_downloadable_map_draws_neither() {
    let (mut frontend, _) = on_map(1, 2);
    frontend.set_tiers(vec![Tier {
        emblems: None,
        tile: "FE_RC_HD".to_string(),
        labels: Vec::new(),
        events: three_events(),
    }]);
    assert!(frontend.show_campaign_map(Some("FE_RC_HD")));
    assert_eq!(frontend.map_ship_count(), None);
    assert!(!shows(&frontend, "FE_UNLOCKED_SHIP"));
}

#[test]
fn an_open_event_card_hides_the_callout() {
    let (mut frontend, mut input) = on_map(1, 2);
    super::wipeout2048::press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.event_card_open());
    assert!(!frontend.map_ship_callout());
}

#[test]
fn a_click_on_the_ship_square_opens_home_only_while_it_stands() {
    let at = Some((86.0, 38.0));
    let click = Pointer {
        at,
        clicked: true,
        ..Pointer::default()
    };
    let (mut without, mut input) = on_map(0, 1);
    without.pointer(&click);
    tick(&mut without, &mut input, 0);
    assert!(without.machine().is(w2048::NEW_FE_SHELL), "no button there");

    let (mut with, mut input) = on_map(1, 2);
    with.pointer(&click);
    tick(&mut with, &mut input, 0);
    assert!(with.machine().is(w2048::HOME));
}
