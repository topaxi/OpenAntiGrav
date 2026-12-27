//! Own circuits in Pulse's Track Creation (`docs/architecture/menus.md`, "Own circuits in Pulse's
//! Track Creation").

use std::path::Path;

const TO_THE_TRACKS: &str = "boot; select racebox; press cross; until page=race; ticks 30; \
    select launch_race; press cross; until screen=picker; until opening_reads=landed within 100000";

const MODDED: &str = "foreign:fixture-octagon";
const CONTROL: &str = "foreign:fixture-control";

fn fixture(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../trackfile/tests/fixtures")
        .join(name)
}

/// The fixture's manifest, hosted by Pulse (an own circuit is listed by its host title).
fn manifest(id: &str) -> String {
    std::fs::read_to_string(fixture("oval.track.toml"))
        .expect("the fixture")
        .replace("fixture-octagon", id)
        .replace(
            "glb = \"oval.glb\"",
            "host = \"wipeout-pulse\"\nglb = \"oval.glb\"",
        )
}

/// A profile with `test.own`, a mod carrying the fixture track, `off` or not, and one circuit
/// of the player's own in the tracks folder as the control that the scan settled.
fn profile(tag: &str, off: bool) -> oag_testdata::scratch::TempDir {
    let scratch = oag_testdata::scratch::dir(&format!("drive-{tag}"));
    let tracks = scratch.join("tracks");
    let module = scratch.join("mods/test.own");
    for dir in [&tracks, &module.join("tracks"), &scratch.join("config/oag")] {
        std::fs::create_dir_all(dir).expect("a profile directory");
    }
    for (dir, id, name) in [
        (&module.join("tracks"), "fixture-octagon", "oval.track.toml"),
        (&tracks, "fixture-control", "control.track.toml"),
    ] {
        std::fs::write(dir.join(name), manifest(id)).expect("a manifest");
        std::fs::copy(fixture("oval.glb"), dir.join("oval.glb")).expect("a model");
    }
    std::fs::write(
        module.join("oag-mod.toml"),
        r#"toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }

[mod]
id = "test.own"
name = "Own"
version = "1.0.0"
authors = ["The OpenAntiGrav contributors"]
description = "A test track"
license = "MIT OR Apache-2.0"
"#,
    )
    .expect("a manifest");
    if off {
        std::fs::write(
            scratch.join("config/oag/settings.toml"),
            "[mods]\ndisabled = [\"test.own\"]\n",
        )
        .expect("a settings file");
    }
    scratch
}

fn drive(
    scratch: oag_testdata::scratch::TempDir,
    image: &Path,
    script: &str,
    args: &[&str],
) -> super::Run {
    let mods = scratch.join("mods").to_string_lossy().into_owned();
    let tracks = scratch.join("tracks");
    let run = super::drive_in(
        scratch,
        "state.jsonl",
        image,
        script,
        Some(&tracks),
        &[("OAG_MODS", mods.as_str())],
        args,
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    run
}

fn listed(run: &super::Run) -> Vec<String> {
    let rows = run.last()["screen"]["rows"].as_array().expect("rows");
    rows.iter()
        .filter_map(|row| row["id"].as_str())
        .filter(|id| id.starts_with("foreign:"))
        .map(str::to_string)
        .collect()
}

/// How many ticks `own` was selected while another circuit's map or stills were drawn.
fn ticks_under_anothers_picture(run: &super::Run, own: &str) -> u64 {
    let tick = |state: &serde_json::Value| state["tick"].as_u64().expect("a state has its tick");
    let anothers = |state: &serde_json::Value| {
        let screen = &state["screen"];
        let drawn = screen["preview"].as_str().unwrap_or("none");
        screen["focus"]["id"].as_str() == Some(own) && drawn != "none" && drawn != own
    };
    run.states
        .windows(2)
        .filter(|pair| anothers(&pair[0]))
        .map(|pair| tick(&pair[1]) - tick(&pair[0]))
        .sum()
}

#[test]
#[ignore = "needs a disc image"]
fn an_own_circuit_is_listed_drawn_and_raced_and_a_mod_turned_off_adds_none() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let script = format!(
        "{TO_THE_TRACKS}; select {MODDED} within 3000000; until screen.preview={MODDED} within 3000000; \
         press cross; until screen.id=ship-select; press cross; until stage=race within 100000"
    );
    let run = drive(profile("own-circuit", false), &image, &script, &[]);
    let track = run.last()["race"]["track_file"]
        .as_str()
        .unwrap_or_default();
    assert!(track.ends_with("oval.track.toml"), "raced {track:?}");
    let borrowed = ticks_under_anothers_picture(&run, MODDED);
    assert!(
        borrowed <= 5,
        "the circuit stood under another one's picture for {borrowed} ticks"
    );

    let script = format!(
        "{TO_THE_TRACKS}; select {CONTROL} within 3000000; until screen.preview={CONTROL} within 3000000"
    );
    let run = drive(profile("own-circuit-off", true), &image, &script, &[]);
    assert_eq!(listed(&run), [CONTROL]);
}

/// The split screen's shared Ship Select launches through its own seat path.
#[test]
#[ignore = "needs a disc image"]
fn a_split_screen_race_on_an_own_circuit_races_it() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let script = format!(
        "{}; press start; until page=race; ticks 30; select launch_race; press cross; \
         until screen=picker; until opening_reads=landed within 100000; \
         select {MODDED} within 3000000; until screen.preview={MODDED} within 3000000; \
         press cross; until screen.id=ship-select; ticks 200; press cross; ticks 10; \
         press cross@1; until stage=race within 100000",
        super::screens::TO_THE_SEATS
    );
    let run = drive(
        profile("own-circuit-split", false),
        &image,
        &script,
        &["--players", "2", "--preseat"],
    );
    let track = run.last()["race"]["track_file"]
        .as_str()
        .unwrap_or_default();
    assert!(track.ends_with("oval.track.toml"), "raced {track:?}");
}
