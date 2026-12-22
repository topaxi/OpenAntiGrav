//! A Tournament ends with its run: a leg that will not load ends it, and a leg watched again
//! comes back to its own end menu with the tournament still going.

use std::path::Path;

use serde_json::Value;

use super::{Run, drive_in, drive_with, pulse, text};

const MOD: &str = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }

[mod]
id = "test.broken-leg"
name = "Broken leg"
version = "1.0.0"
authors = ["test"]
license = "MIT"
description = "A two-leg tournament whose first circuit an override breaks."
titles = ["wipeout-pulse"]
"#;

const CAMPAIGN: &str = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/campaign.tosd", version = "1.0.0" }

[campaign]
id = "broken"
name = "BROKEN LEG"

[[grid]]
id = "only"
name = "Only"

[[grid.event]]
slot = [2, 1]
id = "tour"
name = "Tour"
mode = "tournament"
tracks = ["16_Track", "03_Track"]
class = "venom"
unlock = { open = true }
medals = { gold = 1, silver = 2, bronze = 3 }
"#;

fn write(path: &Path, contents: &str) {
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
    std::fs::write(path, contents).expect("a fixture file");
}

/// The Tournament cell's first leg is a circuit that will not load (a player's override that is
/// not a track). The game goes back to the menus with no tournament, and the Race Box race
/// launched next is no leg of it: a tournament left behind would offer that race NEXT RACE and
/// fold its board into the old standings. Fails on a build whose failed load keeps the
/// tournament.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_tournament_leg_that_will_not_load_ends_the_tournament() {
    let Some(image) = pulse() else {
        return;
    };
    let fixture = oag_testdata::scratch::dir("drive-broken-leg-fixture");
    let mods = fixture.join("mods");
    write(&mods.join("broken-leg/oag-mod.toml"), MOD);
    write(&mods.join("broken-leg/campaigns/broken.toml"), CAMPAIGN);
    let overrides = fixture.join("overrides");
    write(
        &overrides.join("wipeout-pulse/Data/Environments/16_Track/track.vex"),
        "not a track",
    );

    let run = drive_with(
        &image,
        "broken-leg",
        "boot; select campaign; press cross; until page=campaigns; \
         select campaign-custom:test.broken-leg/broken; press cross; until screen=campaign; \
         ticks 60; press cross; until screen.id=ship-select; press cross; \
         until stage=loading within 600; until stage=menu within 3000; ticks 30; \
         select racebox; press cross; until page=race; set race.mode=single_race; \
         select launch_race; press cross; until screen=picker; select 03_Track; press cross; \
         until screen.id=ship-select; press cross; until stage=race within 4000; ticks 5",
        None,
        &[
            ("OAG_MODS", mods.to_str().expect("a path")),
            ("OAG_OVERRIDES", overrides.to_str().expect("a path")),
        ],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    assert!(
        run.stderr().contains("cannot start a race"),
        "the leg was meant to fail to load:\n{}",
        run.stderr()
    );
    let stage = |state: &Value| text(state, &["stage"]).map(str::to_string);
    let tournament = |state: &Value| text(state, &["tournament"]).map(str::to_string);
    let loading = run
        .states
        .iter()
        .position(|state| stage(state).as_deref() == Some("loading") && state["race"].is_object())
        .expect("the leg began loading");
    assert_eq!(
        tournament(&run.states[loading]).as_deref(),
        Some("1/2"),
        "the load that fails is a tournament's first leg: {}",
        run.states[loading]
    );
    let back = run.states[loading..]
        .iter()
        .find(|state| stage(state).as_deref() == Some("menu"))
        .expect("the failed load returns to the menus");
    assert_eq!(tournament(back), None, "{back}");
    let last = run.last();
    assert_eq!(stage(last).as_deref(), Some("race"), "{last}");
    assert_eq!(text(last, &["race", "mode"]), Some("single_race"), "{last}");
    assert_eq!(tournament(last), None, "{last}");
}

const WATCH_MOD: &str = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }

[mod]
id = "test.watched-leg"
name = "Watched leg"
version = "1.0.0"
authors = ["test"]
license = "MIT"
description = "A two-leg one-lap tournament, for watching a leg again between the legs."
titles = ["wipeout-pulse"]
"#;

const WATCH_CAMPAIGN: &str = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/campaign.tosd", version = "1.0.0" }

[campaign]
id = "watched"
name = "WATCHED LEG"

[[grid]]
id = "only"
name = "Only"

[[grid.event]]
slot = [2, 1]
id = "tour"
name = "Tour"
mode = "tournament"
tracks = ["03_Track", "16_Track"]
laps = 1
class = "venom"
unlock = { open = true }
medals = { gold = 1, silver = 2, bronze = 3 }
"#;

/// Through a finished leg's end screens to `EndRace Menu`.
const TO_THE_END_MENU: &str = "ticks 2300; until endrace=photo within 20000; ticks 100; press cross; ticks 100; \
     press cross; ticks 100; press cross; until endrace_options=ER_RETURN_GRID within 600; ticks 10";

/// Down from the first row to WATCH REPLAY, the last, and confirmed.
const WATCH: &str = "press down; ticks 10; press down; ticks 10; press down; \
     until endrace_option=OAG_ENDRACE_WATCH_REPLAY; press cross; until replay=playing within 4000";

/// The watch left part way, the row it is back on pressed again, and that watch left too.
const CONTINUE: &str = "ticks 300; escape; \
     until endrace_option=OAG_ENDRACE_CONTINUE_REPLAY within 600; ticks 10; press cross; \
     until replay=playing within 4000; ticks 20; escape";

/// A replay opened from its file and jumped to its end, on the bar's right end.
const WATCH_TO_THE_END: &str = "until replay=playing within 4000; ticks 30; mouse 1098 150; click; \
     until replay=ended within 8000; ticks 60";

/// Watching a recorded leg to its end shows its results page with no option to take and banks
/// nothing: the records file is the bytes it was (`docs/ui/replays.md`, "The end of a replay").
fn check_watching_banks_nothing(run: Run, image: &Path, mods: &Path) {
    let records = run.profile.join("config/oag/records.toml");
    let before = std::fs::read_to_string(&records).expect("the legs saved their records");
    let recorded = std::fs::read_dir(run.profile.join("data/oag/replays/auto"))
        .expect("the legs were recorded")
        .map(|entry| entry.expect("an entry").path())
        .max()
        .expect("a recording");
    let watched = drive_in(
        run.profile,
        "state-watched.jsonl",
        image,
        WATCH_TO_THE_END,
        None,
        &[("OAG_MODS", mods.to_str().expect("a path"))],
        &["--replay-png", recorded.to_str().expect("a path")],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(
        watched.output.status.success(),
        "{}",
        watched.why_not_success()
    );
    let last = watched.states.last().expect("states");
    assert_eq!(text(last, &["endrace"]), Some("other"), "{last}");
    assert!(last["endrace_options"].is_null(), "{last}");
    assert!(
        text(last, &["endrace_headline"]).is_some_and(|line| line.starts_with("position")),
        "{last}"
    );
    let after = std::fs::read_to_string(&records).expect("still there");
    assert_eq!(after, before, "watching saved a record");
}

/// The pick of the example mod `oag.grid-order` the profile holds, with the mod turned on.
const GRID_ORDER_ON: &str = "[mods]\nenabled = [\"oag.grid-order\"]\n\
     [mod_settings.\"oag.grid-order\"]\norder = \"previous leg\"\n";

/// Copies the example mod `oag.grid-order` into `mods`: `OAG_MODS` names directories of mods, and
/// the other examples would come with its parent. `false` where the submodule is not checked out.
fn with_grid_order(mods: &Path) -> bool {
    let example = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(oag_mod::EXAMPLES)
        .join("grid-order");
    if !example.join("oag-mod.toml").is_file() {
        eprintln!("no grid check: the mod examples submodule is not checked out");
        return false;
    }
    for file in ["oag-mod.toml", "menu.toml", "strings/english.toml"] {
        let contents = std::fs::read_to_string(example.join(file)).expect("an example file");
        write(&mods.join("grid-order").join(file), &contents);
    }
    true
}

/// Leg 2 of a tournament launched with `oag.grid-order` on is gridded with the person among the
/// others (the campaign launch read the rule), and its recording opens as a replay that agrees,
/// not as the pose view a rebuild that differs falls back to.
fn check_the_mods_grid(states: &[Value], leg_two: usize, watch: usize) {
    let grid = states[leg_two..]
        .iter()
        .find_map(|state| text(state, &["tournament_grid"]))
        .expect("leg 2 was gridded");
    let all = grid.strip_prefix("all:").expect("the person is placed");
    assert_eq!(all.split(',').count(), 8, "{grid}");
    assert!(all.split(',').any(|slot| slot == "0"), "{grid}");
    assert_eq!(text(&states[watch], &["replay"]), Some("playing"));
    assert!(
        states[leg_two..]
            .iter()
            .all(|state| !text(state, &["replay"]).is_some_and(|word| word.starts_with("pose"))),
        "leg 2's replay did not rebuild the leg it recorded"
    );
}

/// A Tournament leg watched again from its end menu (WATCH REPLAY) comes back to that end menu
/// with NEXT RACE, which races the next leg on the same standings (ADR-0099, migration step 4).
/// The watch is pushed over the finished leg and popped back to it; a build whose watch replaces
/// the leg fails here, at the menus or at the REPLAYS page the watch would land on. The row then
/// reads CONTINUE REPLAY and plays on from the tick the viewer was left on, from the recording
/// already written and the leg's held scene. On the last leg a new row reads WATCH REPLAY, the
/// same watch comes back to its end menu, and leaving that ends the tournament.
///
/// The example mod `oag.grid-order` is on throughout, so leg 2 is a re-gridded one
/// ([`check_the_mods_grid`]).
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_tournament_leg_watched_again_comes_back_to_its_next_race() {
    let Some(image) = pulse() else {
        return;
    };
    let fixture = oag_testdata::scratch::dir("drive-watched-leg-fixture");
    let mods = fixture.join("mods");
    write(&mods.join("watched-leg/oag-mod.toml"), WATCH_MOD);
    write(
        &mods.join("watched-leg/campaigns/watched.toml"),
        WATCH_CAMPAIGN,
    );
    let gridded = with_grid_order(&mods);
    let scratch = oag_testdata::scratch::dir("drive-watched-leg");
    if gridded {
        write(&scratch.join("config/oag/settings.toml"), GRID_ORDER_ON);
    }

    let run = drive_in(
        scratch,
        "state.jsonl",
        &image,
        &format!(
            "boot; select campaign; press cross; until page=campaigns; \
             select campaign-custom:test.watched-leg/watched; press cross; until screen=campaign; \
             ticks 60; press cross; until screen.id=ship-select; press cross; \
             until stage=race within 4000; {TO_THE_END_MENU}; {WATCH}; {CONTINUE}; \
             until endrace_options=ER_NEXT_RACE within 600; ticks 10; press down; \
             until endrace_option=ER_NEXT_RACE; press cross; \
             until stage=loading within 600; until stage=race within 4000; {TO_THE_END_MENU}; \
             {WATCH}; ticks 30; escape; until endrace_options=ER_RETURN_GRID within 600; ticks 10; \
             press down; \
             until endrace_option=ER_RETURN_GRID; press cross; \
             until stage=menu within 600; ticks 10"
        ),
        None,
        &[("OAG_MODS", mods.to_str().expect("a path"))],
        &["--autopilot"],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let stage = |state: &Value| text(state, &["stage"]).map(str::to_string);
    let tournament = |state: &Value| text(state, &["tournament"]).map(str::to_string);
    let points = |state: &Value| state["tournament_points"].as_u64();
    let offers = |state: &Value, id: &str| {
        state["endrace_options"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|row| row == id))
    };
    let watches: Vec<usize> = run
        .states
        .iter()
        .enumerate()
        .filter(|(at, state)| {
            text(state, &["replay"]) == Some("playing")
                && *at > 0
                && text(&run.states[at - 1], &["replay"]) != Some("playing")
        })
        .map(|(at, _)| at)
        .collect();
    assert_eq!(watches.len(), 3, "two watches after leg 1, one after leg 2");
    let leg_two = run
        .states
        .iter()
        .position(|state| tournament(state).as_deref() == Some("2/2"))
        .expect("the tournament reached its second leg");
    assert!(watches[1] < leg_two && leg_two < watches[2]);
    if gridded {
        check_the_mods_grid(&run.states, leg_two, watches[2]);
    }
    assert!(
        !run.stderr().contains("left no recording"),
        "{}",
        run.stderr()
    );
    // CONTINUE REPLAY plays on from the tick the first watch was left on.
    let tick = |state: &Value| -> Option<u64> {
        text(state, &["replay_at"])?.split('/').next()?.parse().ok()
    };
    let left = run.states[watches[0]..]
        .iter()
        .map_while(|state| text(state, &["replay"]).and_then(|_| tick(state)))
        .last()
        .expect("the tick the first watch was left on");
    assert!(left > 100, "the first watch ran: {left}");
    let resumed = tick(&run.states[watches[1]]).expect("where the second watch stands");
    assert!(
        resumed.abs_diff(left) <= 2,
        "left at {left}, played on from {resumed}"
    );
    // Under each watch the finished leg is held without its scene, and back on its end menu it
    // draws one again: the watch's (`docs/architecture/memory.md`, "A finished race held under
    // its replay (ADR-0099 step 5)").
    let held = |state: &Value| -> Vec<String> {
        state["held_races"]
            .as_array()
            .map(|races| {
                races
                    .iter()
                    .filter_map(|race| race.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    for &watch in &watches {
        // Built from the finished leg, with no load (`docs/ui/replays.md`, "WATCH REPLAY
        // without a load").
        let pressed = run.states[..watch]
            .iter()
            .rposition(|state| {
                matches!(
                    text(state, &["endrace_option"]),
                    Some("OAG_ENDRACE_WATCH_REPLAY" | "OAG_ENDRACE_CONTINUE_REPLAY")
                )
            })
            .expect("the replay row was pressed");
        assert!(
            run.states[pressed..watch]
                .iter()
                .all(|state| stage(state).as_deref() != Some("loading")),
            "the replay row loaded the leg again"
        );
        assert_eq!(
            held(&run.states[watch]),
            ["finished:none"],
            "{}",
            run.states[watch]
        );
        let back = run.states[watch..]
            .iter()
            .find(|state| text(state, &["replay"]).is_none() && state["endrace_options"].is_array())
            .expect("the watch came back to an end menu");
        assert!(held(back).is_empty(), "{back}");
        assert_eq!(back["race_scene"].as_bool(), Some(true), "{back}");
    }
    // Back from the first watch: the leg's own end menu, NEXT RACE first, its standings kept.
    let back = run.states[watches[0]..leg_two]
        .iter()
        .find(|state| offers(state, "ER_NEXT_RACE"))
        .expect("the watch came back to the leg's end menu");
    assert_eq!(tournament(back).as_deref(), Some("1/2"), "{back}");
    let leg_one = points(back).expect("the standings after leg 1");
    assert!(leg_one > 0, "leg 1 scored: {back}");
    assert!(
        run.states[watches[0]..leg_two]
            .iter()
            .all(|state| text(state, &["page"]) != Some("replays")),
        "the watch did not land on REPLAYS"
    );
    // Leg 2 starts on leg 1's standings and adds to them.
    assert_eq!(
        points(&run.states[leg_two]),
        Some(leg_one),
        "{}",
        run.states[leg_two]
    );
    let end_two = run.states[leg_two..watches[2]]
        .iter()
        .rev()
        .find(|state| offers(state, "ER_RETURN_GRID"))
        .expect("leg 2's end menu");
    assert_eq!(tournament(end_two).as_deref(), Some("2/2"), "{end_two}");
    assert!(
        points(end_two).is_some_and(|total| total > leg_one),
        "the standings after leg 2 count leg 1 and leg 2: {end_two}"
    );
    assert!(!offers(end_two, "ER_NEXT_RACE"), "the last leg: {end_two}");
    // Back from the last leg's watch to its end menu, still the tournament's, and leaving that
    // ends it.
    let back = run.states[watches[2]..]
        .iter()
        .find(|state| offers(state, "ER_RETURN_GRID"))
        .expect("the last watch came back to the last leg's end menu");
    assert_eq!(tournament(back).as_deref(), Some("2/2"), "{back}");
    let last = run.last();
    assert_eq!(stage(last).as_deref(), Some("menu"), "{last}");
    assert_eq!(
        tournament(last),
        None,
        "no tournament outlives its run: {last}"
    );
    // Each leg is recorded once: a pop back to a finished leg does not re-arm its result
    // (ADR-0099, decision 4), or each watch would count the leg's lap again.
    let records = std::fs::read_to_string(run.profile.join("config/oag/records.toml"))
        .expect("the records file");
    let records: toml::Table = toml::from_str(&records).expect("records parse");
    let laps = records["lifetime"]
        .as_array()
        .and_then(|rows| {
            rows.iter()
                .find(|row| row["title"].as_str() == Some("wipeout pulse"))
        })
        .and_then(|row| row["laps"].as_integer());
    assert_eq!(laps, Some(2), "two one-lap legs, each recorded once");
    check_watching_banks_nothing(run, &image, &mods);
}

const TWO_CIRCUIT_CAMPAIGN: &str = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/campaign.tosd", version = "1.0.0" }

[campaign]
id = "twice"
name = "TWICE"

[[grid]]
id = "only"
name = "Only"

[[grid.event]]
slot = [2, 1]
id = "tour"
name = "Tour"
mode = "tournament"
tracks = ["03_Track", "16_Track"]
laps = 1
class = "venom"
unlock = { open = true }
medals = { gold = 1, silver = 2, bronze = 3 }
"#;

/// A tournament's next leg loads straight from the finished leg's end screens, with no menu
/// between, and two things are read there for it, on workers, while the end menu is up:
/// - the race cache fills (`docs/architecture/memory.md`, "Kept across races"): the fill runs
///   before the next leg's load starts, and that load reads entries kept from the first. Fails on
///   a build that fills only on the way back to the menus;
/// - the next leg's circuit is read ahead (`Session::start_next_leg_read_ahead`, the Tenth round
///   and "The next leg's circuit" of `docs/architecture/load-time.md`) and the leg's load takes it.
///   The two legs race different circuits, so a read for the finished leg's own would not count.
///   Fails on a build that starts no read-ahead there.
///
/// The drive leaves the end menu only once both workers are done (`background_reads=idle`), as a
/// player reading it does: a load that starts first stops both, and how long they take is the
/// machine's.
///
/// The memory the cache's budget follows is given (62 GiB installed, 51 free): a budget of 0 names
/// nothing and starts no fill, as designed, so on a machine short of memory there is no fill to
/// check.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_tournaments_next_leg_reads_what_the_finished_leg_left_in_the_race_cache() {
    let Some(image) = pulse() else {
        return;
    };
    let fixture = oag_testdata::scratch::dir("drive-twice-leg-fixture");
    let mods = fixture.join("mods");
    write(
        &mods.join("twice/oag-mod.toml"),
        &WATCH_MOD.replace("test.watched-leg", "test.twice"),
    );
    write(
        &mods.join("twice/campaigns/twice.toml"),
        TWO_CIRCUIT_CAMPAIGN,
    );
    let run = drive_in(
        oag_testdata::scratch::dir("drive-twice-leg"),
        "state.jsonl",
        &image,
        &format!(
            "boot; select campaign; press cross; until page=campaigns; \
             select campaign-custom:test.twice/twice; press cross; until screen=campaign; \
             ticks 60; press cross; until screen.id=ship-select; press cross; \
             until stage=race within 4000; {TO_THE_END_MENU}; \
             until endrace_options=ER_NEXT_RACE within 600; until background_reads=idle within 1000000; \
             expect endrace_option=ER_NEXT_RACE; press cross; \
             until stage=loading within 600; until stage=race within 4000; ticks 5"
        ),
        None,
        &[
            ("OAG_MODS", mods.to_str().expect("a path")),
            ("OAG_TEST_MEMINFO_MIB", "63488,52224"),
            (
                "RUST_LOG",
                "warn,oag_game::app::race_cache=debug,oag_assets::load_trace=trace,\
                 oag_raceplay::load::prefetch=debug,oag_game::race_seed=debug",
            ),
        ],
        &["--autopilot"],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let stderr = run.stderr();
    let lines: Vec<&str> = stderr.lines().collect();
    let budgets: Vec<usize> = (0..lines.len())
        .filter(|&at| lines[at].contains("race cache:") && lines[at].contains("MiB budget"))
        .collect();
    assert_eq!(budgets.len(), 2, "two legs loaded:\n{stderr}");
    let seeded = lines
        .iter()
        .filter(|line| line.contains("race seed: 1 given for a test"))
        .count();
    assert_eq!(seeded, 2, "both legs raced the given seed:\n{stderr}");
    let fill = lines
        .iter()
        .position(|line| line.contains("entries read into the store"))
        .unwrap_or_else(|| {
            panic!(
                "the finished leg's entries were read into the store:\n{}",
                lines
                    .iter()
                    .filter(|line| line.contains("race cache:"))
                    .copied()
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        });
    assert!(
        budgets[0] < fill && fill < budgets[1],
        "the fill runs between the legs, before the next leg's load: fill at {fill}, loads at \
         {budgets:?}"
    );
    let kept = lines[budgets[1]..]
        .iter()
        .filter(|line| line.contains("kept from an earlier load"))
        .count();
    assert!(
        kept > 0,
        "the next leg reads entries kept from the first:\n{}",
        lines[budgets[1]]
    );
    println!("{}\n{} reads kept from the first leg", lines[fill], kept);
    next_legs_circuit_was_read_ahead_and_taken(&lines);
}

/// The read for `16_Track` ran, and the next leg's load took its entries.
fn next_legs_circuit_was_read_ahead_and_taken(lines: &[&str]) {
    let read = lines
        .iter()
        .find(|line| line.contains("race read-ahead:") && line.contains("read for"))
        .unwrap_or_else(|| panic!("no read-ahead ran:\n{}", lines.join("\n")));
    assert!(read.contains("16_Track"), "read for the next leg: {read}");
    let took = lines
        .iter()
        .find(|line| line.contains("race read-ahead: the load took"))
        .unwrap_or_else(|| panic!("the next leg's load took nothing:\n{}", lines.join("\n")));
    let entries: usize = took
        .split("the load took ")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .and_then(|count| count.parse().ok())
        .unwrap_or_else(|| panic!("an entry count in {took}"));
    assert!(entries > 0, "{took}");
    println!("{read}\n{took}");
}
