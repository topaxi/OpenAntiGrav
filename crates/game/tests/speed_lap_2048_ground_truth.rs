//! A 2048 campaign Speed Lap has no lap total: the pause menu's END SESSION ends it, and the
//! run finishes into its records and end pages (`docs/gameplay/race-modes.md`, "Speed lap").
//! Driven through the windowed session (`oag-game --drive`, no window).
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/^speed_lap_2048_ground_truth::/)'
//! ```

use crate::front_end_seed::{PIN, assert_pinned};
use std::path::Path;
use std::process::Command;

use oag_testdata::scratch::{self, TempDir};

/// The XP the profile starts with: past every event's rank requirement.
const XP: u32 = 4_000_000;

/// From launch into the race of `Bridge Speed Lap - Flash`, off the campaign map.
const INTO_THE_EVENT: &str = r#"
    until frontend="Boot Intro Movie" within 600; press start
    until frontend=TitleScreen within 600; press cross
    until frontend=GameModeChoice within 600; press cross
    until frontend=newFEshell within 600; ticks 60
    press down; ticks 20; press down; ticks 20; press down; ticks 20; press down; ticks 20
    until map_event="Bridge Speed Lap - Flash"
    press cross; until event_card=0 within 600; press cross
    until stage=race within 6000
"#;

/// The pause menu's END SESSION, confirmed, and the end pages it must open.
const END_SESSION: &str = r#"
    press start; ticks 60; select pause_quit; press cross; ticks 60
    press left; ticks 5; press cross; until endrace=other within 3000; ticks 60
"#;

const PAUSE_AND_RESUME: &str = "press start; ticks 30; press start; ticks 10";

/// A profile with a medal on every event, so the map reaches the Speed Lap.
fn profile(source: &Path, label: &str) -> TempDir {
    let mut archives = oag_assets::Archives::open(&source.display().to_string(), oag_2048::TITLE)
        .expect("the 2048 archives");
    let bytes = archives.read_name(r"Data\XML\SP.xml").expect("SP.xml");
    let xml = String::from_utf8(bytes).expect("SP.xml is UTF-8");
    let mut records = format!("xp = {XP}\n");
    for name in xml
        .split("<instance ")
        .skip(1)
        .filter_map(|tag| tag.split("name=\"").nth(1)?.split('"').next())
        .filter(|name| !name.to_ascii_lowercase().contains("speed lap"))
    {
        records.push_str(&format!(
            "\n[[campaign]]\ntitle = \"wipeout 2048\"\ncell = \"{}\"\nbest_medal = \"gold\"\n\
             best_points = 3\n",
            name.to_ascii_lowercase()
        ));
    }
    let dir = scratch::dir(label);
    std::fs::create_dir_all(dir.join("config/oag")).expect("the profile directory");
    std::fs::write(dir.join("config/oag/records.toml"), records).expect("the seeded profile");
    dir
}

/// Runs `script` with the autopilot flying on the profile in `dir`, logging its states there.
fn run(source: &Path, dir: &TempDir, script: &str) -> std::process::Output {
    let output = Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(source)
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
        .env(PIN.0, PIN.1)
        .env("RUST_LOG", "info,oag_game=debug")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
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
    output
}

/// Runs `script` with the autopilot flying, and answers the records it left and the log.
fn drive(source: &Path, label: &str, script: &str) -> (toml::Table, String) {
    let dir = profile(source, label);
    let output = run(source, &dir, script);
    let states: Vec<serde_json::Value> = std::fs::read_to_string(dir.join("state.jsonl"))
        .expect("the state log")
        .lines()
        .map(|line| serde_json::from_str(line).expect("a state line is JSON"))
        .collect();
    assert_pinned(&states);
    // The pages are built after the XP is banked, so their XP block has a figure to show.
    let log = String::from_utf8_lossy(&output.stderr);
    let banked = log.find("xp: Bridge Speed Lap - Flash").expect("XP banked");
    let pages = log.find("race finished").expect("the end pages");
    assert!(
        banked < pages,
        "the pages were built before the XP was banked"
    );
    let records =
        std::fs::read_to_string(dir.join("config/oag/records.toml")).expect("the records");
    let records = toml::from_str(&records).expect("the records are TOML");
    (records, log.into_owned())
}

fn speed_lap_row(records: &toml::Table) -> &toml::Table {
    records["records"]
        .as_array()
        .expect("a records list")
        .iter()
        .filter_map(toml::Value::as_table)
        .find(|row| row["mode"].as_str() == Some("speed_lap"))
        .expect("the speed lap's row")
}

fn vita() -> Option<std::path::PathBuf> {
    oag_testdata::exact("data/extracted/vita/PCSF00007")
}

/// The end pages' exit tile, which the cursor opens on, lands back on the map's event.
const LEAVE_THE_PAGES: &str = r#"
    ticks 400; press cross; until stage=frontend within 3000
    expect frontend=newFEshell map_event="Bridge Speed Lap - Flash"
"#;

/// A lap is flown, then the session is ended: the run is finished, its best lap is kept, no
/// session length is filed as a race time, no medal is graded and the pages lead back to the map.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn end_session_finishes_the_run_with_its_best_lap() {
    let Some(source) = vita() else { return };
    let (records, log) = drive(
        &source,
        "speed-lap-2048",
        &format!(
            "{INTO_THE_EVENT}; ticks 4500; {PAUSE_AND_RESUME}; ticks 4500; {PAUSE_AND_RESUME}; \
             {END_SESSION}; {LEAVE_THE_PAGES}"
        ),
    );
    // A pause files no lap: the finish's lap is news.
    assert!(
        log.contains("personal best: lap new true, total new false, medal new false"),
        "{log}"
    );
    // None of the speed lap events authors an objective.
    let graded = records["campaign"]
        .as_array()
        .expect("the campaign rows")
        .iter()
        .filter_map(toml::Value::as_table)
        .find(|row| row["cell"].as_str() == Some("bridge speed lap - flash"));
    assert!(
        graded.is_none_or(|row| !row.contains_key("best_medal")),
        "{graded:?}"
    );
    let row = speed_lap_row(&records);
    assert_eq!(row["last_finished"].as_bool(), Some(true), "{row}");
    assert!(row.contains_key("best_lap_ticks"), "{row}");
    assert!(!row.contains_key("best_total_ticks"), "{row}");
    // END SESSION goes through the pause menu, which counts the run too: the
    // statistics still hold it once.
    let lifetime = &records["lifetime"][0];
    assert_eq!(lifetime["laps"], row["last_laps_completed"], "{lifetime}");
    assert_eq!(
        lifetime["race_ticks"]["speed_lap"], row["last_tick"],
        "{lifetime}"
    );
}

/// Ended before any lap: the pages still open, nothing is timed and no finishing place is paid.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn end_session_before_a_lap_pays_no_place() {
    let Some(source) = vita() else { return };
    let (records, _) = drive(
        &source,
        "speed-lap-2048-early",
        &format!("{INTO_THE_EVENT}; ticks 200; {END_SESSION}"),
    );
    let row = speed_lap_row(&records);
    assert_eq!(row["last_finished"].as_bool(), Some(true), "{row}");
    assert!(!row.contains_key("best_lap_ticks"), "{row}");
    assert!(!row.contains_key("best_total_ticks"), "{row}");
    assert_eq!(records["xp"].as_integer(), Some(i64::from(XP)));
}

/// RESTART from the pause menu keeps the best lap of the run it drops, as the original's does,
/// and no medal or XP; the restarted run is ended at once by nothing, so the records left are
/// the restart's.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn restart_keeps_the_best_lap_and_no_xp() {
    let Some(source) = vita() else { return };
    let dir = profile(&source, "speed-lap-2048-restart");
    let script = format!(
        "{INTO_THE_EVENT}; ticks 4500; press start; ticks 60; select pause_restart; press cross; \
         until page=pause_screen:SpeedPauseRetryConfirm; press up; press cross; \
         until stage=race within 4000; ticks 100"
    );
    run(&source, &dir, &script);
    let records =
        std::fs::read_to_string(dir.join("config/oag/records.toml")).expect("the records");
    let records: toml::Table = toml::from_str(&records).expect("the records are TOML");
    assert!(
        speed_lap_row(&records).contains_key("best_lap_ticks"),
        "the restart dropped the lap: {records:?}"
    );
    assert_eq!(records["xp"].as_integer(), Some(i64::from(XP)));
}

/// The HUD's ghost row names the player once a lap is stored: after RESTART, and after the event
/// is launched again from the map.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_stored_ghost_is_named_on_the_hud_after_a_restart_and_a_relaunch() {
    let Some(source) = vita() else { return };
    let dir = profile(&source, "speed-lap-2048-ghost");
    std::fs::write(
        dir.join("config/oag/settings.toml"),
        "[player]\nname = \"Nyx\"\n",
    )
    .expect("the seeded settings");
    let script = format!(
        "{INTO_THE_EVENT}; ticks 100; expect ghost_row!=Nyx; ticks 4500; press start; ticks 60; \
         select pause_restart; press cross; until page=pause_screen:SpeedPauseRetryConfirm; \
         press up; press cross; until stage=race within 4000; ticks 100; expect ghost_row=Nyx; \
         {END_SESSION}; {LEAVE_THE_PAGES}; press cross; until event_card=0 within 600; \
         press cross; until stage=race within 6000; ticks 100; expect ghost_row=Nyx"
    );
    run(&source, &dir, &script);
}
