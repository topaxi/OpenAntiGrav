//! A locked circuit is listed with its line and never raced, on a profile with every unlock
//! row in force (`docs/formats/pure-campaign.md`, "The race box").

use std::path::Path;

use super::{Run, drive_in, text};

/// The game on `image` over a fresh profile whose `settings.toml` is `settings`.
fn walk(tag: &str, image: &Path, settings: &str, script: &str) -> Run {
    let profile = oag_testdata::scratch::dir(&format!("drive-{tag}"));
    let config = profile.join("config/oag");
    std::fs::create_dir_all(&config).expect("a profile");
    std::fs::write(
        config.join("settings.toml"),
        format!("{settings}\n[dev]\nunlock_everything = false\n"),
    )
    .expect("a settings file");
    let mods = profile.join("no-mods");
    std::fs::create_dir_all(&mods).expect("a mods folder");
    let mods = mods.to_string_lossy().into_owned();
    drive_in(
        profile,
        "state.jsonl",
        image,
        script,
        None,
        &[("OAG_MODS", &mods)],
        &[],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    )
}

const TO_TRACK_SELECT: &str = "boot; until stage=menu within 3000; select racebox; press cross; \
                               until page=race; select launch_race; press cross; \
                               until screen.id=track-select within 600; ticks 30; ";

/// The screen lists `locked`, shows `line` under it and does not confirm it.
fn refused(tag: &str, image: &str, listed: usize, locked: &str, line: &str) {
    let Some(image) = oag_testdata::image(image) else {
        return;
    };
    let script = format!(
        "{TO_TRACK_SELECT}select {locked}; ticks 30; press cross; ticks 60; \
         expect screen.id=track-select"
    );
    let run = walk(tag, &image, "", &script);
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let last = run.last();
    let rows = last["screen"]["rows"].as_array().expect("rows").len();
    assert!(rows >= listed, "locked circuits are listed: {rows}");
    assert_eq!(text(last, &["screen", "focus", "id"]), Some(locked));
    assert_eq!(text(last, &["screen", "footnote"]), Some(line));
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn pulse_lists_a_locked_circuit_and_does_not_race_it() {
    refused(
        "locked-pulse",
        "pulse-psp-eu.chd",
        24,
        "32_Track",
        "EARN 12 POINTS IN GRID 1",
    );
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn pure_lists_a_locked_circuit_and_does_not_race_it() {
    refused(
        "locked-pure",
        "pure-psp-eu.chd",
        12,
        "Sinucit",
        "WIN A MEDAL IN THE ALPHA TOURNAMENT AT VENOM",
    );
}

/// A stored pick that is locked opens the screen on the first open circuit.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_stored_locked_pick_opens_on_an_open_circuit() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let script = format!("{TO_TRACK_SELECT}expect screen.id=track-select");
    let run = walk(
        "locked-stored",
        &image,
        "[race]\ntrack = \"32_Track\"",
        &script,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    assert_eq!(
        text(run.last(), &["screen", "focus", "id"]),
        Some("16_Track")
    );
}
