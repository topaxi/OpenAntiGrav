//! The main menu never offers PHOTO MODE, whichever way it was reached: the row belongs to the
//! pause screen over a held race, and a demo, a quit race or a watched recording leaves none.
//!
//! **`#[ignore]`d and never run in CI.** It needs a disc image.

use serde_json::Value;

use super::{Run, drive, drive_args, hd, pulse, text};

/// The ticks a Pulse main menu waits before it starts a demo (`oag_title::demo::Demo::PULSE`).
const IDLE_TICKS: u32 = 60 * 60;

/// A race on Pulse as far as the pause menu.
const TO_THE_RACE: &str = "boot; select racebox; press cross; until page=race; \
     select launch_race; press cross; until screen=picker; press cross; \
     until screen.id=ship-select; press cross; until stage=race within 4000; ticks 120; ";

/// Whether `state` lists a row that fires PHOTO MODE.
fn lists_photo_mode(state: &Value) -> bool {
    state["screen"]["rows"].as_array().is_some_and(|rows| {
        rows.iter()
            .any(|row| text(row, &["action"]) == Some("photo_mode"))
    })
}

/// Asserts the front end's main page was on screen in `run` and no frame of it listed PHOTO MODE.
/// A run that never reached the page proves nothing, so that fails too.
pub(super) fn assert_main_page_has_no_photo_row(run: &Run, tag: &str) {
    let main: Vec<&Value> = run
        .states
        .iter()
        .filter(|state| {
            text(state, &["stage"]) == Some("menu") && text(state, &["page"]) == Some("main")
        })
        .collect();
    assert!(
        main.iter()
            .any(|state| !state["screen"]["rows"].as_array().is_none_or(Vec::is_empty)),
        "{tag}: the main page never reported its rows"
    );
    let offered = main.iter().filter(|state| lists_photo_mode(state)).count();
    assert_eq!(
        offered, 0,
        "{tag}: {offered} main-page states list PHOTO MODE"
    );
}

/// The pause screen over the race lists PHOTO MODE, so the checks below are not vacuous.
fn assert_pause_screen_offers_photo(run: &Run, tag: &str) {
    assert!(
        run.states.iter().any(|state| {
            text(state, &["stage"]) == Some("menu")
                && text(state, &["page"]) != Some("main")
                && lists_photo_mode(state)
        }),
        "{tag}: the pause screen over the race does not list PHOTO MODE"
    );
}

/// An attract demo handed back by a press lands on the main page with no PHOTO MODE row, on
/// the title that shows it after the idle time and on one that the `--demo` flag starts.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_main_menu_after_a_demo_has_no_photo_mode_row() {
    let Some(image) = pulse() else {
        return;
    };
    let run = drive(
        &image,
        "photo-row-demo",
        &format!(
            "boot; ticks {IDLE_TICKS}; until stage=race within 3000; ticks 60; expect demo=running; \
             press start; until stage=menu within 300; expect page=main; ticks 30; expect page=main"
        ),
        None,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    assert_main_page_has_no_photo_row(&run, "pulse demo");
}

/// [`the_main_menu_after_a_demo_has_no_photo_mode_row`] on HD, started by `--demo`. Its main
/// page lists BENCHMARK in every frame: no race is held for it to replace.
#[test]
#[ignore = "needs an HD disc image in data/images/"]
fn the_hd_main_menu_after_a_demo_has_no_photo_mode_row() {
    let Some(image) = hd() else {
        return;
    };
    let run = drive_args(
        &image,
        "photo-row-demo-hd",
        "until stage=race within 3000; ticks 120; expect demo=running; key; \
         until stage=menu within 300; expect page=main; ticks 30; expect page=main",
        None,
        &[],
        &["--demo"],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    assert_main_page_has_no_photo_row(&run, "hd demo");
    let without_benchmark = run
        .states
        .iter()
        .filter(|state| {
            text(state, &["stage"]) == Some("menu") && text(state, &["page"]) == Some("main")
        })
        .filter(|state| {
            !state["screen"]["rows"].as_array().is_some_and(|rows| {
                rows.iter()
                    .any(|row| text(row, &["id"]) == Some("benchmark"))
            })
        })
        .count();
    assert_eq!(
        without_benchmark, 0,
        "main-page states without BENCHMARK after a demo"
    );
}

/// QUIT RACE on the pause screen lands on a main page with no PHOTO MODE row, and so does the
/// same after a visit to photo mode: the row is the pause screen's while the race is held.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_main_menu_after_a_quit_race_has_no_photo_mode_row() {
    let Some(image) = pulse() else {
        return;
    };
    let straight = drive(
        &image,
        "photo-row-quit",
        &format!(
            "{TO_THE_RACE} escape; until stage=menu; ticks 20; select pause_quit; press cross; \
             until page=main within 300; ticks 30"
        ),
        None,
    );
    assert!(
        straight.output.status.success(),
        "{}",
        straight.why_not_success()
    );
    assert_pause_screen_offers_photo(&straight, "quit");
    assert_main_page_has_no_photo_row(&straight, "quit");

    let through_photo = drive(
        &image,
        "photo-row-photo-quit",
        &format!(
            "{TO_THE_RACE} escape; until stage=menu; select photo_mode; press cross; \
             until photo=free within 50; ticks 20; press circle; until photo=none within 50; \
             ticks 20; escape; until stage=menu; ticks 20; select pause_quit; press cross; \
             until page=main within 300; ticks 30"
        ),
        None,
    );
    assert!(
        through_photo.output.status.success(),
        "{}",
        through_photo.why_not_success()
    );
    assert_pause_screen_offers_photo(&through_photo, "photo then quit");
    assert_main_page_has_no_photo_row(&through_photo, "photo then quit");
}
