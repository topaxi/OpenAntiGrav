//! A craft destroyed out of a campaign Race cell takes no medal and records nothing
//! (`docs/gameplay/race-modes.md`, "A destroyed craft records nothing").
//!
//! What is recorded depends on how the race goes, so the drive pins its seed
//! (`front_end_seed::PIN`); `--seed` would not do, as a seeded launch records no result.

use std::path::{Path, PathBuf};

use super::{drive_args, pulse};

/// From the menus to the grid of Pulse's first campaign cell, `grid0_3_1`, a Race.
const TO_THE_GRID: &str = "boot; select campaign; press cross; until screen=campaign within 900; \
     ticks 30; press cross; until focus=grid0_3_1; press cross; \
     until screen.id=ship-select within 900; press cross; until stage=race within 6000; \
     press cross";

/// Well into the third lap, before the line. The screens after the race are built on a worker, and
/// an undrawn drive's ticks outrun it on a busy machine, so the wait for them is long.
const WRECK: &str = "ticks 5400; wreck; \
     until endrace=photo within 60000; \
     until endrace_headline=noposition";

const FINISH: &str = "ticks 7600; until endrace=photo within 60000; ticks 10";

/// Drives the cell with `ending` appended and returns `records.toml` as the game wrote it.
fn records_after(image: &Path, tag: &str, ending: &str) -> String {
    let profile = oag_testdata::scratch::dir(tag);
    // No mod campaigns, or RACE CAMPAIGN opens a picker of them first.
    let no_mods = profile.join("no-mods");
    let run = drive_args(
        image,
        tag,
        &format!("{TO_THE_GRID}; {ending}"),
        None,
        &[
            ("XDG_CONFIG_HOME", profile.to_str().expect("a UTF-8 path")),
            ("OAG_MODS", no_mods.to_str().expect("a UTF-8 path")),
        ],
        &["--autopilot"],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    std::fs::read_to_string(profile.join("oag/records.toml")).expect("the game wrote records.toml")
}

fn nothing_is_recorded(image: &Path, tag: &str) {
    let records = records_after(image, tag, WRECK);
    assert!(
        records.contains("last_finished = false\n"),
        "a wreck is no finish: {records}"
    );
    for wrong in [
        "[[campaign]]",
        "medal",
        "best_total_ticks",
        "best_lap_ticks",
    ] {
        assert!(!records.contains(wrong), "{wrong} recorded: {records}");
    }
    assert!(records.contains("total = 0\n"), "loyalty banked: {records}");
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_destroyed_craft_takes_nothing_from_a_pulse_race_cell() {
    let Some(image) = pulse() else { return };
    nothing_is_recorded(&image, "destroyed-race-psp");
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_destroyed_craft_takes_nothing_from_a_pulse_ps2_race_cell() {
    let Some(image) = oag_testdata::image("pulse-ps2-eu.chd") else {
        return;
    };
    nothing_is_recorded(&image, "destroyed-race-ps2");
}

/// The control: the same race flown to the line records a result, so the tests above are not
/// passing on a race that records nothing anyway.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_same_race_flown_to_the_line_records_a_result() {
    let Some(image) = pulse() else { return };
    let records = records_after(&image, "destroyed-race-control", FINISH);
    assert!(records.contains("[[campaign]]"), "{records}");
    assert!(records.contains("best_total_ticks"), "{records}");
}

/// From the launch of 2048 to the grid of `2048 - Event 1` off the campaign map: pass "finish",
/// elite "win".
const TO_EVENT_1: &str = "until frontend=\"Boot Intro Movie\" within 600; press start; \
     until frontend=TitleScreen within 600; press cross; \
     until frontend=GameModeChoice within 600; press cross; \
     until frontend=newFEshell within 600; expect map_event=\"2048 - Event 1\"; \
     press cross; ticks 30; press cross; until stage=race within 6000; press cross";

pub(super) fn vita() -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/extracted/vita/PCSF00007");
    if path.join("base/PSP2/data.psarc").exists() {
        return Some(path);
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but {} is missing",
        path.display()
    );
    None
}

/// A 2048 craft destroyed mid-event is placed behind the seven survivors: no tier, and its XP
/// is still banked
/// (`docs/ghidra/functions/vita-2048-eu-v104/destroyed-event.md`).
#[test]
#[ignore = "needs the extracted 2048 package"]
fn a_destroyed_2048_craft_fails_the_event_and_is_placed_last() {
    let Some(image) = vita() else { return };
    let tag = "destroyed-race-2048";
    let profile = oag_testdata::scratch::dir(tag);
    let no_mods = profile.join("no-mods");
    let run = drive_args(
        &image,
        tag,
        &format!(
            "{TO_EVENT_1}; ticks 4000; wreck; ticks 400; \
             until endrace=other within 3000; ticks 30"
        ),
        None,
        &[
            ("XDG_CONFIG_HOME", profile.to_str().expect("a UTF-8 path")),
            ("OAG_MODS", no_mods.to_str().expect("a UTF-8 path")),
        ],
        &["--autopilot"],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let records = std::fs::read_to_string(profile.join("oag/records.toml"))
        .expect("the game wrote records.toml");
    assert!(records.contains("last_place = 8\n"), "{records}");
    assert!(
        !records.contains("medal"),
        "the event was passed: {records}"
    );
    assert!(!records.contains("xp = 0\n"), "no XP banked: {records}");
}

/// The same event off Omega's 2048 map: it would pass "finish" if the wreck counted as one.
#[test]
#[ignore = "needs the decrypted PS4 package pair"]
fn a_destroyed_omega_2048_craft_fails_the_event_and_is_placed_last() {
    let Some(image) = super::omega() else { return };
    let tag = "destroyed-race-omega";
    let profile = oag_testdata::scratch::dir(tag);
    let no_mods = profile.join("no-mods");
    let run = drive_args(
        &image,
        tag,
        "boot; select campaign; press cross; until screen=campaign; ticks 20; press cross; \
         until frontend=newFEshell; ticks 20; press cross; ticks 20; press cross; \
         until stage=race within 20000; press cross; ticks 4000; wreck; ticks 700",
        None,
        &[
            ("XDG_CONFIG_HOME", profile.to_str().expect("a UTF-8 path")),
            ("OAG_MODS", no_mods.to_str().expect("a UTF-8 path")),
        ],
        &["--autopilot"],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let records = std::fs::read_to_string(profile.join("oag/records.toml"))
        .expect("the game wrote records.toml");
    assert!(records.contains("last_place = 8\n"), "{records}");
    assert!(
        !records.contains("medal"),
        "the event was passed: {records}"
    );
    assert!(!records.contains("xp = 0\n"), "no XP banked: {records}");
}
