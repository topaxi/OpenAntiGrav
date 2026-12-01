//! Leaving an event launched off the 2048 campaign map lands back on the map, on the raced
//! event, driven through the windowed session (`oag-game --drive`, no window)
//! (`docs/ui/endrace-2048.md`, "Back to the campaign map").
//!
//! The profile holds a medal on `2048 - Event 1`, so `Event 2` is reached and can be raced:
//! the map opens on `Event 1`, and a return that lost the cursor reads as that.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/^campaign_return_2048_ground_truth::/)'
//! ```

use std::path::Path;
use std::process::Command;

use oag_testdata::scratch::{self, TempDir};

/// From launch to the single-player map.
const TO_MAP: &str = r#"
    until frontend="Boot Intro Movie" within 600; press start
    until frontend=TitleScreen within 600; press cross
    until frontend=GameModeChoice within 600; press cross
    until frontend=newFEshell within 600
"#;

/// From the map on `Event 1` into `Event 2`'s race.
const RACE_EVENT_2: &str = r#"
    press right; ticks 30
    expect map_event="2048 - Event 2"
    press cross; ticks 30; press cross
    until stage=race within 6000
"#;

/// From `Event 2`'s green light to its end pages, with `--autopilot` (a time trial that
/// finishes near sim tick 8530). `ticks` runs unpaced, while `until` holds each tick to real
/// time, so all but the finish is run by `ticks`. A finish that comes earlier than the
/// count is no failure (the end pages wait for a press); a later one only costs real time.
const TO_END_PAGES: &str = "ticks 8400; until endrace=other within 30000";

const BACK_ON_EVENT_2: &str = r#"
    until stage=frontend within 600
    expect frontend=newFEshell map_event="2048 - Event 2"
"#;

/// The pause menu's row `row`, confirmed: the dialog opens with its cross selected.
fn from_pause(row: &str) -> String {
    format!(
        "ticks 120; press start; ticks 60; select {row}; press cross; ticks 60
         press left; ticks 5; press cross; ticks 60"
    )
}

struct Profile(TempDir);

impl Profile {
    fn new(label: &str) -> Self {
        let dir = scratch::dir(label);
        std::fs::create_dir_all(dir.join("config/oag")).expect("the profile directory");
        std::fs::write(
            dir.join("config/oag/records.toml"),
            "[[campaign]]\ntitle = \"wipeout 2048\"\ncell = \"2048 - event 1\"\n\
             best_medal = \"gold\"\nbest_points = 3\n",
        )
        .expect("the seeded medal");
        Self(dir)
    }

    /// Runs `script` against `source`; the drive's own `expect`s are the assertions.
    fn drive(&self, source: &Path, autopilot: bool, script: &str) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_oag-game"));
        command
            .arg(source)
            .args([
                "--no-audio",
                "--no-soundtrack",
                "--no-effects",
                "--no-intro",
            ])
            .args(autopilot.then_some("--autopilot"))
            .args(["--drive", script])
            .arg("--state-log")
            .arg(self.0.join("state.jsonl"))
            .env("XDG_CONFIG_HOME", self.0.join("config"))
            .env("XDG_DATA_HOME", self.0.join("data"))
            .env("XDG_STATE_HOME", self.0.join("state"))
            .env("OAG_TRACKS", self.0.join("no-tracks"))
            .env("OAG_MODS", self.0.join("no-mods"))
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DISPLAY");
        let output = command.output().expect("running oag-game");
        assert!(
            output.status.success(),
            "{:?}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

fn vita() -> Option<std::path::PathBuf> {
    oag_testdata::exact("data/extracted/vita/PCSF00007")
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_end_pages_exit_returns_to_the_map_on_the_raced_event() {
    let Some(source) = vita() else { return };
    // Back from the returned map is the disc's own mode grid, as from the booted one.
    Profile::new("campaign-return-exit").drive(
        &source,
        true,
        &format!(
            "{TO_MAP}{RACE_EVENT_2}
             {TO_END_PAGES}; ticks 90; press cross
             {BACK_ON_EVENT_2}
             ticks 30; press circle; until frontend=GameModeChoice within 300"
        ),
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn escape_on_a_finished_event_returns_to_the_map() {
    let Some(source) = vita() else { return };
    Profile::new("campaign-return-escape").drive(
        &source,
        true,
        &format!(
            "{TO_MAP}{RACE_EVENT_2}
             {TO_END_PAGES}; ticks 90; back
             {BACK_ON_EVENT_2}"
        ),
    );
}

/// Then an event launched from the returned map, which is kept by another path than the booted
/// one, and the cursor follows it.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn quit_after_a_restart_returns_to_the_map() {
    let Some(source) = vita() else { return };
    let restart = from_pause("pause_restart");
    let quit = from_pause("pause_quit");
    Profile::new("campaign-return-restart").drive(
        &source,
        false,
        &format!(
            "{TO_MAP}{RACE_EVENT_2}
             {restart}
             until stage=race within 6000
             {quit}
             {BACK_ON_EVENT_2}
             press left; ticks 30
             expect map_event=\"2048 - Event 1\"
             press cross; ticks 30; press cross
             until stage=race within 6000
             {quit}
             until stage=frontend within 600
             expect frontend=newFEshell map_event=\"2048 - Event 1\""
        ),
    );
}

/// A downloadable campaign's cell carries a campaign cell as Pulse's does: it returns to its
/// own tier map, not to a `Cell Selection` this title has none of.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_downloadable_campaigns_cell_returns_to_its_own_map() {
    let Some(source) = vita() else { return };
    let quit = from_pause("pause_quit");
    Profile::new("campaign-return-tier").drive(
        &source,
        false,
        &format!(
            "{TO_MAP}
             press circle; until frontend=GameModeChoice within 300
             press right; ticks 5; press cross; ticks 90
             press right; ticks 40
             expect frontend=newFEshell map_event=grid0_4_2
             press cross; ticks 30; press cross
             until stage=race within 6000
             {quit}
             until stage=frontend within 600
             expect frontend=newFEshell map_event=grid0_4_2"
        ),
    );
}

/// Omega's 2048 map stands over its campaign chooser: the return puts both back, so Back
/// still goes to the chooser.
#[test]
#[ignore = "needs the decrypted PS4 package pair"]
fn omegas_2048_event_returns_to_the_map_over_its_chooser() {
    let Some(source) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    Profile::new("campaign-return-omega").drive(
        &source,
        false,
        "boot; until stage=menu within 6000
             select campaign; press cross; until screen=campaign within 900
             ticks 30; press cross; until stage=frontend within 600; ticks 60
             press cross; ticks 30; press cross
             until stage=race within 12000
             ticks 120; press start; ticks 60; select pause_quit; press cross
             until stage=frontend within 600
             expect frontend=newFEshell map_event=\"2048 - Event 1\"
             ticks 30; press circle
             until stage=menu within 600
             expect screen=campaign screen.id=selection",
    );
}
