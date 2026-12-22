//! The lifetime statistics hold a run once, however often it was paused: every pause files
//! the run as it stands (so a game closed while paused keeps what was flown), and a later
//! filing of the same run counts only what came since (`docs/tools/compare-page.md`,
//! "`menu-team`").

use std::path::Path;

use super::{drive_args, pulse};

/// From the menus to the grid of Pulse's first campaign cell, `grid0_3_1`, a Race. The drive's
/// seed is pinned: `--seed` would make the run one that records nothing.
const TO_THE_GRID: &str = "boot; select campaign; press cross; until screen=campaign within 900; \
     ticks 30; press cross; until focus=grid0_3_1; press cross; \
     until screen.id=ship-select within 900; press cross; until stage=race within 6000; \
     press cross";

const PAUSE: &str = "escape; until stage=menu; ticks 20";
const RESUME: &str = "select pause_resume; press cross; until stage=race; ticks 30";
const QUIT: &str = "select pause_quit; press cross; ticks 60";
const RESTART: &str =
    "select pause_restart; press cross; until stage=race within 6000; press cross";
const FINISH: &str = "until endrace=photo within 9000; ticks 10";

/// What `records.toml` holds after the script: `(lifetime laps, lifetime single_race ticks,
/// the row's last laps, the row's last ticks)`.
struct Filed {
    laps: i64,
    ticks: i64,
    last_laps: i64,
    last_ticks: i64,
}

fn filed_after(image: &Path, tag: &str, script: &str) -> Filed {
    let profile = oag_testdata::scratch::dir(tag);
    // No mod campaigns, or RACE CAMPAIGN opens a picker of them first.
    let no_mods = profile.join("no-mods");
    let run = drive_args(
        image,
        tag,
        &format!("{TO_THE_GRID}; {script}"),
        None,
        &[
            ("XDG_CONFIG_HOME", profile.to_str().expect("a UTF-8 path")),
            ("OAG_MODS", no_mods.to_str().expect("a UTF-8 path")),
        ],
        &["--autopilot"],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let text = std::fs::read_to_string(profile.join("oag/records.toml"))
        .expect("the game wrote records.toml");
    let records: toml::Table = toml::from_str(&text).expect("the records are TOML");
    let int = |value: &toml::Value| value.as_integer().expect("an integer");
    let lifetime = &records["lifetime"][0];
    let row = &records["records"][0];
    Filed {
        laps: int(&lifetime["laps"]),
        ticks: int(&lifetime["race_ticks"]["single_race"]),
        last_laps: int(&row["last_laps_completed"]),
        last_ticks: int(&row["last_tick"]),
    }
}

/// A single run's statistics are that run: its row's own last reading.
fn assert_once(filed: &Filed, label: &str) {
    assert!(
        filed.last_laps >= 1,
        "{label}: paused too early to tell laps apart"
    );
    assert_eq!(filed.laps, filed.last_laps, "{label}: laps");
    assert_eq!(filed.ticks, filed.last_ticks, "{label}: race ticks");
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_race_paused_once_and_finished_is_counted_once() {
    let Some(image) = pulse() else { return };
    let filed = filed_after(
        &image,
        "lifetime-once",
        &format!("ticks 4000; {PAUSE}; {RESUME}; {FINISH}"),
    );
    assert_once(&filed, "one pause, finish");
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_race_paused_three_times_and_finished_is_counted_once() {
    let Some(image) = pulse() else { return };
    let filed = filed_after(
        &image,
        "lifetime-thrice",
        &format!(
            "ticks 2500; {PAUSE}; {RESUME}; ticks 1500; {PAUSE}; {RESUME}; ticks 1000; \
             {PAUSE}; {RESUME}; {FINISH}"
        ),
    );
    assert_once(&filed, "three pauses, finish");
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_race_paused_and_then_left_is_counted_once() {
    let Some(image) = pulse() else { return };
    let filed = filed_after(
        &image,
        "lifetime-quit",
        &format!("ticks 4000; {PAUSE}; {RESUME}; ticks 500; {PAUSE}; {QUIT}"),
    );
    assert_once(&filed, "paused twice, left");
}

/// A restart is a new run: the statistics hold both, and the new one's filings are not measured
/// from where the old one stood.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_restarted_race_counts_both_runs_whole() {
    let Some(image) = pulse() else { return };
    let first = filed_after(
        &image,
        "lifetime-restart-first",
        &format!("ticks 4000; {PAUSE}; {QUIT}"),
    );
    let both = filed_after(
        &image,
        "lifetime-restart",
        &format!("ticks 4000; {PAUSE}; {RESTART}; ticks 3000; {PAUSE}; {QUIT}"),
    );
    assert_eq!(both.laps, first.laps + both.last_laps, "laps");
    assert_eq!(both.ticks, first.ticks + both.last_ticks, "race ticks");
}
