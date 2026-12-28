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

/// A page with one ordinary rule and one corner bracket, and one `<Model>` for the gold cup.
fn trophy_layout() -> Layout {
    let fill = |group: Option<&str>| oag_ui::screen::Fill {
        name: None,
        group: group.map(str::to_string),
        x: 0.0,
        y: 0.0,
        width: Some(10.0),
        height: Some(10.0),
        color: 0xffff_ffff,
        gradient: None,
        own_offset: (0.0, 0.0),
        real_glow: 0,
        reveal: Vec::new(),
        transition: 0.0,
    };
    let gold = oag_ui::screen::Mode3dModel {
        name: Some("gold_trophy".to_string()),
        model: oag_ui::screen::Model {
            src: "gold.vex".to_string(),
            position: [0.0, 0.0, -28.0],
            rotation: [0.0, 0.0],
            origin: [-110.0, 33.0],
            depth: [20.0, 100.0],
        },
        start_paused: true,
    };
    Layout {
        screen: oag_ui::screen::Screen {
            fills: vec![fill(None), fill(Some(MEDAL_BRACKETS))],
            models: vec![gold],
            ..oag_ui::screen::Screen::default()
        },
        scale: [1.0, 1.0],
        faces: crate::picker::FaceScales::default(),
        labels: Vec::new(),
    }
}

#[test]
fn the_brackets_go_with_the_cup_and_stay_with_a_medal() {
    let layout = trophy_layout();
    let empty = Layout {
        screen: oag_ui::screen::Screen::default(),
        scale: [1.0, 1.0],
        faces: crate::picker::FaceScales::default(),
        labels: Vec::new(),
    };
    let fills = |medal| {
        let model = Model {
            plan: SINGLE,
            outcome: None,
            laps: Vec::new(),
            total: None,
            zone: Vec::new(),
            field: Vec::new(),
            race_standing: Vec::new(),
            tournament_standing: Vec::new(),
            medal,
            progress: None,
        };
        draw_list(
            &model,
            &Flow::new(&SINGLE),
            &empty,
            &layout,
            &StringTable::default(),
        )
        .iter()
        .filter(|draw| matches!(draw, Draw::Fill { .. }))
        .count()
    };
    assert_eq!(fills(Some(Medal::Bronze)), 2);
    assert_eq!(fills(None), 1);
}

#[test]
fn the_cup_arrives_after_the_authored_delay_and_turns_once_in_its_period() {
    let layout = trophy_layout();
    let pose = |page, ticks| trophy_pose(page, Medal::Gold, ticks, &layout);
    assert_eq!(pose(Page::Results, TROPHY_DELAY_TICKS - 1), None);
    assert_eq!(pose(Page::AllPlayers, TROPHY_DELAY_TICKS), None);
    let first = pose(Page::Results, TROPHY_DELAY_TICKS).expect("the cup shows");
    assert_eq!(first.seconds, 0.0);
    assert_eq!(first.model.rotation[1], 0.0);
    let half = pose(Page::Results, TROPHY_DELAY_TICKS + TROPHY_TURN_TICKS / 2).unwrap();
    assert!((half.model.rotation[1] - std::f32::consts::PI).abs() < 1e-4);
    assert!(half.seconds > 1.0);
    assert_eq!(
        trophy_pose(Page::Results, Medal::Silver, 1000, &layout),
        None,
        "no silver placement, no silver cup"
    );
}

#[test]
fn the_all_players_columns_stand_clear_of_the_names() {
    let text = |x: f32| oag_ui::screen::Text {
        string: Some("AG SYSTEMS".to_string()),
        x,
        scale: 1.0,
        ..oag_ui::screen::Text::default()
    };
    let columns = {
        let mut layout = trophy_layout();
        layout.screen.texts = vec![text(20.0), text(90.0)];
        layout.scale = [1.0, 1.0];
        let mut flow = Flow::new(&SINGLE);
        flow.press(Press::Confirm);
        assert_eq!(flow.page(), Page::AllPlayers);
        let model = Model {
            plan: SINGLE,
            outcome: None,
            laps: Vec::new(),
            total: None,
            zone: Vec::new(),
            field: Vec::new(),
            race_standing: Vec::new(),
            tournament_standing: Vec::new(),
            medal: None,
            progress: None,
        };
        let empty = Layout {
            screen: oag_ui::screen::Screen::default(),
            scale: [1.0, 1.0],
            faces: crate::picker::FaceScales::default(),
            labels: Vec::new(),
        };
        let at: Vec<f32> = draw_list(&model, &flow, &empty, &layout, &StringTable::default())
            .iter()
            .filter_map(|draw| match draw {
                Draw::Text { x, .. } => Some(*x),
                _ => None,
            })
            .collect();
        at
    };
    assert_eq!(columns, [20.0, 98.0]);
}
