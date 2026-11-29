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

/// The screen kind and focused row of the state before each opening of `kind`, and of the
/// state after each leaving of it.
fn transitions(run: &Run, kind: &str) -> (Vec<At>, Vec<At>) {
    let kind_of =
        |s: &serde_json::Value| text(s, &["screen", "kind"]).unwrap_or_default().to_string();
    let focus = |s: &serde_json::Value| {
        text(s, &["screen", "focus", "id"])
            .unwrap_or_default()
            .to_string()
    };
    let (mut opened, mut returned) = (Vec::new(), Vec::new());
    for pair in run.states.windows(2) {
        match (kind_of(&pair[0]) == kind, kind_of(&pair[1]) == kind) {
            (false, true) => opened.push((kind_of(&pair[0]), focus(&pair[0]))),
            (true, false) => returned.push((kind_of(&pair[1]), focus(&pair[1]))),
            _ => {}
        }
    }
    (opened, returned)
}

/// Asserts each BACK off `kind` came back to the page and row it was opened from.
fn assert_in_and_out_of(opened: &[At], returned: &[At], kind: &str) {
    assert_eq!(opened, returned, "BACK off {kind} came back somewhere else");
    assert!(
        returned.iter().all(|(page, _)| page == "page"),
        "BACK off {kind} landed on another screen: {returned:?}"
    );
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

/// LOCAL MULTIPLAYER's window layout: BACK pops it to the join screen it was pushed over, with
/// the cursor where it was, by the circle and by the right button; the join screen's START
/// pushes it again.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_window_layout_pops_back_to_the_join_screen() {
    let Some(image) = super::pulse() else {
        return;
    };
    let none = oag_testdata::scratch::dir("drive-screens-layout-mods");
    let mods = none.to_string_lossy().into_owned();
    let run = super::drive_args(
        &image,
        "screens-layout",
        "boot; until screen=window-layout within 300; ticks 30; press circle; \
         until screen=join; ticks 30; press start; until screen=window-layout; ticks 30; \
         click right; until screen=join; ticks 30",
        None,
        &[("OAG_MODS", &mods)],
        &["--players", "2", "--preseat"],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let (opened, returned) = transitions(&run, "window-layout");
    assert_eq!(opened.len(), 2, "{opened:?}");
    assert_eq!(returned.len(), 2, "{returned:?}");
    assert!(
        returned.iter().all(|(kind, _)| kind == "join"),
        "BACK off the layout landed off the join screen: {returned:?}"
    );
    assert_eq!(returned[0], returned[1], "the join screen's cursor moved");
    assert_eq!(
        returned[1], opened[1],
        "BACK off the layout came back to another row of the join screen"
    );
}

/// LOCAL MULTIPLAYER's join screen: BACK with nobody seated pops it to the MULTIPLAYER page with
/// the cursor on LOCAL MULTIPLAYER, by the circle and by the right button.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_join_screen_pops_back_to_local_multiplayer() {
    let Some(image) = super::pulse() else {
        return;
    };
    let run = without_mods(
        &image,
        "screens-join",
        "boot; until stage=menu within 3000; select multiplayer; press cross; \
         until page=multiplayer; select multiplayer_local; press cross; until screen=join; \
         ticks 30; press circle; until screen=page; expect focus=multiplayer_local; ticks 30; \
         press cross; until screen=join; ticks 30; click right; until screen=page; ticks 30",
    );
    assert_in_and_out(&run, "join");
}

/// The race box's Track Select: BACK pops it to the RACE page with the cursor on START, by
/// the circle and by the footer's BACK hint. Ship Select's BACK comes back to Track Select with
/// the cursor on the track that was confirmed.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_selection_screens_pop_back_to_where_they_were_opened() {
    let Some(image) = super::pulse() else {
        return;
    };
    let run = without_mods(
        &image,
        "screens-picker",
        "boot; until stage=menu within 3000; select racebox; press cross; until page=race; \
         select launch_race; press cross; until screen=picker; ticks 30; press circle; \
         until screen=page; expect focus=START; ticks 30; \
         press cross; until screen=picker; ticks 30; draw; click hint circle; \
         until screen=page; ticks 30; \
         press cross; until screen.id=track-select; ticks 30; press down; ticks 20; \
         press cross; until screen.id=ship-select; ticks 30; press circle; \
         until screen.id=track-select; ticks 10",
    );
    let (opened, returned) = transitions(&run, "picker");
    assert_eq!(opened.len(), 3, "{opened:?}");
    assert_eq!(returned.len(), 2, "{returned:?}");
    assert_in_and_out_of(&opened[..2], &returned, "picker");
    // The track confirmed is the track Track Select reopens on.
    let focus_on = |id: &str| {
        (run.states.iter())
            .filter(|s| text(s, &["screen", "id"]) == Some(id))
            .map(|s| {
                text(s, &["screen", "focus", "id"])
                    .unwrap_or_default()
                    .to_string()
            })
            .collect::<Vec<_>>()
    };
    let tracks = focus_on("track-select");
    let confirmed = tracks[..tracks.len() - 1]
        .last()
        .expect("Track Select reported a focus")
        .clone();
    assert_ne!(
        confirmed, tracks[0],
        "the cursor never left the first track"
    );
    assert_eq!(
        tracks.last(),
        Some(&confirmed),
        "Ship Select's BACK came back to another track"
    );
}

/// The Race Campaign: BACK on `Grid Selection` pops it to the main menu with the cursor on the
/// campaign row, by the circle and by the right button; BACK on `Cell Selection` steps back to
/// `Grid Selection` on the tier it opened.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_race_campaign_pops_back_to_the_campaign_row() {
    let Some(image) = super::pulse() else {
        return;
    };
    let run = without_mods(
        &image,
        "screens-campaign",
        "boot; until stage=menu within 3000; select campaign; press cross; \
         until screen=campaign; ticks 30; expect focus=grid0; \
         press cross; until screen.id=cell; ticks 30; press down; ticks 10; press circle; \
         until screen.id=grid; expect focus=grid0; ticks 10; press circle; until screen=page; ticks 30; \
         press cross; until screen=campaign; ticks 30; click right; until screen=page; ticks 30",
    );
    assert_in_and_out(&run, "campaign");
}

/// LAN's host list, after JOIN GAME's Ship Select: BACK pops it to the LAN page with the cursor
/// on JOIN GAME, by the circle and by the right button.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_lan_host_list_pops_back_to_join_game() {
    let Some(image) = super::pulse() else {
        return;
    };
    let to_the_list = "select lan_join; press cross; until screen=picker; ticks 30; \
                       press cross; until screen=join; ticks 30";
    let run = without_mods(
        &image,
        "screens-lan",
        &format!(
            "boot; until stage=menu within 3000; select multiplayer; press cross; \
             until page=multiplayer; select multiplayer_lan; press cross; until page=lan; \
             {to_the_list}; press circle; until screen=page; expect focus=lan_join; ticks 30; \
             {to_the_list}; click right; until screen=page; ticks 30"
        ),
    );
    let (opened, returned) = transitions(&run, "join");
    assert_eq!(opened.len(), 2, "{opened:?}");
    assert!(
        opened.iter().all(|(kind, _)| kind == "picker"),
        "the host list opens off Ship Select: {opened:?}"
    );
    let pages: Vec<At> = (run.states.windows(2))
        .filter(|pair| {
            text(&pair[0], &["screen", "kind"]) == Some("join")
                && text(&pair[1], &["screen", "kind"]) != Some("join")
        })
        .map(|pair| at(&pair[1]))
        .collect();
    assert_eq!(returned.len(), 2, "{returned:?}");
    assert_eq!(
        pages,
        vec![("lan".to_string(), "lan_join".to_string()); 2],
        "BACK off the host list came back somewhere else"
    );
}

/// HD's `Campaign Selection`, ahead of `Grid Selection`: BACK on it pops it to the main menu
/// with the cursor on the campaign row, by the circle and by the right button. BACK on `Grid
/// Selection` steps back to it, not out of the campaign.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hds_campaign_selection_pops_back_to_the_campaign_row() {
    let Some(image) = super::hd() else {
        return;
    };
    let run = without_mods(
        &image,
        "screens-hd-campaign",
        "boot; until stage=menu within 3000; select campaign; press cross; \
         until screen=campaign; ticks 30; expect screen.id=selection; \
         press cross; until screen.id=grid; ticks 20; press circle; \
         until screen.id=selection; ticks 20; press circle; until screen=page; ticks 30; \
         press cross; until screen=campaign; ticks 30; expect screen.id=selection; \
         click right; until screen=page; ticks 30",
    );
    assert_in_and_out(&run, "campaign");
}

/// Pulse PS2's shared Ship Select (`Team SelectionSplit`), the second seat's half: that seat's
/// BACK takes its own confirm back first, then pops the page to Track Select on the confirmed
/// track; the right button pops it too. Track Select's BACK then lands on the RACE page, so
/// no Ship Select is left underneath.
///
/// The right button reaches both halves in one tick, so it does not tell the second seat's
/// route apart; its device (`triangle@1`) does.
#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn the_second_seat_of_the_shared_ship_select_pops_back_to_track_select() {
    let Some(image) = oag_testdata::image("pulse-ps2-eu.chd") else {
        return;
    };
    let none = oag_testdata::scratch::dir("drive-screens-shared-ship-mods");
    let mods = none.to_string_lossy().into_owned();
    let run = super::drive_args(
        &image,
        "screens-shared-ship",
        &format!(
            "{TO_THE_SEATS}; press start; until page=race; ticks 30; select launch_race; \
             press cross; until screen=picker; ticks 30; press down; ticks 20; \
             expect focus=32_Track; press cross; until screen.id=ship-select; ticks 30; \
             press cross@1; ticks 10; press triangle@1; ticks 10; expect screen.id=ship-select; \
             press triangle@1; until screen.id=track-select; expect focus=32_Track; ticks 10; \
             press cross; until screen.id=ship-select; ticks 30; click right; \
             until screen.id=track-select; expect focus=32_Track; ticks 10; press triangle; \
             until screen=page; expect page=race; ticks 10"
        ),
        None,
        &[("OAG_MODS", &mods)],
        &["--players", "2", "--preseat"],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
}
