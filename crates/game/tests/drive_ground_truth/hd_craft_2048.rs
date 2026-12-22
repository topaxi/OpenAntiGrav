//! A downloadable campaign's card offers Change craft, which opens the HD team grid: the pick is
//! flown, survives the race and a relaunch, and never reaches the native campaign
//! (`docs/ghidra/functions/vita-2048-eu-v104/team-grid.md`, "HD/Fury campaign mode").

use super::{destroyed_race::vita, drive_again, drive_with};

/// From launch to the mode grid.
const TO_GRID: &str = "until frontend=\"Boot Intro Movie\" within 600; press start; \
    until frontend=TitleScreen within 600; press cross; \
    until frontend=GameModeChoice within 600; ticks 60";

/// Onto the HD campaign's map from the mode grid, then the focused node's card open.
const HD_CARD: &str = "press right; ticks 5; press cross; until frontend=newFEshell within 600; \
    ticks 90; press cross; until event_card=0 within 600";

/// The Fury tile is one further right.
const FURY_CARD: &str = "press right; ticks 5; press right; ticks 5; press cross; \
    until frontend=newFEshell within 600; ticks 90; press cross; until event_card=0 within 600";

/// Launch off the card and leave the race from the pause menu, back onto the map.
const LAUNCH: &str = "press cross; until stage=race within 6000; ticks 30";

fn quit_to_map() -> &'static str {
    "ticks 120; press start; ticks 60; select pause_quit; press cross; ticks 60; \
     press left; ticks 5; press cross; ticks 60; until stage=frontend within 600"
}

/// Qirex HD picked on an HD node is flown, again after the race, and on the next launch of the
/// game; the native campaign still flies a native craft.
#[test]
#[ignore = "needs the extracted 2048 package"]
fn an_hd_node_flies_the_craft_picked_on_the_hd_grid() {
    let Some(image) = vita() else { return };
    let quit = quit_to_map();
    let run = drive_with(
        &image,
        "hd-craft-2048",
        &format!(
            "{TO_GRID}; {HD_CARD}; press square; until frontend=team within 300; ticks 30; \
             press right; ticks 5; press cross; ticks 30; \
             until event_card=0 within 300; {LAUNCH}; expect race.team=Qirex; \
             {quit}; press cross; until event_card=0 within 600; {LAUNCH}; \
             expect race.team=Qirex"
        ),
        None,
        &[],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let again = drive_again(
        run,
        &image,
        &format!(
            "{TO_GRID}; {HD_CARD}; {LAUNCH}; expect race.team=Qirex; \
             {quit}; press circle; until frontend=GameModeChoice within 600; ticks 60; \
             press right; ticks 5; press left; ticks 5; press cross; \
             until frontend=newFEshell within 600; ticks 60; \
             press cross; until event_card=0 within 600; press cross; \
             until stage=race within 6000; expect race.team!=Qirex"
        ),
        &[],
    );
    assert!(again.output.status.success(), "{}", again.why_not_success());
    let team = super::text(again.last(), &["race", "team"]).unwrap_or_default();
    assert!(
        team.is_empty() || team.contains("2048"),
        "a native event flew {team:?}"
    );
}

/// The Fury node: the second tab's Concept craft.
#[test]
#[ignore = "needs the extracted 2048 package"]
fn a_fury_node_flies_the_concept_craft_picked_by_pad() {
    let Some(image) = vita() else { return };
    let run = drive_with(
        &image,
        "hd-craft-2048-fury",
        &format!(
            "{TO_GRID}; {FURY_CARD}; press square; until frontend=team within 300; ticks 30; \
             press right; ticks 5; press r; ticks 5; press cross; ticks 30; \
             until event_card=0 within 300; {LAUNCH}; expect race.team=Qirex_c1"
        ),
        None,
        &[],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
}

/// The same by touch on the Fury card: the card's Change craft button, the Qirex cell, the Fury
/// tab for Concept and again for Nitro, the tick, then Launch. Pixels of the 1440x816 window.
#[test]
#[ignore = "needs the extracted 2048 package"]
fn a_fury_node_flies_the_craft_picked_by_touch() {
    let Some(image) = vita() else { return };
    let tap = |x: u32, y: u32| format!("mouse {x} {y}; ticks 10; click; ticks 30");
    let run = drive_with(
        &image,
        "hd-craft-2048-touch",
        &format!(
            "{TO_GRID}; {FURY_CARD}; ticks 30; {card_change}; until frontend=team within 300; \
             {qirex}; {fury}; {fury}; {tick}; until event_card=0 within 300; {launch}; \
             until stage=race within 6000; expect race.team=Qirex_n1",
            card_change = tap(934, 720),
            qirex = tap(252, 324),
            fury = tap(482, 201),
            tick = tap(1324, 720),
            launch = tap(1324, 720),
        ),
        None,
        &[],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
}
