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

/// From launch to Racebox's page, the fifth tile.
const TO_RACEBOX: &str = "press right; ticks 20; press right; ticks 20; press right; ticks 20; \
    press right; ticks 20; press cross; until page=race within 600; ticks 20";

/// Start the race the page describes and leave once it runs.
const RACE: &str =
    "ticks 5; select launch_race; press cross; until stage=race within 6000; ticks 30";

/// The number of teams the RACE page's TEAM row held in the last state that showed it.
fn teams_offered(run: &super::Run) -> usize {
    run.states
        .iter()
        .rev()
        .flat_map(|state| state["screen"]["rows"].as_array().into_iter().flatten())
        .find(|row| row["setting"] == "race.team")
        .and_then(|row| row["values"].as_array().map(Vec::len))
        .unwrap_or_default()
}

/// Racebox offers the five and the twelve on a 2048 circuit and on an HD one, the pick
/// surviving a circuit change and a relaunch, and the 2048 campaign keeps flying the native
/// craft the HD pick replaced.
#[test]
#[ignore = "needs the extracted 2048 package"]
fn racebox_offers_both_rosters_and_keeps_the_pick() {
    let Some(image) = vita() else { return };
    let native = drive_with(
        &image,
        "hd-craft-2048-racebox",
        &format!(
            "{TO_GRID}; {TO_RACEBOX}; set race.track=altima; set race.team=Piranha2048\\3; \
             {RACE}"
        ),
        None,
        &[],
    );
    assert!(
        native.output.status.success(),
        "{}",
        native.why_not_success()
    );
    let run = drive_again(
        native,
        &image,
        &format!(
            "{TO_GRID}; {TO_RACEBOX}; set race.team=Qirex; set race.variant=_c1; \
             set race.track=vineta_k; {RACE}; expect race.team=Qirex_c1"
        ),
        &[],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    assert_eq!(teams_offered(&run), 17);

    // A relaunch: the pick is still there, on a 2048 circuit too.
    let again = drive_again(
        run,
        &image,
        &format!(
            "{TO_GRID}; {TO_RACEBOX}; set race.track=altima; {RACE}; expect race.team=Qirex_c1"
        ),
        &[],
    );
    assert!(again.output.status.success(), "{}", again.why_not_success());
    assert_eq!(teams_offered(&again), 17);

    // The 2048 campaign flies the native craft the HD pick replaced.
    let campaign = drive_again(
        again,
        &image,
        &format!(
            "{TO_GRID}; press cross; until frontend=newFEshell within 600; ticks 90; \
             press cross; until event_card=0 within 600; press cross; \
             until stage=race within 6000; ticks 30"
        ),
        &[],
    );
    assert!(
        campaign.output.status.success(),
        "{}",
        campaign.why_not_success()
    );
    let team = super::text(campaign.last(), &["race", "team"]).unwrap_or_default();
    assert!(
        team.to_lowercase().starts_with("piranha2048"),
        "a 2048 event flew {team:?}"
    );
}

/// A native craft after an HD one in Racebox, on an HD circuit. The twelve author no
/// SUPERPHANTOM, and the page's class row offers none to pick them into.
#[test]
#[ignore = "needs the extracted 2048 package"]
fn racebox_flies_a_native_craft_after_an_hd_one() {
    let Some(image) = vita() else { return };
    let run = drive_with(
        &image,
        "hd-craft-2048-racebox-native",
        &format!(
            "{TO_GRID}; {TO_RACEBOX}; set race.track=vineta_k; set race.team=Goteki; \
             set race.team=AG_Systems2048\\3; {RACE}; expect race.team!=Goteki"
        ),
        None,
        &[],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let team = super::text(run.last(), &["race", "team"]).unwrap_or_default();
    assert!(
        team.to_lowercase().starts_with("ag_systems2048"),
        "{team:?}"
    );
}

/// Without a pack the twelve stay off the page, though the base package ships their hulls.
#[test]
#[ignore = "needs the extracted 2048 package"]
fn racebox_offers_only_the_five_without_a_pack() {
    let Some(image) = vita() else { return };
    let bare = oag_testdata::scratch::dir("hd-craft-2048-nopack");
    link_package(
        &image,
        bare.path(),
        &[
            "base/PSP2/data.psarc",
            "patch-v104/PSP2/data1.psarc",
            "patch-v104/PSP2/data2.psarc",
        ],
    );
    let run = drive_with(
        &bare,
        "hd-craft-2048-nopack-run",
        // Without the HD and Fury tiles, Racebox is two to the left of where it sits with them.
        &format!(
            "{TO_GRID}; press right; ticks 20; press right; ticks 20; press cross; \
             until page=race within 600; ticks 30"
        ),
        None,
        &[],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    assert_eq!(teams_offered(&run), 5);
}

/// Lays out a package tree of hard links to `image`'s archives in `into`: the source walk
/// skips symlinks. Copies where the build folder is a volume of its own and no link can cross.
fn link_package(image: &std::path::Path, into: &std::path::Path, files: &[&str]) {
    for file in files {
        let to = into.join(file);
        std::fs::create_dir_all(to.parent().expect("a folder")).expect("making it");
        let from = std::fs::canonicalize(image.join(file)).expect("finding the archive");
        if std::fs::hard_link(&from, &to).is_err() {
            std::fs::copy(from, to).expect("copying the archive");
        }
    }
}

/// A stored Fury craft with the Fury package gone: the grid shows the classic craft and the HD
/// campaign flies it.
#[test]
#[ignore = "needs the extracted 2048 package"]
fn a_fury_craft_stored_without_the_fury_package_flies_the_classic_one() {
    let Some(image) = vita() else { return };
    let picked = drive_with(
        &image,
        "hd-craft-2048-stale",
        &format!(
            "{TO_GRID}; {HD_CARD}; press square; until frontend=team within 300; ticks 30; \
             press right; ticks 5; press r; ticks 5; press cross; ticks 30; \
             until event_card=0 within 300; {LAUNCH}; expect race.team=Qirex_c1"
        ),
        None,
        &[],
    );
    assert!(
        picked.output.status.success(),
        "{}",
        picked.why_not_success()
    );
    let hd_only = oag_testdata::scratch::dir("hd-craft-2048-hd-only");
    link_package(
        &image,
        hd_only.path(),
        &[
            "base/PSP2/data.psarc",
            "patch-v104/PSP2/data1.psarc",
            "patch-v104/PSP2/data2.psarc",
            "dlc1/PSP2/dlc1.psarc",
        ],
    );
    // Straight off the card, with the stored pick still the Fury one.
    let launched = drive_again(
        picked,
        hd_only.path(),
        &format!("{TO_GRID}; {HD_CARD}; {LAUNCH}; expect race.team=Qirex"),
        &[],
    );
    assert!(
        launched.output.status.success(),
        "{}",
        launched.why_not_success()
    );
    // Right and left commit the craft the grid shows, which the profile then stores.
    let again = drive_again(
        launched,
        hd_only.path(),
        &format!(
            "{TO_GRID}; {HD_CARD}; press square; until frontend=team within 300; ticks 30; \
             press right; ticks 5; press left; ticks 5; press cross; ticks 30; \
             until event_card=0 within 300; {LAUNCH}; expect race.team=Qirex"
        ),
        &[],
    );
    assert!(again.output.status.success(), "{}", again.why_not_success());
    let stored = std::fs::read_to_string(again.profile.join("config/oag/settings.toml"))
        .expect("reading the profile's settings");
    assert!(stored.contains("hd_variant = \"\""), "{stored}");
}

/// AI PROTOTYPES judges the craft the launch flies: a fresh profile's own 2048 craft has the
/// row, an HD pick has none, the twelve having no prototype.
#[test]
#[ignore = "needs the extracted 2048 package"]
fn an_hd_pick_takes_the_ai_prototypes_row_away() {
    let Some(image) = vita() else { return };
    let run = drive_with(
        &image,
        "hd-craft-2048-prototypes",
        &format!(
            "{TO_GRID}; {TO_RACEBOX}; set race.mode=single_race; set ai.driver=openantigrav; ticks 10"
        ),
        None,
        &[],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    assert!(
        has_row(&run, "ai.prototypes"),
        "a fresh profile flies a 2048 craft"
    );
    let picked = drive_again(
        run,
        &image,
        &format!(
            "{TO_GRID}; {TO_RACEBOX}; set race.team=Qirex; set race.mode=single_race; ticks 10"
        ),
        &[],
    );
    assert!(
        picked.output.status.success(),
        "{}",
        picked.why_not_success()
    );
    assert!(has_row(&picked, "ai.driver"));
    assert!(!has_row(&picked, "ai.prototypes"));
}

/// Whether the last RACE page drawn held a row for `setting`.
fn has_row(run: &super::Run, setting: &str) -> bool {
    run.states
        .iter()
        .rev()
        .find_map(|state| {
            let rows = state["screen"]["rows"].as_array()?;
            rows.iter()
                .any(|row| row["setting"] == "race.team")
                .then(|| rows.iter().any(|row| row["setting"] == setting))
        })
        .unwrap_or_default()
}

/// The craft the grid of `run`'s race flies, the player's first.
fn grid(run: &super::Run) -> Vec<String> {
    let log = run.stderr();
    let line = log
        .lines()
        .rfind(|line| line.contains("opponents fly the player's variant"))
        .expect("the load names the grid");
    let ids = line.rsplit_once("directory: ").expect("a list of craft").1;
    ids.split(", ").map(str::to_string).collect()
}

/// Asserts the grid is the player's `craft` and seven other HD teams, each on the same variant.
fn assert_seven_rivals_of_seven_teams(grid: &[String], craft: &str, suffix: &str) {
    assert_eq!(grid.len(), 8, "{grid:?}");
    assert_eq!(grid[0], craft, "{grid:?}");
    let teams = oag_2048::race::GUEST_ROSTER.variants.teams;
    let flown: std::collections::BTreeSet<&str> = grid
        .iter()
        .map(|id| {
            let team = id.strip_suffix(suffix).unwrap_or(id);
            assert!(
                id.ends_with(suffix) && teams.contains(&team),
                "{id} is not an HD craft of variant {suffix:?}"
            );
            team
        })
        .collect();
    assert_eq!(flown.len(), 8, "eight different teams: {grid:?}");
}

/// An HD and a Fury node field seven rivals from the HD teams other than the player's, on the
/// player's variant (`docs/gameplay/2048-grid-field.md`, "What ours does").
#[test]
#[ignore = "needs the extracted 2048 package"]
fn a_downloadable_campaign_fields_the_other_hd_teams() {
    let Some(image) = vita() else { return };
    let node = |tag: &str, script: String| {
        let run = super::drive_flags(
            &image,
            tag,
            &script,
            None,
            &[("RUST_LOG", "oag_raceplay=debug")],
            &["--seed", "7"],
            &["--no-audio", "--no-effects", "--no-intro"],
            false,
        );
        assert!(run.output.status.success(), "{}", run.why_not_success());
        run
    };
    let hd = node(
        "hd-craft-2048-rivals",
        format!("{TO_GRID}; {HD_CARD}; {LAUNCH}"),
    );
    assert_seven_rivals_of_seven_teams(&grid(&hd), "Feisar", "");

    let picked = node(
        "hd-craft-2048-rivals-picked",
        format!(
            "{TO_GRID}; {FURY_CARD}; press square; until frontend=team within 300; ticks 30; \
             press right; ticks 5; press r; ticks 5; press cross; ticks 30; \
             until event_card=0 within 300; {LAUNCH}"
        ),
    );
    assert_seven_rivals_of_seven_teams(&grid(&picked), "Qirex_c1", "_c1");
}
