//! The port's result table reads what the desktop's reads.

use n3ds_drive::screens;
use oag_raceplay::scoreboard::{Board, Points, Row};
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;

fn row(slot: u8, points: Option<u32>) -> Row {
    Row {
        place: slot + 1,
        slot,
        laps_completed: 2,
        finish_tick: Some(600),
        best_lap_ticks: Some(300),
        player: slot == 0,
        name: None,
        zone: None,
        points: points.map(|points| Points {
            points,
            kills: 0,
            deaths: 0,
        }),
    }
}

fn said(board: &Board) -> Vec<String> {
    let teams = ["Assegai".to_owned(), "Qirex".to_owned()];
    screens::result(&StringTable::default(), board, &teams)
        .rows
        .iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_scored_race_reads_points_and_a_field_of_one_no_place() {
    let scored = Board {
        rows: vec![row(0, Some(7)), row(1, Some(3))],
        laps_target: None,
        tick: 900,
    };
    let words = said(&scored);
    assert!(words.iter().any(|w| w == "POINTS"));
    assert!(words.iter().any(|w| w == "7"));
    assert!(words.iter().any(|w| w == "POS"));
    assert!(!words.iter().any(|w| w == "TIME"));

    let alone = Board {
        rows: vec![row(0, None)],
        laps_target: Some(3),
        tick: 900,
    };
    let words = said(&alone);
    assert!(words.iter().any(|w| w == "2/3"));
    // The desktop's form, a period after the minutes.
    assert!(words.iter().any(|w| w == "0.10.00"));
    assert!(words.iter().any(|w| w == "0.05.00"));
    assert!(!words.iter().any(|w| w == "POS" || w == "POINTS"));
}

#[test]
fn a_stand_in_table_is_told_of_once_each_time_it_comes_up() {
    let mut stand_in = screens::StandIn::default();
    assert_eq!(stand_in.line(false), None);
    assert!(stand_in.line(true).is_some());
    assert_eq!(stand_in.line(true), None);
    assert_eq!(stand_in.line(false), None);
    assert!(stand_in.line(true).is_some(), "the next race's");
}
