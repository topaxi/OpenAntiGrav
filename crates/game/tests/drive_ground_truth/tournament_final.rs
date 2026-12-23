//! A confirm on a network Tournament's final race board turns to the standings, which are
//! then not left for three seconds, while between two races a Cross still takes a person on at once
//! (`docs/networking/tournament.md`, "The final standings"). The real session hosts a LAN
//! Tournament of two one-lap races and flies it with `--net-bot`, on each of the two surfaces
//! that draw the standings. START is pressed once the host's own seat is in the lobby: before
//! that there is nobody to start a race for, and the press is dropped.

use std::path::Path;

use super::{Run, destroyed_race::vita, drive_flags, hd};

fn hosted(image: &Path, tag: &str, script: &str) -> Run {
    let run = drive_flags(
        image,
        tag,
        script,
        None,
        &[],
        // A hosted race draws its own seed, which the harness's pin would refuse.
        &["--seed", "1"],
        &["--net-bot", "--net-laps", "1", "--net-port", "0"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    run
}

/// HD's own `EndRace Results`: a Cross on the final race page turns to the standings, a click
/// half a second later changes nothing, and a Cross after three seconds goes on to the menu.
#[test]
#[ignore = "needs an HD Fury disc image in data/images/"]
fn hds_final_standings_hold_cross_for_three_seconds() {
    let Some(image) = hd() else {
        return;
    };
    hosted(
        &image,
        "tournament-final-hd",
        "boot; until stage=menu within 3000; ticks 100; press right; ticks 40; press right; \
         ticks 40; press cross; ticks 60; select multiplayer_lan; press cross; \
         until page=lan within 600; ticks 30; select lan_host; press cross; \
         until page=race within 3000; ticks 60; set race.mode=tournament; ticks 10; \
         set race.tournament_races=2; ticks 10; select launch_race; press cross; \
         until screen=picker within 600; ticks 30; press cross; \
         until screen.id=ship-select within 600; ticks 30; press cross; \
         until rows=seat(0) within 6000; ticks 10; \
         select start; press cross; until stage=race within 6000; \
         until standings=hidden within 100000; ticks 30; press cross; \
         until endrace_options=ER_NEXT_RACE within 600; expect endrace_option=ER_NEXT_RACE; \
         ticks 10; press cross; until stage=loading within 1200; until stage=race within 6000; \
         until standings=hidden within 100000; ticks 30; press cross; ticks 2; \
         expect standings=shown; ticks 28; click; ticks 5; expect standings=shown; \
         ticks 151; press cross; \
         until endrace_options=ER_RETURN_MENU within 600",
    );
}

/// The built-in table a 2048 ends a network race on: the same, and Cross leaves the race.
#[test]
#[ignore = "needs the extracted 2048 package with both HD packs"]
fn the_2048_tables_final_standings_hold_cross_for_three_seconds() {
    let Some(image) = vita() else {
        return;
    };
    hosted(
        &image,
        "tournament-final-2048",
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
         select start; press cross; \
         until stage=race within 8000; until standings=hidden within 100000; \
         ticks 20; press cross; until stage=loading within 1200; \
         until stage=race within 8000; until standings=hidden within 100000; \
         ticks 30; click; ticks 2; expect stage=race; expect standings=shown; \
         ticks 28; press cross; ticks 5; expect stage=race; expect standings=shown; \
         ticks 151; press cross; \
         until stage=menu within 1200",
    );
}
