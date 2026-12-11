//! A race's mesh pipelines asked for by the load are the ones its scene draws with, on a real
//! disc.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not
//! ship. See `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game early_pipelines_ground_truth:: --run-ignored all
//! ```
//!
//! The load asks for the scene's pipelines before the scene is built, from models and a light
//! it reads before the load is done (`docs/architecture/load-time.md`, "Sixteenth round"). A
//! pipeline asked for from a model a later load step still rewrites (Pulse's glow stamp, a
//! material LOD bias set late) is a compile the scene never uses: the scene build's debug line
//! counts both, and these tests hold them equal.

use std::path::Path;

/// `(asked for by the load, of them used by the scene)` off a headless race's log, with
/// `OAG_EARLY_PIPELINES` set to `passes`.
fn early_counts(image: &Path, passes: &str, label: &str) -> (u32, u32) {
    let scratch = oag_testdata::scratch::dir(label);
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(image)
        .args([
            "--race",
            "--no-audio",
            "--no-soundtrack",
            "--size",
            "480x272",
        ])
        .args(["--ticks", "1", "--seed", "7"])
        .arg("--screenshot")
        .arg(scratch.join("frame.png"))
        .env("OAG_EARLY_PIPELINES", passes)
        .env("OAG_PIPELINE_CACHE", "0")
        .env("RUST_LOG", "warn,oag_raceplay=debug")
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"))
        .env("XDG_CACHE_HOME", scratch.join("cache"))
        .output()
        .expect("running oag-game");
    let log = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "oag-game failed:\n{log}");
    let line = log
        .lines()
        .find(|line| line.contains("race scene pipelines:"))
        .unwrap_or_else(|| panic!("no `race scene pipelines` line in:\n{log}"));
    let words: Vec<&str> = line.split_whitespace().collect();
    let at = words
        .iter()
        .position(|word| *word == "asked")
        .expect("the line names what the load asked for");
    let number = |word: &str| -> u32 {
        word.trim_matches(|c: char| !c.is_ascii_digit())
            .parse()
            .unwrap_or_else(|_| panic!("a count in {line}"))
    };
    // `... ; N asked for by the load, M of them used`
    (number(words[at - 1]), number(words[at + 6]))
}

fn every_request_is_used(image: &str, passes: &str, label: &str) {
    let Some(image) = oag_testdata::image(image) else {
        return;
    };
    let (asked, used) = early_counts(&image, passes, label);
    assert!(asked > 0, "the load asked for no pipeline ({passes})");
    assert_eq!(
        used,
        asked,
        "{} of the {asked} pipelines the load asked for ({passes}) went unused: a model or a \
         scope setting changed after the request",
        asked - used
    );
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and a GPU adapter"]
fn pulse_psp_scene_uses_every_pipeline_the_load_asked_for() {
    every_request_is_used(
        "data/images/pulse-psp-eu.chd",
        "all",
        "early-pipelines-pulse",
    );
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn hd_fury_scene_uses_every_pipeline_the_load_asked_for() {
    every_request_is_used(
        "data/images/hdfury-ps3-eu-dec.iso",
        "all",
        "early-pipelines-hd",
    );
}

/// The craft pass alone, which asks from the circuit's staging on, long before the load ends.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn hd_fury_craft_pass_asks_for_what_the_scene_uses() {
    every_request_is_used(
        "data/images/hdfury-ps3-eu-dec.iso",
        "craft",
        "early-pipelines-hd-craft",
    );
}
