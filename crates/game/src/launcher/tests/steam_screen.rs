use std::collections::{BTreeMap, BTreeSet};

use crate::launcher::Launcher;
use oag_disc::Platform;

use oag_gameplay::input::Button;
use oag_ui_screens::shell::launcher::Candidate;
use oag_ui_screens::shell::launcher::State;
use oag_ui_screens::shell::launcher::steam::{Report, SHOWN_FOR, Words};

fn row(source: &str, platform: Platform) -> Candidate {
    Candidate {
        source: source.into(),
        name: source.into(),
        platform,
        serial: None,
        state: State::Playable(oag_pulse::TITLE),
    }
}

fn words() -> Words {
    let table = oag_ui::strings::project_table(None);
    Words::from_table(&table)
}

fn chooser(registered: &[&str]) -> Launcher {
    Launcher::new(vec![row("pulse.chd", Platform::Psp)])
        .with_cards(
            oag_ui_screens::shell::launcher::cards::Words::default(),
            BTreeMap::new(),
        )
        .with_steam(words(), registered.iter().map(|s| s.to_string()).collect())
}

fn triangle(launcher: &mut Launcher) {
    let mut input = oag_gameplay::input::Input::new();
    input.begin_frame(Button::Triangle.bit());
    launcher.update(&mut input, Button::Circle);
}

#[test]
fn the_action_asks_to_add_a_title_that_is_not_there_yet() {
    let mut launcher = chooser(&[]);
    triangle(&mut launcher);
    let request = launcher.take_steam_request().unwrap();
    assert_eq!(request.id, "wipeout-pulse-psp");
    assert!(request.add);
    assert_eq!(
        launcher.steam_candidate(&request).unwrap().source,
        "pulse.chd"
    );
    assert!(launcher.take_steam_request().is_none());
}

#[test]
fn a_title_already_added_is_offered_for_removal() {
    let mut launcher = chooser(&["wipeout-pulse-psp"]);
    assert!(launcher.in_steam(&launcher.rows()[0].clone()));
    triangle(&mut launcher);
    assert!(!launcher.take_steam_request().unwrap().add);
}

#[test]
fn a_second_press_while_one_is_in_flight_is_ignored() {
    let mut launcher = chooser(&[]);
    triangle(&mut launcher);
    launcher.take_steam_request();
    triangle(&mut launcher);
    assert!(launcher.take_steam_request().is_none());
    launcher.set_steam_report("wipeout-pulse-psp", &Report::Added);
    triangle(&mut launcher);
    assert!(!launcher.take_steam_request().unwrap().add);
}

#[test]
fn a_report_updates_the_badge_and_says_what_happened() {
    let mut launcher = chooser(&[]);
    launcher.set_steam_report("wipeout-pulse-psp", &Report::Added);
    let row = launcher.rows()[0].clone();
    assert!(launcher.in_steam(&row));
    assert!(launcher.steam_message_shown());
    launcher.set_steam_report("wipeout-pulse-psp", &Report::Removed);
    assert!(!launcher.in_steam(&row));
    launcher.set_steam_report("wipeout-pulse-psp", &Report::SteamRunning);
    assert!(!launcher.in_steam(&row));
}

#[test]
fn a_result_goes_away_after_a_while() {
    let mut launcher = chooser(&[]);
    launcher.set_steam_report("wipeout-pulse-psp", &Report::Added);
    for _ in 0..SHOWN_FOR {
        launcher.steam_tick();
    }
    assert!(!launcher.steam_message_shown());
}

#[test]
fn the_hint_names_the_action_for_the_focused_card() {
    let add = chooser(&[]).steam_hint().unwrap();
    let remove = chooser(&["wipeout-pulse-psp"]).steam_hint().unwrap();
    assert_ne!(add[0].text, remove[0].text);
    assert!(
        crate::launcher::hints(&chooser(&[]))
            .iter()
            .any(|h| h.press == oag_ui::hints::Press::Button(Button::Triangle))
    );
}

#[test]
fn without_steam_nothing_is_offered() {
    let mut launcher = Launcher::new(vec![row("pulse.chd", Platform::Psp)]).with_cards(
        oag_ui_screens::shell::launcher::cards::Words::default(),
        BTreeMap::new(),
    );
    assert!(launcher.steam_hint().is_none());
    triangle(&mut launcher);
    assert!(launcher.take_steam_request().is_none());
}

#[test]
fn a_title_that_does_not_open_is_not_offered() {
    let broken = Candidate {
        state: State::Unavailable("no".into()),
        ..row("bad.iso", Platform::Psp)
    };
    let mut launcher = Launcher::new(vec![broken])
        .with_cards(
            oag_ui_screens::shell::launcher::cards::Words::default(),
            BTreeMap::new(),
        )
        .with_steam(words(), BTreeSet::new());
    assert!(launcher.steam_hint().is_none());
    triangle(&mut launcher);
    assert!(launcher.take_steam_request().is_none());
}
