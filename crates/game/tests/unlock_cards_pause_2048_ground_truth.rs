//! What a paused 2048 campaign event keeps once its pass is met: nothing before the race ends,
//! so QUIT and RESTART drop the medal, XP, unlock card and records row, and a resumed race
//! files and shows them at its finish
//! (`docs/ghidra/functions/vita-2048-eu-v104/pause-quit.md`). Driven through the windowed
//! session (`oag-game --drive`, no window): `2049 - Event 3-3` is an Eliminator passed at 15
//! points that opens a craft.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/^unlock_cards_pause_2048_ground_truth::/)'
//! ```

use std::path::Path;
use std::process::Command;

use oag_testdata::scratch::{self, TempDir};

const EVENT: &str = "2049 - event 3-3";

/// The race seed, one whose field leaves the player 15 points before the race is over.
const SEED: &str = "2";

/// From launch into the race of the event, off the campaign map.
const INTO_THE_EVENT: &str = r#"
    until frontend="Boot Intro Movie" within 600; press start
    until frontend=TitleScreen within 600; press cross
    until frontend=GameModeChoice within 600; press cross
    until frontend=newFEshell within 600; ticks 60
    press right; ticks 20; press down; ticks 20; press up; ticks 20
    press right; ticks 20; press up; ticks 20; press right; ticks 20
    until map_event="2049 - Event 3-3"
    press cross; until event_card=0 within 600; press cross
    until stage=race within 6000
"#;

/// A medal on every other event, so the map reaches this one and only its pass is new.
fn profile(source: &Path, label: &str) -> TempDir {
    let mut archives = oag_assets::Archives::open(&source.display().to_string(), oag_2048::TITLE)
        .expect("the 2048 archives");
    let bytes = archives.read_name(r"Data\XML\SP.xml").expect("SP.xml");
    let xml = String::from_utf8(bytes).expect("SP.xml is UTF-8");
    let mut records = String::from("xp = 4000000\n");
    for name in xml
        .split("<instance ")
        .skip(1)
        .filter_map(|tag| tag.split("name=\"").nth(1)?.split('"').next())
        .map(str::to_ascii_lowercase)
        .filter(|name| name != EVENT)
    {
        records.push_str(&format!(
            "\n[[campaign]]\ntitle = \"wipeout 2048\"\ncell = \"{name}\"\nbest_medal = \"gold\"\n\
             best_points = 3\n"
        ));
    }
    let dir = scratch::dir(label);
    std::fs::create_dir_all(dir.join("config/oag")).expect("the profile directory");
    std::fs::write(dir.join("config/oag/records.toml"), records).expect("the seeded profile");
    dir
}

/// The XP the profile starts with: past every event's rank requirement.
const XP: i64 = 4_000_000;

/// Flies the event until the pass is met; the autopilot fires nothing itself, and its lap points
/// alone fall short of the pass.
fn to_the_pass() -> String {
    let fire = "ticks 190; press square; ".repeat(36);
    format!("{INTO_THE_EVENT}; {fire} until event_medal=bronze within 4200; press start; ticks 30")
}

/// Drives `script`, and answers the last state line, the records left and the log.
fn drive(source: &Path, label: &str, script: &str) -> (serde_json::Value, toml::Table, String) {
    let dir = profile(source, label);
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
        .env("OAG_TEST_RACE_SEED", SEED)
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
    let states: Vec<serde_json::Value> = std::fs::read_to_string(dir.join("state.jsonl"))
        .expect("the state log")
        .lines()
        .map(|line| serde_json::from_str(line).expect("a state line is JSON"))
        .collect();
    assert!(
        states
            .iter()
            .filter(|state| state["stage"] == "race")
            .all(|state| state["race_seed"] == SEED),
        "the race did not run on seed {SEED}"
    );
    let log = String::from_utf8_lossy(&output.stderr).into_owned();
    // Without this a run proves nothing: the pause has to come after the pass.
    assert!(
        log.contains("medal met so far Some(Bronze)"),
        "the pass was not met when the pause was taken\n{log}"
    );
    let records =
        std::fs::read_to_string(dir.join("config/oag/records.toml")).expect("the records");
    (
        states.last().cloned().expect("a state"),
        toml::from_str(&records).expect("the records are TOML"),
        log,
    )
}

fn rows<'a>(records: &'a toml::Table, list: &str) -> impl Iterator<Item = &'a toml::Table> {
    records
        .get(list)
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_table)
}

/// Nothing of the run is kept, and the map is back with no unlock card over it.
fn assert_nothing_kept(last: &serde_json::Value, records: &toml::Table) {
    assert_eq!(last["frontend"].as_str(), Some("newFEshell"), "{last}");
    assert!(
        rows(records, "campaign")
            .all(|row| row["cell"].as_str() != Some(EVENT) || !row.contains_key("best_medal")),
        "the medal was kept"
    );
    assert_eq!(records["xp"].as_integer(), Some(XP), "XP was paid");
    assert!(
        rows(records, "records").next().is_none(),
        "a records row was kept: {records:?}"
    );
}

fn vita() -> Option<std::path::PathBuf> {
    oag_testdata::exact("data/extracted/vita/PCSF00007")
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_quit_after_the_pass_keeps_nothing() {
    let Some(source) = vita() else { return };
    let (last, records, _) = drive(
        &source,
        "pause-quit-2048",
        &format!(
            "{}; select pause_quit; press cross; until page=pause_screen:PauseQuitConfirm; \
             press up; press cross; until stage=frontend frontend=newFEshell; ticks 100",
            to_the_pass()
        ),
    );
    assert_nothing_kept(&last, &records);
}

/// The restarted race is left at once, so what the profile holds is what the restart kept.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_restart_after_the_pass_keeps_nothing() {
    let Some(source) = vita() else { return };
    let (last, records, _) = drive(
        &source,
        "pause-restart-2048",
        &format!(
            "{}; select pause_restart; press cross; until page=pause_screen:PauseRetryConfirm; \
             press up; press cross; until stage=race within 4000; ticks 200; press start; \
             ticks 30; select pause_quit; press cross; \
             until page=pause_screen:PauseQuitConfirm; press up; press cross; \
             until stage=frontend frontend=newFEshell; ticks 100",
            to_the_pass()
        ),
    );
    // The second pause saw a fresh race: it had met nothing.
    assert_nothing_kept(&last, &records);
}

/// A pause and a resume file nothing early; the finish then files the pass and shows the card.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_resumed_pass_is_filed_at_the_finish_and_shows_its_card() {
    let Some(source) = vita() else { return };
    let (last, records, _) = drive(
        &source,
        "unlock-cards-pause-2048",
        &format!(
            "{}; press start; ticks 30; until endrace=other within 3000; ticks 400; press cross; \
             until stage=frontend within 3000; ticks 100",
            to_the_pass()
        ),
    );
    assert_eq!(
        last["frontend"].as_str(),
        Some("Unlocks2048"),
        "no unlock card over the map"
    );
    assert!(
        rows(&records, "campaign")
            .any(|row| row["cell"].as_str() == Some(EVENT) && row.contains_key("best_medal")),
        "the finish filed no medal"
    );
    assert!(records["xp"].as_integer() > Some(XP), "no XP at the finish");
}
