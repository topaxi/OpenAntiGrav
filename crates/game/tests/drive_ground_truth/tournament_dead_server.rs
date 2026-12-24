//! A network Tournament whose server is gone between the last finish and its result: Cross,
//! START, a click and HD's NEXT RACE all get the player back to the menus, with the words of a
//! race that ended early (`docs/networking/tournament.md`, "A server gone between races").
//! `OAG_TEST_NO_BOARD` makes the host's server end its first race with no result, which is where
//! a client of a dead server stands.

use std::path::Path;

use super::{destroyed_race::vita, drive_flags, hd};

fn dead_server(image: &Path, tag: &str, script: &str) {
    let run = drive_flags(
        image,
        tag,
        script,
        None,
        &[("OAG_TEST_NO_BOARD", "1")],
        // A hosted race draws its own seed, which the harness's pin would refuse.
        &["--seed", "1"],
        &["--net-bot", "--net-laps", "1", "--net-port", "0"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
}

/// What follows the press that leaves: the menus, and the line that says why.
const LEFT: &str = "until stage=menu within 1200; ticks 5; \
                    expect notice=\"THE RACE ENDED EARLY\"";

/// The built-in table a 2048 ends a network race on, left by `press`.
fn the_2048_table(tag: &str, press: &str) {
    let Some(image) = vita() else {
        return;
    };
    dead_server(
        &image,
        tag,
        &format!(
            "until frontend=\"Boot Intro Movie\" within 600; press start; \
             until frontend=TitleScreen within 600; press cross; \
             until frontend=GameModeChoice within 600; ticks 60; \
             press right; ticks 20; press right; ticks 20; press right; ticks 20; \
             press cross; until page=multiplayer within 600; ticks 20; \
             select multiplayer_lan; press cross; ticks 40; \
             select lan_host; press cross; until page=race within 600; ticks 20; \
             set race.mode=single_race; set race.track=square; ticks 5; \
             set race.track=Moa_Therma; ticks 5; set race.team=Triakis; ticks 5; \
             set race.mode=tournament; ticks 5; set race.tournament_races=2; ticks 5; \
             select launch_race; press cross; until rows=seat(0) within 6000; ticks 10; \
             select start; press cross; until stage=race within 8000; \
             until sim_tick>=3400 within 1000000; expect stage=race; {press}; {LEFT}"
        ),
    );
}

#[test]
#[ignore = "needs the extracted 2048 package with both HD packs"]
fn cross_leaves_the_2048_table_of_a_server_that_died() {
    the_2048_table("tournament-dead-cross", "press cross");
}

#[test]
#[ignore = "needs the extracted 2048 package with both HD packs"]
fn start_leaves_the_2048_table_of_a_server_that_died() {
    the_2048_table("tournament-dead-start", "press start");
}

#[test]
#[ignore = "needs the extracted 2048 package with both HD packs"]
fn a_tap_leaves_the_2048_table_of_a_server_that_died() {
    the_2048_table("tournament-dead-tap", "click");
}

#[test]
#[ignore = "needs an HD Fury disc image in data/images/"]
fn hds_next_race_of_a_server_that_died_goes_to_the_menus() {
    let Some(image) = hd() else {
        return;
    };
    dead_server(
        &image,
        "tournament-dead-hd",
        &format!(
            "boot; until stage=menu within 3000; ticks 100; press right; ticks 40; press right; \
             ticks 40; press cross; ticks 60; select multiplayer_lan; press cross; \
             until page=lan within 600; ticks 30; select lan_host; press cross; \
             until page=race within 3000; ticks 60; set race.mode=tournament; ticks 10; \
             set race.tournament_races=2; ticks 10; select launch_race; press cross; \
             until screen=picker within 600; ticks 30; press cross; \
             until screen.id=ship-select within 600; ticks 30; press cross; \
             until rows=seat(0) within 6000; ticks 10; select start; press cross; \
             until stage=race within 6000; until sim_tick>=4200 within 1000000; press cross; \
             until endrace_options=ER_NEXT_RACE within 600; \
             expect endrace_option=ER_NEXT_RACE; ticks 10; press cross; {LEFT}"
        ),
    );
}
