use super::*;
use crate::frontend::{CardTargets, EventCard, EventIcon, MapEvent};

fn cell(kind: EventIcon) -> PauseCard {
    let card = EventCard {
        target: Some(CardTargets::default()),
        class_icon: Some("class".to_string()),
        ..EventCard::default()
    };
    PauseCard::new(LaunchedCard::new(
        MapEvent {
            name: "cell".to_string(),
            x: 0.0,
            y: 0.0,
            detail: String::new(),
            requires: None,
            kind,
            forced_craft: None,
            refused_craft: Vec::new(),
            shape: &oag_title::canvas_shape::HEXAGON,
            card,
            role: oag_title::MapRole::default(),
            rank_gated: false,
            rank_required: None,
            tier: None,
        },
        2,
    ))
}

/// A grid cell lists target, leaderboard and rules; a Zone cell no rules page
/// (`FUN_8104dc48`). The pause opens on the first, whatever page the map left.
#[test]
fn a_cell_lists_its_pages_and_a_zone_cell_has_no_rules_page() {
    assert_eq!(cell(EventIcon::Race).pages(), 3);
    assert_eq!(cell(EventIcon::Zone).pages(), 2);
    assert_eq!(cell(EventIcon::Race).page(), 0);
}

/// A tap on the left half turns back from the first page to the last, the right half on; a
/// point off the card is not the card's.
#[test]
fn a_tap_on_the_card_turns_a_page() {
    let mut card = cell(EventIcon::Race);
    let at = [198.0, -5.0];
    assert!(card.tap(at, (450.0, 300.0)));
    assert_eq!(card.page(), 2);
    assert!(card.tap(at, (900.0, 300.0)));
    assert_eq!(card.page(), 0);
    assert!(!card.tap(at, (100.0, 300.0)));
    assert_eq!(card.page(), 0);
}

/// The difficulty box is inert on the pause: it takes the tap and neither turns a page nor
/// changes the rung the race was launched on.
#[test]
fn a_tap_on_the_difficulty_box_does_nothing() {
    let mut card = cell(EventIcon::Race);
    assert!(card.tap([198.0, -5.0], (567.0, 287.0)));
    assert_eq!(card.page(), 0);
}
