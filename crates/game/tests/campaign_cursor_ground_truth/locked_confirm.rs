//! What `Confirm` on a locked tile of `Grid Selection` sounds like. HD/Fury's plays nothing:
//! the screen turns its redirect off, so no cue answers the press, where an open tile's Confirm
//! accepts and `Back` from a locked one rejects
//! (`docs/ghidra/functions/ps3-hdfury-eu/race-campaign.md`, "`Grid Selection`'s own gate").
//! Pulse's locked tile keeps the refused cue.

use std::path::Path;

use super::{OPEN_DIRECT, Profile, Value, last_campaign};

/// The cues a run started, oldest first, and where it ended.
fn cues(profile: &Profile, image: &Path, script: &str, log: &str) -> (Vec<String>, String) {
    let (states, stderr): (Vec<Value>, String) =
        profile.run(image, script, log, &profile.0.join("no-mods"), &[]);
    let cues = stderr
        .lines()
        .filter_map(|line| line.split_once("menu sound: "))
        .filter_map(|(_, rest)| rest.split_once(" (started"))
        .map(|(cue, _)| cue.to_string())
        .collect();
    (cues, last_campaign(&states).0)
}

/// A fresh profile with every unlock row in force.
fn locked_profile(tag: &str) -> Profile {
    let profile = Profile::fresh(tag);
    let dir = profile.0.join("config/oag");
    std::fs::create_dir_all(&dir).expect("a config directory");
    std::fs::write(
        dir.join("settings.toml"),
        "[dev]\nunlock_everything = false\n",
    )
    .expect("settings.toml");
    profile
}

/// `head` then `tail`, as one run of a fresh profile of its own.
fn walk(tag: &str, image: &Path, head: &str, tail: &str) -> (Vec<String>, String) {
    cues(
        &locked_profile(&format!("confirm-{tag}")),
        image,
        &format!("{head}{tail}"),
        "states.jsonl",
    )
}

/// The cues `tail` added to what `head` alone starts.
fn added(tag: &str, image: &Path, head: &str, tail: &str) -> (Vec<String>, String) {
    let (before, _) = walk(&format!("{tag}-head"), image, head, "");
    let (after, level) = walk(tag, image, head, tail);
    assert_eq!(after[..before.len()], before[..], "{tag}: the walk differs");
    assert!(!before.is_empty(), "{tag}: no cue was logged at all");
    (after[before.len()..].to_vec(), level)
}

const CONFIRM: &str = "press cross; ticks 20";
const BACK: &str = "press circle; ticks 20";

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn a_locked_hd_grid_confirm_is_silent() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    // `Campaign Selection` opens on Fury, `HD` one press right of it. Each campaign's second
    // tile waits for its first grid's points.
    for (campaign, to_it, first) in [
        ("fury", "expect focus=FE_RC_FURY; ", 8),
        ("hd", "press right; ticks 3; expect focus=FE_RC_HD; ", 0),
    ] {
        let open = format!(
            "{OPEN_DIRECT}; expect screen.id=selection; {to_it}press cross; \
             until screen.id=grid; expect focus=grid{first}; ticks 3; "
        );
        let second = first + 1;
        let locked = format!("{open}press down; ticks 3; expect focus=grid{second}; ticks 3; ");

        let (cues, level) = added(&format!("{campaign}-locked"), &image, &locked, CONFIRM);
        assert_eq!(
            cues,
            Vec::<String>::new(),
            "{campaign}: a locked tile answered Confirm"
        );
        assert_eq!(level, "grid", "{campaign}: a locked tile opened");

        let (cues, level) = added(&format!("{campaign}-open"), &image, &open, CONFIRM);
        assert_eq!(cues, ["MenuAccept"], "{campaign}: an open tile's Confirm");
        assert_eq!(level, "cell", "{campaign}");

        let (cues, _) = added(&format!("{campaign}-back"), &image, &locked, BACK);
        assert_eq!(cues, ["MenuDecline"], "{campaign}: Back from a locked tile");
    }
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_locked_pulse_grid_confirm_still_declines() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let locked = format!("{OPEN_DIRECT}; ticks 10; press right; ticks 5; expect focus=grid1; ");
    let (cues, level) = added("pulse-locked", &image, &locked, CONFIRM);
    assert_eq!(cues, ["MenuDecline"], "Pulse's locked tile");
    assert_eq!(level, "grid");
}
