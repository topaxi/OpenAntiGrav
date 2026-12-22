//! A 2048 campaign event whose medal a pause has already filed still reveals what it unlocks on
//! the way back to the map. Driven through the windowed session (`oag-game --drive`, no window):
//! `2049 - Event 3-3` is an Eliminator passed at 15 points that opens a craft.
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
fn profile(source: &Path) -> TempDir {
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
    let dir = scratch::dir("unlock-cards-pause-2048");
    std::fs::create_dir_all(dir.join("config/oag")).expect("the profile directory");
    std::fs::write(dir.join("config/oag/records.toml"), records).expect("the seeded profile");
    dir
}

/// A pause after the pass is met files the medal before the finish does: the craft it opens is
/// still announced over the map.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_pass_a_pause_filed_still_shows_its_unlock_card() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let dir = profile(&source);
    // The autopilot fires nothing itself, and its lap points alone fall short of the pass.
    let fire = "ticks 190; press square; ".repeat(36);
    let script = format!(
        "{INTO_THE_EVENT}; {fire} ticks 4200; press start; ticks 30; press start; ticks 30; \
         until endrace=other within 3000; ticks 400; press cross; until stage=frontend within 3000; \
         ticks 100"
    );
    let output = Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(&source)
        .args([
            "--no-audio",
            "--no-soundtrack",
            "--no-effects",
            "--no-intro",
            "--autopilot",
        ])
        .args(["--drive", &script])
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
    assert_eq!(
        states.last().and_then(|state| state["frontend"].as_str()),
        Some("Unlocks2048"),
        "no unlock card over the map"
    );
    // Without this the run proves nothing: a pass met only after the pause shows its card
    // whatever baseline the finish takes.
    let log = String::from_utf8_lossy(&output.stderr);
    assert!(
        log.contains("unlocks: a pause had filed Some(Bronze)"),
        "no pass was filed before the finish, or the finish took its baseline elsewhere"
    );
}
