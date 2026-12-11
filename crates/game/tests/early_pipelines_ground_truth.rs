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
//! The load asks for HD's craft and weapon pipelines from the circuit's staging on, before the
//! scene is built (`docs/architecture/load-time.md`, "Sixteenth round"). A pipeline asked for
//! from a model a later load step still rewrites (Pulse's glow stamp and hull lights, a material
//! LOD bias set late) is a compile the scene never uses: the scene build's debug line counts
//! both, and these tests hold them equal. Where the persisted pipeline cache began warm the load
//! asks for none: its compiles would be reads, and its requests only take cores from the load.

use std::path::Path;

/// `(asked for by the load, of them used by the scene)` off a headless race's log, its files
/// under `scratch`; `pipeline_cache` is `OAG_PIPELINE_CACHE`.
fn early_counts(image: &Path, scratch: &Path, pipeline_cache: &str) -> (u32, u32) {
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
        .env("OAG_PIPELINE_CACHE", pipeline_cache)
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
    (number(words[at - 1]), number(words[at + 5]))
}

/// Every pipeline the load asked for is one the scene used; `asks` says whether the load asks
/// for any on this title.
fn every_request_is_used(image: &str, asks: bool, label: &str) {
    let Some(image) = oag_testdata::image(image) else {
        return;
    };
    let scratch = oag_testdata::scratch::dir(label);
    let (asked, used) = early_counts(&image, &scratch, "0");
    assert_eq!(asked > 0, asks, "the load asked for {asked} pipelines");
    assert_eq!(
        used,
        asked,
        "{} of the {asked} pipelines the load asked for went unused: a model or a scope setting \
         changed after the request",
        asked - used
    );
}

/// HD's hulls, shells and weapon bodies are final once read, so the load asks for them.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn hd_fury_scene_uses_every_pipeline_the_load_asked_for() {
    every_request_is_used(
        "data/images/hdfury-ps3-eu-dec.iso",
        true,
        "early-pipelines-hd",
    );
}

/// Pulse on the PSP stamps its hulls into the glow mask and lights them after the load reads
/// them, so the load asks for nothing; asking anyway would be compiles the scene never uses.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and a GPU adapter"]
fn pulse_psp_load_asks_for_no_pipeline_its_scene_would_not_use() {
    every_request_is_used(
        "data/images/pulse-psp-eu.chd",
        false,
        "early-pipelines-pulse",
    );
}

/// A first launch with a persisted pipeline cache begins cold and asks; it saves the cache on
/// exit, so the second launch begins warm and asks for nothing.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn hd_fury_load_asks_only_while_the_pipeline_cache_is_cold() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("early-pipelines-hd-warm");
    let (asked, used) = early_counts(&image, &scratch, "1");
    assert!(
        asked > 0,
        "a cold cache: the load asked for {asked} pipelines"
    );
    assert_eq!(used, asked);
    let (asked, _) = early_counts(&image, &scratch, "1");
    assert_eq!(
        asked, 0,
        "a warm cache: the load asked for {asked} pipelines"
    );
}
