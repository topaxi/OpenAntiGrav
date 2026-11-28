//! Every screen over the menus is an entry on the activity stack (ADR-0104): opening one pushes
//! it, and BACK, by pad or by the pointer, pops it to the exact page and row it was opened from.
//! One test per screen, each going in and out twice: once by the pad's Back, once by the
//! pointer's (the footer's BACK hint where the screen draws one, else the right button).

use super::{Run, drive_with, text};

/// Runs `script` with no mods but the built-in ones, so no mod's row moves the menus.
fn without_mods(image: &std::path::Path, tag: &str, script: &str) -> Run {
    let none = oag_testdata::scratch::dir(&format!("drive-{tag}-mods"));
    let mods = none.to_string_lossy().into_owned();
    let run = drive_with(image, tag, script, None, &[("OAG_MODS", &mods)]);
    assert!(run.output.status.success(), "{}", run.why_not_success());
    run
}

/// A page and the id of the row focused on it.
type At = (String, String);

fn at(state: &serde_json::Value) -> At {
    (
        text(state, &["page"]).unwrap_or_default().to_string(),
        text(state, &["screen", "focus", "id"])
            .unwrap_or_default()
            .to_string(),
    )
}

/// Asserts the screen `kind` was opened twice and each BACK off it came back to the page and row
/// it was opened from: the last state before each opening against the first after each leaving.
fn assert_in_and_out(run: &Run, kind: &str) {
    let on = |s: &serde_json::Value| text(s, &["screen", "kind"]) == Some(kind);
    let (mut opened, mut returned) = (Vec::<At>::new(), Vec::<At>::new());
    for pair in run.states.windows(2) {
        match (on(&pair[0]), on(&pair[1])) {
            (false, true) => opened.push(at(&pair[0])),
            (true, false) => returned.push(at(&pair[1])),
            _ => {}
        }
    }
    assert_eq!(opened.len(), 2, "{kind} opened from {opened:?}");
    assert_eq!(opened, returned, "BACK off {kind} came back somewhere else");
}

/// Wipeout Pure's SINGLE PLAYER chain: BACK on its first screen pops it to the main menu with
/// the cursor on the row that opened it, by the triangle (Pure's Back) and by the right button
/// (the chain's footer draws no BACK hint).
/// A step into the chain and back stays inside the chain.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn pure_single_player_pops_back_to_the_row_that_opened_it() {
    let Some(image) = oag_testdata::image("pure-psp-eu.chd") else {
        return;
    };
    let run = without_mods(
        &image,
        "screens-pure-chain",
        "boot; until stage=menu within 3000; select campaign; press cross; \
         until screen=pure-chain; expect screen.id=mode; ticks 20; press down; ticks 10; expect focus!=\"SINGLE RACE\"; press cross; \
         until screen.id!=mode; press triangle; until screen.id=mode; \
         press triangle; until screen=page; ticks 10; \
         press cross; until screen=pure-chain; ticks 10; click right; \
         until screen=page; ticks 10",
    );
    assert_in_and_out(&run, "pure-chain");
}

/// The LOCAL MULTIPLAYER boot `--players 2 --preseat` makes: the window layout screen with two
/// people seated, its cursor taken to START, and START opening the seat assignment.
const TO_THE_SEATS: &str = "boot; until screen=window-layout within 300; ticks 30; \
     press down; ticks 10; press down; ticks 10; press down; ticks 10; \
     expect focus=start; press cross; until screen=seat-assign within 300; ticks 60";

/// LOCAL MULTIPLAYER's seat assignment: BACK pops it to the window layout screen with the
/// cursor on START, by the circle and by the right button.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_seat_assignment_pops_back_to_the_layout_on_its_start_row() {
    let Some(image) = super::pulse() else {
        return;
    };
    let none = oag_testdata::scratch::dir("drive-screens-seats-mods");
    let mods = none.to_string_lossy().into_owned();
    let run = super::drive_args(
        &image,
        "screens-seats",
        &format!(
            "{TO_THE_SEATS}; press circle; until screen=window-layout; ticks 30; \
             press cross; until screen=seat-assign; ticks 60; click right; \
             until screen=window-layout; ticks 30"
        ),
        None,
        &[("OAG_MODS", &mods)],
        &["--players", "2", "--preseat"],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    assert_in_and_out(&run, "seat-assign");
}
