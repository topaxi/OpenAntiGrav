//! HD's campaign End Race > RETURN TO GRID goes back to `Cell Selection` on the cell raced
//! (`docs/ui/endrace-screens.md`).

use super::{drive_args, hd};

/// A medal on `grid8_3_1` opens `grid8_4_1`, so the raced cell is not the one the screen opens
/// on by default.
const RECORDS: &str = "[[campaign]]\ntitle = \"wipeout hd\"\ncell = \"grid8_3_1\"\n\
     best_medal = \"gold\"\nbest_points = 3\n";

/// From the menus to a race on `grid8_4_1`.
const RACE_THE_CELL: &str = "boot; until stage=menu within 3000; \
     select campaign; press cross; until screen=campaign within 900; ticks 30; press cross; \
     ticks 60; press cross; ticks 60; press right; \
     until screen.id=cell focus=grid8_4_1; press cross; until screen.id=ship-select within 900; \
     press cross; until stage=race within 6000";

/// `ticks` runs unpaced, `until` holds each tick to real time: all but the end of the race (which
/// the autopilot finishes near race tick 6350) is run by `ticks`.
const TO_THE_END_MENU: &str = "ticks 6200; until endrace=other within 30000; ticks 100; \
     press cross; until endrace_options=ER_RETURN_GRID within 600; ticks 10";

#[test]
#[ignore = "needs an HD disc image in data/images/"]
fn hds_return_to_grid_lands_on_the_raced_cell() {
    let Some(image) = hd() else { return };
    let profile = oag_testdata::scratch::dir("hd-return-to-grid");
    // No mod campaigns, or RACE CAMPAIGN opens a picker of them first.
    let no_mods = profile.join("no-mods");
    let records = profile.join("oag/records.toml");
    std::fs::create_dir_all(records.parent().expect("a parent")).expect("the profile directory");
    std::fs::write(&records, RECORDS).expect("the seeded medal");
    let run = drive_args(
        &image,
        "hd-return-to-grid",
        &format!(
            "{RACE_THE_CELL}; {TO_THE_END_MENU}; expect endrace_option=ER_RETURN_GRID; \
             press cross; until screen.id=cell within 600; \
             expect screen=campaign focus=grid8_4_1"
        ),
        None,
        &[
            ("XDG_CONFIG_HOME", profile.to_str().expect("a UTF-8 path")),
            ("OAG_MODS", no_mods.to_str().expect("a UTF-8 path")),
        ],
        &["--autopilot"],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    assert_eq!(
        super::frame_reads::frame_reads(&run.stderr()),
        Vec::<&str>::new()
    );
}

/// Omega's Fury campaign ends on HD's screens (`ER_VIEW_AGAIN` is the authored menu's, not the
/// built-in table's) and returns to its grid the same way. Red on an
/// Omega whose front end names no EndRace dialect: the run never reaches `endrace=other`.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn omegas_return_to_grid_lands_on_the_raced_cell() {
    let Some(image) = super::omega() else { return };
    let profile = oag_testdata::scratch::dir("omega-return-to-grid");
    let no_mods = profile.join("no-mods");
    let run = drive_args(
        &image,
        "omega-return-to-grid",
        "boot; until stage=menu within 3000; select campaign; press cross; \
         until screen=campaign within 900; ticks 30; press right; ticks 10; press cross; \
         ticks 90; press cross; until screen.id=cell within 900; ticks 30; expect focus=grid0_3_1; press cross; \
         until screen.id=ship-select within 900; press cross; until stage=race within 9000; \
         ticks 6200; until endrace=other within 30000; ticks 100; press cross; \
         until endrace_options=ER_RETURN_GRID within 600; ticks 10; \
         expect endrace_option=ER_RETURN_GRID; expect endrace_options=ER_VIEW_AGAIN; press cross; \
         until screen.id=cell within 900; \
         expect screen=campaign focus=grid0_3_1",
        None,
        &[
            ("XDG_CONFIG_HOME", profile.to_str().expect("a UTF-8 path")),
            ("OAG_MODS", no_mods.to_str().expect("a UTF-8 path")),
        ],
        &["--autopilot"],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
}
