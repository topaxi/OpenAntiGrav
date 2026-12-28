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

use oag_display::display::Water;
use oag_mesh_render::mesh_render::recorded::{Recording, Variant, circuit_name};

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

/// The settings file a race of `variant` reads, `profile` the title's render-profile table.
fn write_settings(scratch: &Path, profile: &str, variant: Variant) {
    let folder = scratch.join("config").join("oag");
    std::fs::create_dir_all(&folder).expect("a config folder");
    let settings = format!(
        "[render_profiles.\"{profile}\"]\nwater = \"{}\"\n[graphics]\nown_shield = {}\n",
        variant.water.name(),
        variant.own_shield,
    );
    std::fs::write(folder.join("settings.toml"), settings).expect("writing the settings");
}

const BASE: Variant = Variant {
    water: Water::Original,
    foliage_depth: false,
    own_shield: false,
};

const EVERY: Variant = Variant {
    water: Water::Enhanced,
    foliage_depth: true,
    own_shield: true,
};

/// Races one circuit in `mode` as `scripts/record-race-pipelines.py` does, and holds what it
/// asks for against the title's recording of races of `kind`.
fn the_recording_holds_what_a_race_asks_for(
    title: &oag_title::Title,
    source: &str,
    (circuit, mode, kind): (&str, &str, &str),
    (profile, variant): (&str, Variant),
    label: &str,
) {
    let Some(source) = oag_testdata::image(source) else {
        return;
    };
    let scratch = oag_testdata::scratch::dir(label);
    let asked = scratch.join("asked");
    write_settings(&scratch, profile, variant);
    let sort = if variant.foliage_depth {
        "depth"
    } else {
        "original"
    };
    let output = game(&source, &scratch)
        .args(["--race", "--ticks", "1", "--track", circuit])
        .args(["--mode", mode, "--msaa", "4x"])
        .args(["--circuit-lighting", "simplified", "--scenery-sort", sort])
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
    // The countdown's models draw into the window, where the title has them.
    assert_eq!(
        asked.iter().any(|line| line.contains("window = true")),
        title.hud_art.start_countdown.is_some(),
        "{circuit}: the countdown's pipelines are asked for exactly where the title draws one"
    );
    let recording = Recording::parse(title.race_pipelines.expect("a recorded title"));
    let missing = recording.missing(kind, &circuit_name(circuit, kind), variant, &asked);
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
        ("Wipeout Pulse (PSP)", BASE),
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
        ("Wipeout Pulse (PS2)", BASE),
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
        ("Wipeout Pure (PSP)", BASE),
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
        ("Wipeout HD (PS3)", BASE),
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
        ("Wipeout HD (PS3)", BASE),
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
        ("Wipeout HD (PS3)", BASE),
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
        ("Wipeout Omega Collection (PS4)", BASE),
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
        ("Wipeout 2048 (Vita)", BASE),
        "ahead-2048",
    );
}

/// Every setting that changes which pipelines a race asks for, each alone and all together.
fn a_pulse_race_under(variant: Variant, label: &str) {
    the_recording_holds_what_a_race_asks_for(
        oag_pulse::TITLE,
        "data/images/pulse-psp-eu.chd",
        (r"Data\Environments\16_Track\track.vex", "single_race", ""),
        ("Wipeout Pulse (PSP)", variant),
        label,
    );
}

fn a_pure_race_under(variant: Variant, label: &str) {
    the_recording_holds_what_a_race_asks_for(
        oag_pure::TITLE,
        "data/images/pure-psp-eu.chd",
        (
            r"Data\Environments\01_Vineta_K\track.vex",
            "single_race",
            "",
        ),
        ("Wipeout Pure (PSP)", variant),
        label,
    );
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and a GPU adapter"]
fn pulse_race_with_enhanced_water() {
    let water = Water::Enhanced;
    a_pulse_race_under(Variant { water, ..BASE }, "ahead-pulse-water");
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and a GPU adapter"]
fn pulse_race_with_foliage_depth() {
    let foliage_depth = true;
    a_pulse_race_under(
        Variant {
            foliage_depth,
            ..BASE
        },
        "ahead-pulse-depth",
    );
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and a GPU adapter"]
fn pulse_race_with_our_shield() {
    let own_shield = true;
    a_pulse_race_under(Variant { own_shield, ..BASE }, "ahead-pulse-shield");
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and a GPU adapter"]
fn pulse_race_with_every_setting_on() {
    a_pulse_race_under(EVERY, "ahead-pulse-every");
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd and a GPU adapter"]
fn pure_race_with_every_setting_on() {
    a_pure_race_under(EVERY, "ahead-pure-every");
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd and a GPU adapter"]
fn pure_race_with_the_water_held_still() {
    let water = Water::Off;
    a_pure_race_under(Variant { water, ..BASE }, "ahead-pure-water-off");
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007 and a GPU adapter"]
fn wo2048_race_with_the_water_held_still() {
    let water = Water::Off;
    the_recording_holds_what_a_race_asks_for(
        oag_2048::TITLE,
        "data/extracted/vita/PCSF00007",
        (
            r"Data\art\published\environments\altima\track.vex",
            "single_race",
            "",
        ),
        ("Wipeout 2048 (Vita)", Variant { water, ..BASE }),
        "ahead-2048-water-off",
    );
}

/// The player's path: once the menus have compiled what they planned, the race the menus launch
/// compiles nothing and waits for nothing.
/// The one wait for the whole pass is on Ship Select: a main menu left to itself for as long as a
/// loaded machine takes starts its demo race.
fn the_race_the_menus_launch_compiles_nothing(variant: Variant, label: &str) {
    let Some(source) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir(label);
    let sort = if variant.foliage_depth {
        "depth"
    } else {
        "original"
    };
    write_settings(&scratch, "Wipeout Pulse (PSP)", variant);
    let output = game(&source, &scratch)
        .args(["--no-intro", "--scenery-sort", sort, "--drive"])
        .arg(
            "boot; until pipelines_ahead=busy within 600; \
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

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and a GPU adapter"]
fn a_race_after_the_menus_compiles_nothing() {
    the_race_the_menus_launch_compiles_nothing(BASE, "ahead-drive");
}

/// The menus compile the set the settings in force ask for.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and a GPU adapter"]
fn a_race_after_the_menus_with_every_setting_on_compiles_nothing() {
    the_race_the_menus_launch_compiles_nothing(EVERY, "ahead-drive-every");
}
