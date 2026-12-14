//! A mod campaign booted on Pulse that races Wipeout Pure's circuits: every kind of circuit
//! the other disc declares launches, Ship Select and the end-of-race screens stay the booted
//! disc's, and `[campaign] platforms` keeps a campaign off the other console.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{Run, drive_with, pulse, text};

const MOD: &str = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }

[mod]
id = "test.cross"
name = "Cross disc"
version = "1.0.0"
authors = ["test"]
license = "MIT"
description = "Events on another disc's circuits."
titles = ["wipeout-pulse"]
"#;

const PSP: &str = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/campaign.tosd", version = "1.0.0" }

[campaign]
id = "psp"
name = "CROSS PSP"
platforms = ["psp"]

[[grid]]
id = "only"

[[grid.event]]
slot = [0, 0]
mode = "race"
track = "wipeout-pure:Karbonis"
class = "venom"
unlock = { open = true }

[[grid.event]]
slot = [0, 1]
mode = "zone"
track = "wipeout-pure:Zone 1"
unlock = { open = true }
"#;

const ANY: &str = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/campaign.tosd", version = "1.0.0" }

[campaign]
id = "any"
name = "CROSS ANY"

[[grid]]
id = "only"

[[grid.event]]
slot = [0, 0]
mode = "race"
track = "16_Track"
class = "venom"
unlock = { open = true }
"#;

pub(super) fn mods(fixture: &Path) -> PathBuf {
    let mods = fixture.join("mods");
    let campaigns = mods.join("cross/campaigns");
    std::fs::create_dir_all(&campaigns).expect("a directory");
    std::fs::write(mods.join("cross/oag-mod.toml"), MOD).expect("a fixture file");
    std::fs::write(campaigns.join("psp.toml"), PSP).expect("a fixture file");
    std::fs::write(campaigns.join("any.toml"), ANY).expect("a fixture file");
    mods
}

/// Opens the PSP campaign, presses `to_cell` on Cell Selection, launches what is under the
/// cursor and flies long enough for the end-of-race screens' read to have landed.
fn launch(tag: &str, to_cell: &str) -> Option<Run> {
    let image = pulse()?;
    oag_testdata::image("pure-psp-eu.chd")?;
    let fixture = oag_testdata::scratch::dir(&format!("drive-{tag}-fixture"));
    let mods = mods(&fixture);
    let script = format!(
        "boot; select campaign; press cross; until page=campaigns; \
         select campaign-custom:test.cross/psp; press cross; until screen=campaign; \
         ticks 60; {to_cell}press cross; until screen.id=ship-select within 600; ticks 60; \
         press cross; until stage=race within 6000; ticks 600"
    );
    let run = drive_with(
        &image,
        tag,
        &script,
        None,
        &[("OAG_MODS", mods.to_str().expect("a path"))],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    Some(run)
}

fn assert_booted_discs_screens(run: &Run) {
    let stderr = run.stderr();
    // Ship Select reads the home disc while the event is on the other one.
    assert_eq!(super::frame_reads::frame_reads(&stderr), Vec::<&str>::new());
    assert!(
        !stderr.contains("did not resolve as a preview mesh"),
        "Ship Select read the circuit's disc for the booted disc's teams:\n{stderr}"
    );
    assert!(
        !stderr.contains("EndRace screens are not read by this build"),
        "the end-of-race screens were read off the circuit's disc:\n{stderr}"
    );
}

/// A `Classic` circuit, which the other disc keeps apart from its `Race` ones.
#[test]
#[ignore = "needs disc images in data/images/"]
fn a_mod_campaign_races_another_discs_classic_circuit() {
    let Some(run) = launch("cross-classic", "") else {
        return;
    };
    let last = run.last();
    assert_eq!(
        text(last, &["race", "track"]),
        Some(r"Data\ClassicsNS\01_Karbonis\track.vex"),
        "{last}"
    );
    assert!(
        text(last, &["race", "craft_source"]).is_some_and(|s| s.contains("pulse")),
        "{last}"
    );
    assert_booted_discs_screens(&run);
    // The craft's title's original driver flies the field: its tables are read off the craft's
    // disc in the craft's title's shape (`docs/gameplay/ai.md`, "Pulse's craft on Pure's
    // circuits fly Pulse's driver").
    let stderr = run.stderr();
    assert!(
        stderr.contains("AI: the original driver flies the opponents"),
        "the field fell back to this project's driver:\n{stderr}"
    );
}

/// A `Zone` circuit, likewise.
#[test]
#[ignore = "needs disc images in data/images/"]
fn a_mod_campaign_races_another_discs_zone_circuit() {
    let Some(run) = launch("cross-zone", "press down; ticks 10; ") else {
        return;
    };
    let last = run.last();
    assert_eq!(
        text(last, &["race", "track"]),
        Some(r"Data\Zone\01_Zone\track.vex"),
        "{last}"
    );
    assert_eq!(text(last, &["race", "mode"]), Some("zone"), "{last}");
    assert_booted_discs_screens(&run);
}

/// The PS2 release shares the title, so only `platforms` keeps the PSP campaign off it.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_campaign_for_the_psp_is_not_listed_on_the_ps2_disc() {
    let Some(image) = oag_testdata::image("pulse-ps2-eu.chd") else {
        return;
    };
    let fixture = oag_testdata::scratch::dir("drive-cross-ps2-fixture");
    let mods = mods(&fixture);
    let run = drive_with(
        &image,
        "cross-ps2",
        "boot; select campaign; press cross; until page=campaigns; ticks 10",
        None,
        &[("OAG_MODS", mods.to_str().expect("a path"))],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let last = run.last();
    let rows: Vec<&str> = last["screen"]["rows"]
        .as_array()
        .expect("the picker's rows")
        .iter()
        .filter_map(|row| row.get("id").and_then(Value::as_str))
        .collect();
    assert!(rows.contains(&"campaign-custom:test.cross/any"), "{rows:?}");
    assert!(
        !rows.contains(&"campaign-custom:test.cross/psp"),
        "{rows:?}"
    );
}
