use super::*;
use oag_ui::pointer::Pointer;

const SINGLE: Plan = Plan {
    zone: false,
    field: true,
    tournament: None,
};
const LEG: Plan = Plan {
    zone: false,
    field: true,
    tournament: Some(Leg::HasNext),
};
const LAST: Plan = Plan {
    zone: false,
    field: true,
    tournament: Some(Leg::Last),
};

fn walk(plan: &Plan) -> Vec<Page> {
    let mut flow = Flow::new(plan);
    let mut seen = vec![flow.page()];
    while !flow.on_menu() {
        assert_eq!(flow.press(Press::Confirm), None);
        seen.push(flow.page());
    }
    seen
}

#[test]
fn a_single_race_ends_on_the_proceed_menu_with_three_rows() {
    assert_eq!(
        walk(&SINGLE),
        [Page::Results, Page::AllPlayers, Page::Proceed]
    );
    assert_eq!(
        SINGLE.choices(),
        [
            Choice::ReturnToMainMenu,
            Choice::RaceAgain,
            Choice::NextRace
        ]
    );
}

#[test]
fn a_leg_with_a_leg_to_go_offers_next_race_and_quit_on_the_proceed_menu() {
    assert_eq!(
        walk(&LEG),
        [
            Page::Results,
            Page::AllPlayers,
            Page::RaceStanding,
            Page::TournamentStanding,
            Page::Proceed
        ]
    );
    let mut flow = Flow::new(&LEG);
    while !flow.on_menu() {
        flow.press(Press::Confirm);
    }
    assert_eq!(flow.press(Press::Confirm), Some(Choice::NextRace));
    flow.press(Press::Down);
    assert_eq!(flow.press(Press::Confirm), Some(Choice::QuitTournament));
}

#[test]
fn the_last_leg_goes_on_to_the_medal_and_the_save() {
    assert_eq!(
        walk(&LAST),
        [
            Page::Results,
            Page::AllPlayers,
            Page::RaceStanding,
            Page::TournamentStanding,
            Page::EndTournament,
            Page::Proceed
        ]
    );
    assert_eq!(LAST.choices(), [Choice::ReturnToMainMenu]);
}

#[test]
fn a_zone_run_opens_on_its_own_table() {
    let zone = Plan {
        zone: true,
        field: false,
        tournament: None,
    };
    assert_eq!(walk(&zone), [Page::ZoneResults, Page::Proceed]);
}

#[test]
fn the_cursor_wraps_and_only_moves_on_the_menu() {
    let mut flow = Flow::new(&SINGLE);
    flow.press(Press::Down);
    assert_eq!(flow.cursor(), 0, "no menu on the first page");
    while !flow.on_menu() {
        flow.press(Press::Confirm);
    }
    flow.press(Press::Up);
    assert_eq!(flow.cursor(), 2);
    flow.press(Press::Down);
    assert_eq!(flow.cursor(), 0);
}

fn proceed_layout() -> Layout {
    Layout {
        screen: oag_ui::screen::Screen {
            menu: Some(oag_ui::screen::Menu {
                name: "Proceed Menu".to_string(),
                x: 160.0,
                y: 80.0,
                scale: 1.0,
                color: 0xffff_ffff,
                align: "centre".to_string(),
                font: "InGame".to_string(),
                middle: false,
                entries: Vec::new(),
                rows_height: None,
            }),
            ..oag_ui::screen::Screen::default()
        },
        scale: [1.0, 1.0],
        faces: crate::picker::FaceScales::default(),
        labels: Vec::new(),
    }
}

fn at(x: f32, y: f32, clicked: bool, moved: bool) -> Pointer {
    Pointer {
        at: Some((x, y)),
        clicked,
        moved,
        ..Pointer::default()
    }
}

#[test]
fn a_hover_selects_a_row_and_a_second_click_confirms_it() {
    let mut flow = Flow::new(&SINGLE);
    while !flow.on_menu() {
        flow.press(Press::Confirm);
    }
    let layout = proceed_layout();
    let rows = targets(&flow, &layout);
    assert_eq!(rows.len(), 3);
    let middle = rows[1].rect;
    let (x, y) = (middle[0] + 5.0, middle[1] + 5.0);
    assert_eq!(pointer(&mut flow, &at(x, y, false, true), &rows), None);
    assert_eq!(flow.cursor(), 1, "the hover selected the row");
    assert_eq!(
        pointer(&mut flow, &at(x, y, true, false), &rows),
        Some(Choice::RaceAgain),
        "a click on the selected row answers it"
    );
}

#[test]
fn a_click_on_a_page_without_a_menu_turns_it() {
    let mut flow = Flow::new(&SINGLE);
    let before = flow.page();
    assert_eq!(pointer(&mut flow, &at(10.0, 10.0, true, false), &[]), None);
    assert_ne!(flow.page(), before);
}

#[test]
fn next_race_takes_the_circuit_after_this_one_and_wraps() {
    let list: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
    let next = |current| next_circuit(&list, current).map(String::as_str);
    assert_eq!(next(Some("a")), Some("b"));
    assert_eq!(next(Some("c")), Some("a"), "past the last is the first");
    assert_eq!(next(Some("not listed")), Some("a"));
    assert_eq!(next(None), Some("a"));
    assert_eq!(next_circuit(&[], Some("a")), None);
}
