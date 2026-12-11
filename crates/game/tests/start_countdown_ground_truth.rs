//! A start with no gantry counts down on the HUD, and one with a gantry does not
//! (`docs/rendering/start-gantry.md`, "A start with no gantry").
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project
//! does not ship; run it with `just test-data`.
//!
//! The cases below capture tick 150 and read the line `race_capture` logs for what
//! it drew, so the gantry is the real scene's answer. [`pictures`] draws the
//! disc's own models and measures them against the original.

use std::path::Path;
use std::process::Command;

const PULSE: &str = "data/images/pulse-psp-eu.chd";
const PURE: &str = "data/images/pure-psp-eu.chd";

/// What the capture of a race on `source` says it drew over the HUD.
fn drawn(case: &str, source: &Path, extra: &[&std::ffi::OsStr]) -> String {
    let scratch = oag_testdata::scratch::dir(case);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .current_dir(root)
        .arg(source)
        .args(["--race", "--no-audio", "--no-soundtrack", "--no-effects"])
        .args(["--size", "480x272", "--ticks", "150"])
        .args(extra)
        .arg("--screenshot")
        .arg(scratch.path().join("start.png"))
        .env("RUST_LOG", "oag_game=debug")
        .env("XDG_CONFIG_HOME", scratch.path().join("config"))
        .env("XDG_STATE_HOME", scratch.path().join("state"))
        .env("XDG_DATA_HOME", scratch.path().join("data"))
        .output()
        .expect("running oag-game");
    let log = String::from_utf8_lossy(&output.stderr).into_owned()
        + &String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{case}: oag-game failed\n{log}");
    let line = log
        .lines()
        .find_map(|line| line.split_once("start countdown at tick 150: "))
        .unwrap_or_else(|| panic!("{case}: no countdown line\n{log}"));
    line.1.trim().to_string()
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and a GPU adapter"]
fn a_circuit_with_a_gantry_has_no_hud_countdown() {
    let Some(pulse) = oag_testdata::image(PULSE) else {
        return;
    };
    assert_eq!(
        drawn("start-gantry", &pulse, &[]),
        "digits false, ring false, drawn false, text None, gantry true"
    );
}

#[test]
#[ignore = "needs the Pulse and Pure images in data/images/ and a GPU adapter"]
fn a_pulse_craft_on_a_pure_circuit_gets_pulses_countdown_art() {
    let (Some(pulse), Some(pure)) = (oag_testdata::image(PULSE), oag_testdata::image(PURE)) else {
        return;
    };
    assert_eq!(
        drawn(
            "start-cross",
            &pure,
            &["--craft-source".as_ref(), pulse.as_os_str()]
        ),
        "digits true, ring true, drawn true, text None, gantry false"
    );
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd and a GPU adapter"]
fn a_pure_race_shows_ready_over_its_rings() {
    let Some(pure) = oag_testdata::image(PURE) else {
        return;
    };
    assert_eq!(
        drawn("start-pure", &pure, &[]),
        "digits false, ring true, drawn true, text Some(\"Ready...\"), gantry false"
    );
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd, the mod examples and a GPU adapter"]
fn a_custom_track_gets_the_hud_countdown() {
    let Some(pulse) = oag_testdata::image(PULSE) else {
        return;
    };
    assert_eq!(
        drawn(
            "start-custom",
            &pulse,
            &[
                "--track-file".as_ref(),
                "assets/mods/examples/hillside/tracks/hillside.track.toml".as_ref()
            ]
        ),
        "digits true, ring true, drawn true, text None, gantry false"
    );
}

mod pictures;
