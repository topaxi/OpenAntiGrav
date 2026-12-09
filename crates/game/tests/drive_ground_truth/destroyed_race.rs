//! A craft destroyed out of a campaign Race cell takes no medal and records nothing
//! (`docs/gameplay/race-modes.md`, "A destroyed craft records nothing").

use std::path::Path;

use super::{drive_args, pulse};

/// From the menus to the grid of Pulse's first campaign cell, `grid0_3_1`, a Race.
const TO_THE_GRID: &str = "boot; select campaign; press cross; until screen=campaign within 900; \
     ticks 30; press cross; ticks 90; expect focus=grid0_3_1; press cross; \
     until screen.id=ship-select within 900; press cross; until stage=race within 6000; \
     press cross";

/// Well into the third lap with the autopilot in the lead, so the place at the wreck would be gold.
const WRECK_IN_THE_LEAD: &str = "ticks 5400; wreck; ticks 300; \
     until endrace=photo within 3000; ticks 10";

const FINISH: &str = "ticks 7600; until endrace=photo within 6000; ticks 10";

/// Drives the cell with `ending` appended and returns `records.toml` as the game wrote it.
fn records_after(image: &Path, tag: &str, ending: &str) -> String {
    let profile = oag_testdata::scratch::dir(tag);
    // No mod campaigns, or RACE CAMPAIGN opens a picker of them first.
    let no_mods = profile.join("no-mods");
    let run = drive_args(
        image,
        tag,
        &format!("{TO_THE_GRID}; {ending}"),
        None,
        &[
            ("XDG_CONFIG_HOME", profile.to_str().expect("a UTF-8 path")),
            ("OAG_MODS", no_mods.to_str().expect("a UTF-8 path")),
        ],
        &["--autopilot"],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    std::fs::read_to_string(profile.join("oag/records.toml")).expect("the game wrote records.toml")
}

fn nothing_is_recorded(image: &Path, tag: &str) {
    let records = records_after(image, tag, WRECK_IN_THE_LEAD);
    assert!(
        records.contains("last_place = 1\n"),
        "not leading: {records}"
    );
    assert!(
        records.contains("last_finished = false\n"),
        "a wreck is no finish: {records}"
    );
    for wrong in [
        "[[campaign]]",
        "medal",
        "best_total_ticks",
        "best_lap_ticks",
    ] {
        assert!(!records.contains(wrong), "{wrong} recorded: {records}");
    }
    assert!(records.contains("total = 0\n"), "loyalty banked: {records}");
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_destroyed_leader_takes_nothing_from_a_pulse_race_cell() {
    let Some(image) = pulse() else { return };
    nothing_is_recorded(&image, "destroyed-race-psp");
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_destroyed_leader_takes_nothing_from_a_pulse_ps2_race_cell() {
    let Some(image) = oag_testdata::image("pulse-ps2-eu.chd") else {
        return;
    };
    nothing_is_recorded(&image, "destroyed-race-ps2");
}

/// The control: the same race flown to the line takes gold, so the test above is not passing
/// on a race that records nothing anyway.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_same_race_flown_to_the_line_takes_gold() {
    let Some(image) = pulse() else { return };
    let records = records_after(&image, "destroyed-race-control", FINISH);
    assert!(records.contains("[[campaign]]"), "{records}");
    assert!(records.contains("best_medal = \"gold\""), "{records}");
    assert!(records.contains("best_total_ticks"), "{records}");
}
