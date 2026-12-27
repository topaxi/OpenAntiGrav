//! The race pipelines the menus compile ahead are the ones a race asks for, on real discs.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not
//! ship. See `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game ahead_pipelines_ground_truth:: --run-ignored all
//! ```
//!
//! What the menus compile is recorded in each title's `race_pipelines.tsv`
//! (`docs/architecture/load-time.md`, "A race's shaders compile while the player is in the
//! menus"). A race that asks for one the recording lacks still draws, it only compiles that one in
//! its load, so nothing but these tests notices a recording that a shader, a material rule or a
//! pipeline's state has outgrown.

use std::path::Path;
use std::process::Command;

use oag_mesh_render::mesh_render::recorded::{Recording, circuit_name};

fn game(source: &Path, scratch: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_oag-game"));
    command
        .arg(source)
        .args(["--no-audio", "--no-soundtrack", "--seed", "7"])
        .args(["--size", "480x272"])
        .env("OAG_PIPELINE_CACHE", "0")
        .env("OAG_MODS", scratch.join("mods"))
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"))
        .env("XDG_CACHE_HOME", scratch.join("cache"));
    command
}

/// Races one circuit in `mode` as `scripts/record-race-pipelines.py` does, and holds what it
/// asks for against the title's recording of races of `kind`.
fn the_recording_holds_what_a_race_asks_for(
    title: &oag_title::Title,
    source: &str,
    (circuit, mode, kind): (&str, &str, &str),
    label: &str,
) {
    let Some(source) = oag_testdata::image(source) else {
        return;
    };
    let scratch = oag_testdata::scratch::dir(label);
    let asked = scratch.join("asked");
    let output = game(&source, &scratch)
        .args(["--race", "--ticks", "1", "--track", circuit])
        .args(["--mode", mode, "--msaa", "4x"])
        .args(["--circuit-lighting", "simplified"])
        .arg("--screenshot")
        .arg(scratch.join("frame.png"))
        .env("OAG_RECORD_PIPELINES", &asked)
        .output()
        .expect("running oag-game");
    let log = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "oag-game failed:\n{log}");
    let asked: Vec<String> = std::fs::read_to_string(&asked)
        .expect("the run writes what it asked for")
        .lines()
        .map(str::to_string)
        .collect();
    assert!(asked.len() > 20, "a race asks for dozens: {}", asked.len());
    // Only a title that authors spot lamps keeps their code (`Scope::spot_lamps`).
    assert_eq!(
        asked.iter().any(|line| line.contains("spot_lamps=0")),
        !title.looks.spot_lamps.applies_everywhere(),
        "{circuit}: the race's pipelines compile the lamps out exactly where none can reach"
    );
    let recording = Recording::parse(title.race_pipelines.expect("a recorded title"));
    let missing = recording.missing(kind, &circuit_name(circuit, kind), &asked);
    assert!(
        missing.is_empty(),
        "{} of the {} pipelines a race on {circuit} asks for are not in the recording, so no menu \
         compiles them: run scripts/record-race-pipelines.py for {}\n{}",
        missing.len(),
        asked.len(),
        title.name,
        missing.join("\n")
    );
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and a GPU adapter"]
fn pulse_psp_race() {
    the_recording_holds_what_a_race_asks_for(
        oag_pulse::TITLE,
        "data/images/pulse-psp-eu.chd",
        (r"Data\Environments\16_Track\track.vex", "single_race", ""),
        "ahead-pulse",
    );
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd and a GPU adapter"]
fn pulse_ps2_race() {
    the_recording_holds_what_a_race_asks_for(
        oag_pulse::TITLE,
        "data/images/pulse-ps2-eu.chd",
        (
            r"Data\Environments\16_Track\track.vex",
            "single_race",
            "#ps2",
        ),
        "ahead-pulse-ps2",
    );
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd and a GPU adapter"]
fn pure_race() {
    the_recording_holds_what_a_race_asks_for(
        oag_pure::TITLE,
        "data/images/pure-psp-eu.chd",
        (
            r"Data\Environments\01_Vineta_K\track.vex",
            "single_race",
            "",
        ),
        "ahead-pure",
    );
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn hd_fury_race() {
    the_recording_holds_what_a_race_asks_for(
        oag_hd::TITLE,
        "data/images/hdfury-ps3-eu-dec.iso",
        (r"Data\Environments\03_Track\track.vex", "single_race", ""),
        "ahead-hd",
    );
}

/// A circuit with spot lamps: its pipelines keep the lamps in, unlike `03_Track`'s.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn hd_fury_race_on_a_circuit_with_spot_lamps() {
    the_recording_holds_what_a_race_asks_for(
        oag_hd::TITLE,
        "data/images/hdfury-ps3-eu-dec.iso",
        (
            r"Data\Environments\Talons_Junction\track.vex",
            "single_race",
            "",
        ),
        "ahead-hd-talons",
    );
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn hd_fury_zone_race() {
    the_recording_holds_what_a_race_asks_for(
        oag_hd::TITLE,
        "data/images/hdfury-ps3-eu-dec.iso",
        (r"Data\Environments\03_Track\track.vex", "zone", "#zone"),
        "ahead-hd-zone",
    );
}

#[test]
#[ignore = "needs data/images/omega-ps4-eu.pkg and a GPU adapter"]
fn omega_race() {
    the_recording_holds_what_a_race_asks_for(
        oag_omega::TITLE,
        "data/images/omega-ps4-eu.pkg",
        (
            r"Data\Environments\01_Vineta_K\track.vex",
            "single_race",
            "",
        ),
        "ahead-omega",
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007 and a GPU adapter"]
fn wo2048_race() {
    the_recording_holds_what_a_race_asks_for(
        oag_2048::TITLE,
        "data/extracted/vita/PCSF00007",
        (
            r"Data\art\published\environments\altima\track.vex",
            "single_race",
            "",
        ),
        "ahead-2048",
    );
}

/// The player's path at the default settings: once the menus have compiled what they planned, the
/// race the menus launch compiles nothing and waits for nothing.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and a GPU adapter"]
fn a_race_after_the_menus_compiles_nothing() {
    let Some(source) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("ahead-drive");
    let output = game(&source, &scratch)
        .args(["--no-intro", "--drive"])
        .arg(
            "boot; until pipelines_ahead=busy within 600; until pipelines_ahead=idle within 20000; \
             select racebox; press cross; until page=race; select launch_race; press cross; \
             until screen=picker; press cross; until screen.id=ship-select; ticks 5; \
             until pipelines_ahead=idle within 20000; press cross; until stage=race within 6000; \
             ticks 1; quit",
        )
        .env("OAG_PIPELINES_AHEAD", "1")
        .env("RUST_LOG", "warn,oag_raceplay=debug")
        .output()
        .expect("running oag-game");
    let log = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "oag-game failed:\n{log}");
    for expected in [
        "planned in the menus: 0 not begun, 0 still compiling",
        "(0 distinct built)",
    ] {
        assert!(log.contains(expected), "no `{expected}` in:\n{log}");
    }
}
