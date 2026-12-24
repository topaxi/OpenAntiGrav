//! RACE AGAIN and RESTART RACE run the race again over its drawn half, with no load
//! (`docs/ui/endrace-screens.md`, "RACE AGAIN without a load"). `--drive`, no window.
//!
//! Each claim is checked against the same game made to load instead
//! (`OAG_RACE_AGAIN_LOADS`): the same script and seed must give the same state hash on every
//! tick of the race that follows, and only the loading one may show a loading screen.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{Profile, text, verify};
use crate::front_end_seed::{PIN, assert_pinned};

/// Ticks of the race run again whose hashes are compared: past the countdown and into racing.
const COMPARED: u64 = 700;

const ALWAYS_LOAD: (&str, &str) = ("OAG_RACE_AGAIN_LOADS", "1");
const REUSED: &str = "race again: started over the drawn half";

/// RACEBOX's default race (a Single Race on the title's default circuit) to the grid.
const TO_THE_GRID: &str = "boot; select racebox; press cross; until page=race; \
     select launch_race; press cross; until screen=picker; press cross; \
     until screen.id=ship-select; press cross; until stage=race within 4000";

/// The race paused well into its first lap, past the weapon pads that draw from the world's
/// generator, and RESTART RACE chosen.
const RESTART: &str = "ticks 1500; press start; until page=pause within 100; ticks 5; \
     select pause_restart; press cross; until stage=race within 4000";

fn mods_dir(profile: &Profile) -> PathBuf {
    profile.dir.join("no-mods")
}

/// One drive of `script` on `image`: its states and its log. `extra` is added to the game's
/// environment ([`ALWAYS_LOAD`], [`PIN`]); `args` carry `--seed` and the autopilot.
fn run(
    tag: &str,
    image: &Path,
    script: &str,
    args: &[&str],
    mods: Option<&Path>,
    extra: &[(&str, &str)],
) -> (Profile, Vec<Value>) {
    let profile = Profile::new(tag);
    let none = mods_dir(&profile);
    let mut env = vec![
        (
            "OAG_MODS",
            mods.unwrap_or(&none).to_str().expect("a path").to_string(),
        ),
        ("RUST_LOG", "oag_game=debug".to_string()),
    ];
    env.extend(extra.iter().map(|(k, v)| (*k, v.to_string())));
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let (status, states) = profile.drive_with(image, script, args, &env);
    assert!(status.success(), "{tag}: {}", profile.log());
    (profile, states)
}

/// Where the row that runs the race again was last on screen: the pause page, or the end menu
/// with RACE AGAIN focused.
fn pressed(states: &[Value]) -> usize {
    states
        .iter()
        .rposition(|state| {
            text(state, "page") == Some("pause")
                || text(state, "endrace_option") == Some("ER_RACE_AGAIN")
        })
        .expect("the row was on screen")
}

/// The state hash of each tick of the race that followed.
fn hashes(states: &[Value]) -> BTreeMap<u64, String> {
    let mut out = BTreeMap::new();
    for state in &states[pressed(states) + 1..] {
        if text(state, "stage") == Some("race")
            && let (Some(tick), Some(hash)) = (state["sim_tick"].as_u64(), text(state, "hash"))
        {
            out.entry(tick).or_insert_with(|| hash.to_string());
        }
    }
    out
}

fn loading_screens_after_the_press(states: &[Value]) -> usize {
    states[pressed(states) + 1..]
        .iter()
        .filter(|state| text(state, "stage") == Some("loading"))
        .count()
}

/// Drives `script` twice, over the drawn half and loading, and holds the two together.
fn same_ticks_over_the_half_and_loaded(
    tag: &str,
    image: &Path,
    script: &str,
    mods: Option<&Path>,
) -> (Profile, Vec<Value>) {
    let args = ["--seed", "7", "--autopilot"];
    let (profile, over) = run(tag, image, script, &args, mods, &[]);
    let loads_tag = format!("{tag}-loads");
    let (loaded_profile, loaded) = run(&loads_tag, image, script, &args, mods, &[ALWAYS_LOAD]);

    assert!(profile.log().contains(REUSED), "{}", profile.log());
    assert_eq!(
        loading_screens_after_the_press(&over),
        0,
        "{tag}: the race was loaded again"
    );
    assert!(
        !loaded_profile.log().contains(REUSED),
        "{}",
        loaded_profile.log()
    );
    assert!(
        loading_screens_after_the_press(&loaded) > 0,
        "{tag}: the control did not load, so it compares nothing"
    );

    let (over_ticks, loaded_ticks) = (hashes(&over), hashes(&loaded));
    for tick in 1..=COMPARED {
        let a = over_ticks.get(&tick);
        let b = loaded_ticks.get(&tick);
        assert!(
            a.is_some() && b.is_some(),
            "{tag}: tick {tick} was not reported ({a:?}, {b:?})"
        );
        assert_eq!(
            a, b,
            "{tag}: the race over the drawn half left the loaded one at tick {tick}"
        );
    }
    // The first frame after the press is the grid, before the countdown has run.
    let first = over[pressed(&over) + 1..]
        .iter()
        .find(|state| text(state, "stage") == Some("race") && state["sim_tick"].as_u64() < Some(5))
        .expect("the countdown");
    assert!(first["endrace"].is_null(), "{first}");
    (profile, over)
}

fn restart_ticks_as_a_load(tag: &str, image: &Path) {
    let script = format!("{TO_THE_GRID}; {RESTART}; ticks {}; quit", COMPARED + 20);
    same_ticks_over_the_half_and_loaded(tag, image, &script, None);
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and a GPU"]
fn restart_race_over_the_drawn_half_ticks_as_a_loaded_race_does_on_pulse() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    restart_ticks_as_a_load("restart-pulse", &image);
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU"]
fn restart_race_over_the_drawn_half_ticks_as_a_loaded_race_does_on_hd() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    restart_ticks_as_a_load("restart-hd", &image);
}

fn write(path: &Path, body: &str) {
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("directories");
    std::fs::write(path, body).expect("written");
}

/// A campaign of one one-lap Single Race on `track`, so a race finishes in under a minute of
/// ticks and its end menu offers RACE AGAIN with a cell's medal behind it.
fn one_lap_campaign(title: &str, track: &str) -> oag_testdata::scratch::TempDir {
    let fixture = oag_testdata::scratch::dir(&format!("race-again-campaign-{title}"));
    let dir = fixture.join("mods/one-lap");
    write(
        &dir.join("oag-mod.toml"),
        &format!(
            r#"toml-schema = {{ location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }}

[mod]
id = "test.one-lap"
name = "One lap"
version = "1.0.0"
authors = ["test"]
license = "MIT"
description = "One one-lap race, to run again from its end menu."
titles = ["{title}"]
"#
        ),
    );
    write(
        &dir.join("campaigns/one.toml"),
        &format!(
            r#"toml-schema = {{ location = "https://openantigrav.pages.dev/mods/schemas/v1/campaign.tosd", version = "1.0.0" }}

[campaign]
id = "one"
name = "ONE LAP"

[[grid]]
id = "only"
name = "Only"

[[grid.event]]
slot = [2, 1]
id = "race"
name = "Race"
mode = "race"
track = "{track}"
laps = 1
class = "venom"
unlock = {{ open = true }}
medals = {{ gold = 1, silver = 3, bronze = 8 }}
"#
        ),
    );
    fixture
}

/// The one-lap event flown to its end, through the end screens to `EndRace Menu`, and RACE
/// AGAIN. `confirm` is what takes the campaign screen to the race.
fn race_again_script(confirm: &str, ends: &str) -> String {
    format!(
        "boot; select campaign; press cross; until page=campaigns; \
         select campaign-custom:test.one-lap/one; press cross; until screen=campaign; \
         {confirm}; \
         until stage=race within 4000; {ends}; ticks 10; \
         expect endrace_option=ER_RACE_AGAIN; press cross; until stage=race within 4000; \
         ticks {}; quit",
        COMPARED + 20
    )
}

/// RACE AGAIN from a finished campaign race: no loading screen, the same ticks as a load, the
/// cell still behind it (its medal is read again) and both recordings rebuild.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and a GPU"]
fn race_again_from_the_end_menu_ticks_as_a_loaded_race_does_on_pulse() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let fixture = one_lap_campaign("wipeout-pulse", "03_Track");
    let script = race_again_script(
        "ticks 60; press cross; until screen.id=ship-select; press cross",
        "ticks 2300; until endrace=photo within 20000; ticks 100; press cross; ticks 100; press cross; \
         ticks 100; press cross; until endrace_options=ER_RETURN_GRID within 600; ticks 10; \
         press down",
    );
    let (profile, states) = same_ticks_over_the_half_and_loaded(
        "again-pulse",
        &image,
        &script,
        Some(&fixture.join("mods")),
    );
    let last = states.last().expect("a state");
    assert_eq!(
        last["race"]["track"],
        "Data\\Environments\\03_Track\\track.vex"
    );
    // The finished race's recording, written as the old stage went.
    let files = profile.replays();
    assert!(!files.is_empty(), "no recording of the finished race");
    for file in files {
        let replay =
            oag_replay::Replay::from_bytes(&std::fs::read(&file).expect("read")).expect("parses");
        assert_eq!(verify(&image, &replay), Ok(replay.ticks()), "{file:?}");
    }
}

/// A race run over a drawn half can be run again over its own: two RACE AGAINs in a row load
/// nothing, and the second race's end menu still offers RETURN TO GRID, which only a race with
/// its campaign cell does. Both finishes earn a medal on the cell: no `--seed` here, since a
/// seeded race is unofficial and judges nothing, and the race run again must stay official.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and a GPU"]
fn a_campaign_cell_raced_again_twice_keeps_its_cell_on_pulse() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let fixture = one_lap_campaign("wipeout-pulse", "03_Track");
    let end_menu = "ticks 2300; until endrace=photo within 20000; ticks 100; press cross; ticks 100; \
         press cross; ticks 100; press cross; until endrace_options=ER_RETURN_GRID within 600; \
         ticks 10";
    let again = "press down; ticks 10; expect endrace_option=ER_RACE_AGAIN; press cross; \
         until stage=race within 4000; ticks 20";
    let script = format!(
        "boot; select campaign; press cross; until page=campaigns; \
         select campaign-custom:test.one-lap/one; press cross; until screen=campaign; \
         ticks 60; press cross; until screen.id=ship-select; press cross; \
         until stage=race within 4000; {end_menu}; {again}; {end_menu}; {again}; quit"
    );
    let (profile, states) = run(
        "again-twice",
        &image,
        &script,
        &["--autopilot"],
        Some(&fixture.join("mods")),
        // The medal depends on how the race goes; `--seed` would record none.
        &[PIN],
    );
    assert_pinned(&states);
    assert_eq!(
        profile.log().matches(REUSED).count(),
        2,
        "{}",
        profile.log()
    );
    let raced = states
        .iter()
        .position(|state| text(state, "stage") == Some("race"))
        .expect("the race");
    assert!(
        states[raced..]
            .iter()
            .all(|state| text(state, "stage") != Some("loading")),
        "a race run again loaded"
    );
    let log = profile.log();
    let judged: Vec<&str> = log
        .lines()
        .filter_map(|line| line.split_once(" raced, tier "))
        .map(|(_, tier)| tier)
        .collect();
    assert_eq!(judged.len(), 2, "two finished races, each judged: {log}");
    assert!(
        judged.iter().all(|tier| tier.starts_with("Some(")),
        "no medal: {judged:?}"
    );
}

/// As Pulse's, from HD's own campaign screens and `EndRace Menu`.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU"]
fn race_again_from_the_end_menu_ticks_as_a_loaded_race_does_on_hd() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let fixture = one_lap_campaign("wipeout-hd", "16_Track");
    // HD's cell is confirmed on a screen of its own, and its event starts from there.
    let script = race_again_script(
        "ticks 60; press cross; ticks 60; press cross; ticks 60; press cross",
        "ticks 2300; until endrace=other within 20000; ticks 100; press cross; ticks 100; \
         until endrace_options=ER_RACE_AGAIN within 600; ticks 10; press up",
    );
    same_ticks_over_the_half_and_loaded("again-hd", &image, &script, Some(&fixture.join("mods")));
}

/// Every recording `profile` left, oldest first.
fn recordings(profile: &Profile) -> Vec<oag_replay::Replay> {
    profile
        .replays()
        .iter()
        .map(|file| {
            oag_replay::Replay::from_bytes(&std::fs::read(file).expect("read")).expect("parses")
        })
        .collect()
}

/// The team of every grid slot of the race `replay`'s header rebuilds, with the packs
/// [`verify`] mounts.
fn field_of(image: &Path, replay: &oag_replay::Replay) -> Vec<String> {
    let mut options =
        oag_raceplay::Options::for_replay(&replay.header, &image.display().to_string())
            .expect("the header rebuilds");
    options.dlc = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/dlc")];
    oag_raceplay::load(&options)
        .expect("loads")
        .setup
        .slot_teams
}

/// A race run again draws a fresh seed and keeps the field: both recordings say the same
/// roster seed and rebuild the same teams on the same slots, and each verifies from its own
/// header. The same over the drawn half and loading.
fn a_fresh_seed_keeps_the_field(tag: &str, image: &Path) {
    let script = format!(
        "{TO_THE_GRID}; {RESTART}; ticks 700; press start; until page=pause within 100; \
         ticks 5; select pause_quit; press cross; until stage=menu within 600; ticks 30; quit"
    );
    for loads in [false, true] {
        let tag = format!("{tag}-fresh-{loads}");
        let extra: &[(&str, &str)] = if loads { &[ALWAYS_LOAD] } else { &[] };
        // No seed is given: the fresh draw is the claim, and the rest holds for any of them.
        let (profile, _) = run(&tag, image, &script, &["--autopilot"], None, extra);
        assert_eq!(profile.log().contains(REUSED), !loads, "{}", profile.log());
        let recorded = recordings(&profile);
        assert_eq!(recorded.len(), 2, "{tag}: {:?}", profile.replays());
        let rosters: Vec<u64> = recorded
            .iter()
            .map(|replay| {
                replay
                    .header
                    .setup
                    .as_ref()
                    .and_then(|setup| setup.roster_seed)
                    .expect("a roster seed")
            })
            .collect();
        assert_eq!(rosters[0], rosters[1], "{tag}: the field was redrawn");
        assert_ne!(
            recorded[0].header.seed, recorded[1].header.seed,
            "{tag}: the race run again kept the seed too"
        );
        assert_eq!(
            field_of(image, &recorded[0]),
            field_of(image, &recorded[1]),
            "{tag}: the two recordings rebuild different grids"
        );
        for replay in &recorded {
            assert_eq!(
                verify(image, replay),
                Ok(replay.ticks()),
                "{tag}: seed {:#x}",
                replay.header.seed
            );
        }
    }
}

/// A race left for the menus is torn down on a thread, which writes its recording. Closing the
/// game on the menus' first frame waits for that file.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and a GPU"]
fn a_race_quit_just_before_the_game_closes_keeps_its_recording() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let script = format!(
        "{TO_THE_GRID}; ticks 700; press start; until page=pause within 100; \
         ticks 5; select pause_quit; press cross; until stage=menu within 600; quit"
    );
    let held = [
        ("OAG_TEST_RACE_DROP_DELAY_MS", "1000"),
        ("OAG_TEST_REPLAY_KEEP_DELAY_MS", "3000"),
    ];
    let (profile, _) = run("quit-quit", &image, &script, &["--autopilot"], None, &held);
    let recorded = recordings(&profile);
    assert_eq!(recorded.len(), 1, "{:?}", profile.replays());
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and a GPU"]
fn a_restart_on_a_fresh_seed_keeps_the_field_and_records_it_on_pulse() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    a_fresh_seed_keeps_the_field("pulse", &image);
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU"]
fn a_restart_on_a_fresh_seed_keeps_the_field_and_records_it_on_hd() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    a_fresh_seed_keeps_the_field("hd", &image);
}
