//! A compressed `.vpk` set, the way common packers write one, unpacks once and
//! races, and draws what the stored set draws.
//!
//! **`#[ignore]`d: needs `data/extracted/vita/PCSF00007` and the system `zip`.**
//! The deflated set is built by `scripts/make-test-vpk.sh --deflate` into the
//! test cache and kept there; the unpacked archives (2.3 GB) go with the test.

use std::path::{Path, PathBuf};
use std::process::Command;

fn deflated_set() -> Option<PathBuf> {
    oag_testdata::exact("data/extracted/vita/PCSF00007")?;
    let out = oag_testdata::scratch::cache("vpk-deflated");
    let base = out.join("2048-PCSF00007.vpk");
    // The base is written first, so a run cut short leaves a member missing.
    if !out.join("2048-PCSF00007-dlc2.vpk").is_file() {
        let status = Command::new(oag_testdata::repo_root().join("scripts/make-test-vpk.sh"))
            .args(["--deflate", "1", "--out"])
            .arg(&out)
            .status()
            .expect("scripts/make-test-vpk.sh runs");
        assert!(status.success(), "make-test-vpk.sh: {status}");
    }
    Some(base)
}

/// One headless race from `vpk`, under a profile of its own. The frame and what
/// the run logged.
fn race(vpk: &Path, profile: &Path, png: &Path) -> (Vec<u8>, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_oag-game"));
    command
        .current_dir(profile)
        .arg(vpk)
        .args(["--no-audio", "--race", "--ticks", "120", "--screenshot"])
        .arg(png);
    for variable in [
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
        "XDG_CACHE_HOME",
    ] {
        command.env(variable, profile.join(variable));
    }
    let output = command.output().expect("oag-game runs");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "{log}");
    assert!(log.contains("racing on Wipeout 2048"), "{log}");
    (std::fs::read(png).expect("a frame"), log)
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_deflated_set_unpacks_once_and_races_like_the_stored_one() {
    let (Some(deflated), Some(stored)) = (
        deflated_set(),
        oag_testdata::exact("data/test-vpk/2048-PCSF00007.vpk"),
    ) else {
        return;
    };
    let profile = oag_testdata::scratch::dir("vpk-deflated-race");
    let (first, log) = race(&deflated, &profile, &profile.join("first.png"));
    assert!(log.contains("unpacking 2.3 GB once"), "{log}");
    let (second, log) = race(&deflated, &profile, &profile.join("second.png"));
    assert!(!log.contains("unpacking"), "unpacked again:\n{log}");
    let (plain, _) = race(&stored, &profile, &profile.join("stored.png"));
    assert!(first == plain && second == plain, "the frames differ");
}
