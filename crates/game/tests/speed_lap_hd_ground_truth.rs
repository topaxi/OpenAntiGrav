//! An HD/Fury campaign Speed Lap ended by the pause menu's END SESSION: the run finishes into its
//! records, its grade, its loyalty and HD's end pages, as the original's does
//! (`docs/ghidra/functions/ps3-hdfury-eu/speed-lap-end.md`). Driven through the windowed session
//! (`oag-game --drive`, no window).
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/^speed_lap_hd_ground_truth::/)'
//! ```

use std::path::{Path, PathBuf};
use std::process::Command;

use oag_testdata::scratch;

/// From the menus into the race of the HD campaign's `grid0_3_2`, a Venom Speed Lap.
const INTO_THE_CELL: &str = "boot; until stage=menu within 3000; select campaign; press cross; \
    until screen=campaign within 900; ticks 30; press right; ticks 10; press cross; ticks 60; \
    press cross; ticks 60; press down; until screen.id=cell focus=grid0_3_2; press cross; \
    until screen.id=ship-select within 900; press cross; until stage=race within 6000";

/// The pause menu's END SESSION and the end pages it must open.
const END_SESSION: &str = "press start; ticks 60; select pause_quit; press cross; \
    until endrace=other within 3000; expect endrace_headline=speedlap; ticks 100";

const PAUSE_AND_RESUME: &str = "press start; ticks 30; press start; ticks 10";

/// From the results page, past the menu, back to the grid on the cell.
const BACK_TO_THE_GRID: &str = "press cross; until endrace_options=ER_RETURN_GRID within 600; \
    ticks 10; expect endrace_option=ER_RETURN_GRID; press cross; \
    until screen.id=cell focus=grid0_3_2 within 600";

/// Runs `script` with the autopilot flying on a fresh profile, and answers the records it left
/// and the log.
fn drive(image: &Path, label: &str, script: &str) -> (toml::Table, String) {
    let dir = scratch::dir(label);
    let output = Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(image)
        .args([
            "--no-audio",
            "--no-soundtrack",
            "--no-effects",
            "--no-intro",
            "--autopilot",
        ])
        .args(["--drive", script])
        .arg("--state-log")
        .arg(dir.join("state.jsonl"))
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("XDG_STATE_HOME", dir.join("state"))
        .env("OAG_TRACKS", dir.join("no-tracks"))
        .env("OAG_MODS", dir.join("no-mods"))
        .env("OAG_OVERRIDES", dir.join("no-overrides"))
        .env("RUST_LOG", "info,oag_game=debug")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .output()
        .expect("running oag-game");
    assert!(
        output.status.success(),
        "{:?}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let records =
        std::fs::read_to_string(dir.join("config/oag/records.toml")).expect("the records");
    let records = toml::from_str(&records).expect("the records are TOML");
    (
        records,
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn row<'a>(
    records: &'a toml::Table,
    list: &str,
    key: &str,
    value: &str,
) -> Option<&'a toml::Table> {
    records
        .get(list)?
        .as_array()?
        .iter()
        .filter_map(toml::Value::as_table)
        .find(|row| row.get(key).and_then(toml::Value::as_str) == Some(value))
}

fn hd() -> Option<PathBuf> {
    oag_testdata::image("hdfury-ps3-eu-dec.iso")
}

/// A lap is flown, then the session is ended: the run is finished, its best lap and the cell's
/// medal are kept, its loyalty is paid and the end pages lead back to the cell.
#[test]
#[ignore = "needs an HD disc image in data/images/"]
fn end_session_finishes_the_run_and_keeps_its_medal() {
    let Some(image) = hd() else { return };
    let (records, log) = drive(
        &image,
        "speed-lap-hd",
        &format!(
            "{INTO_THE_CELL}; ticks 1800; {PAUSE_AND_RESUME}; ticks 1700; {PAUSE_AND_RESUME}; \
             {END_SESSION}; {BACK_TO_THE_GRID}"
        ),
    );
    // Every pause files the run; its lap and medal are still the finish's news.
    assert!(
        log.contains("personal best: lap new true, total new false, medal new true"),
        "{log}"
    );
    let run = row(&records, "records", "mode", "speed_lap").expect("the speed lap's row");
    assert_eq!(run["last_finished"].as_bool(), Some(true), "{run}");
    assert!(run.contains_key("best_lap_ticks"), "{run}");
    assert!(!run.contains_key("best_total_ticks"), "{run}");
    let cell = row(&records, "campaign", "cell", "grid0_3_2").expect("the cell's row");
    assert!(cell.contains_key("best_medal"), "{cell}");
    assert!(cell.contains_key("last_medal"), "{cell}");
    assert!(
        row(&records, "loyalty", "team", "assegai").is_some(),
        "{records}"
    );
}

/// Ended before any lap: the pages still open, nothing is timed and no medal is graded.
#[test]
#[ignore = "needs an HD disc image in data/images/"]
fn end_session_before_a_lap_grades_nothing() {
    let Some(image) = hd() else { return };
    let (records, _) = drive(
        &image,
        "speed-lap-hd-early",
        &format!("{INTO_THE_CELL}; ticks 200; {END_SESSION}; {BACK_TO_THE_GRID}"),
    );
    let run = row(&records, "records", "mode", "speed_lap").expect("the speed lap's row");
    assert_eq!(run["last_finished"].as_bool(), Some(true), "{run}");
    assert!(!run.contains_key("best_lap_ticks"), "{run}");
    let cell = row(&records, "campaign", "cell", "grid0_3_2");
    assert!(
        cell.is_none_or(|cell| !cell.contains_key("best_medal")),
        "{cell:?}"
    );
}
