//! `oag-game --drive` takes our own menus into a race with no window, and the race that loads is
//! the one the script selected.
//!
//! **`#[ignore]`d and never run in CI.** It needs a disc image.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/^drive_ground_truth::/)'
//! ```
//!
//! Each test spawns the binary, so it goes through the same `Session` a window runs: the race
//! box's own `launch_race`, the loading stage and the race build. What it reads is the game's
//! own report, one JSON line per change (`--state-log`); no picture is parsed. The assertions
//! are on the race the game says the loader was handed once `stage=race`, so a launch that dropped
//! the picked track, the picked craft or the track file reports something else and fails.

use std::path::{Path, PathBuf};
use std::process::Output;

use serde_json::Value;

mod between_steps;
mod hd_campaign_return;
mod licences;
mod load_trace;
mod mod_fallback_switch;
mod mod_list;
mod music;
mod pure_lists;
mod read_ahead;
mod screens;
mod split_ship;
mod tournament;

struct Run {
    output: Output,
    states: Vec<Value>,
    profile: oag_testdata::scratch::TempDir,
}

impl Run {
    fn last(&self) -> &Value {
        self.states.last().expect("the game reported no state")
    }

    /// Why the run did not succeed: its exit status and the lines that are not driver log noise.
    fn why_not_success(&self) -> String {
        format!("{:?}\n{}", self.output.status, self.stderr())
    }

    fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.output.stderr).into_owned()
    }
}

/// Runs the game on `image` with `script` and no window, in a profile of its own.
fn drive(image: &Path, tag: &str, script: &str, tracks: Option<&Path>) -> Run {
    drive_with(image, tag, script, tracks, &[])
}

/// [`drive`] with `env` added to the game's environment.
fn drive_with(
    image: &Path,
    tag: &str,
    script: &str,
    tracks: Option<&Path>,
    env: &[(&str, &str)],
) -> Run {
    drive_args(image, tag, script, tracks, env, &[])
}

/// [`drive_with`] with `args` added to the game's command line.
fn drive_args(
    image: &Path,
    tag: &str,
    script: &str,
    tracks: Option<&Path>,
    env: &[(&str, &str)],
    args: &[&str],
) -> Run {
    drive_run(image, tag, script, tracks, env, args, false)
}

/// [`drive_args`], with the soundtrack read when `soundtrack` is set: the MUSIC page lists what
/// the pool scan found, which a run with no soundtrack never starts.
fn drive_run(
    image: &Path,
    tag: &str,
    script: &str,
    tracks: Option<&Path>,
    env: &[(&str, &str)],
    args: &[&str],
    soundtrack: bool,
) -> Run {
    drive_flags(
        image,
        tag,
        script,
        tracks,
        env,
        args,
        &["--no-audio", "--no-effects", "--no-intro"],
        soundtrack,
    )
}

/// [`drive_run`] with the game's own base `flags`, for a run that leaves the pre-race flyby in.
#[allow(clippy::too_many_arguments)]
fn drive_flags(
    image: &Path,
    tag: &str,
    script: &str,
    tracks: Option<&Path>,
    env: &[(&str, &str)],
    args: &[&str],
    flags: &[&str],
    soundtrack: bool,
) -> Run {
    let scratch = oag_testdata::scratch::dir(&format!("drive-{tag}"));
    drive_in(
        scratch,
        "state.jsonl",
        image,
        script,
        tracks,
        env,
        args,
        flags,
        soundtrack,
    )
}

/// A second run of the game over `run`'s profile, so it finds what the first one saved.
fn drive_again(run: Run, image: &Path, script: &str, env: &[(&str, &str)]) -> Run {
    let flags = ["--no-audio", "--no-effects", "--no-intro"];
    drive_in(
        run.profile,
        "state-again.jsonl",
        image,
        script,
        None,
        env,
        &[],
        &flags,
        false,
    )
}

/// [`drive_flags`] over the profile `scratch`, logging its states to `log_name` there.
#[allow(clippy::too_many_arguments)]
fn drive_in(
    scratch: oag_testdata::scratch::TempDir,
    log_name: &str,
    image: &Path,
    script: &str,
    tracks: Option<&Path>,
    env: &[(&str, &str)],
    args: &[&str],
    flags: &[&str],
    soundtrack: bool,
) -> Run {
    let log = scratch.join(log_name);
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"));
    command
        .arg(image)
        .args(flags)
        .args(["--drive", script])
        .args(args)
        .arg("--state-log")
        .arg(&log)
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"))
        // RACE REMIX surveys every disc image on the search path, which starts at `data/images`
        // relative to where the game runs.
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        // No display: the run must not need one.
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY");
    if !soundtrack {
        command.arg("--no-soundtrack");
    }
    command.envs(env.iter().copied());
    match tracks {
        Some(dir) => command.env("OAG_TRACKS", dir),
        None => command.env("OAG_TRACKS", scratch.join("no-tracks")),
    };
    let output = command.output().expect("running oag-game");
    // A scripted run must not open the host's gamepad: a pad in use there would steer it.
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("gamepad:"),
        "--drive opened a gamepad:\n{stderr}"
    );
    let states = std::fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).expect("a state line is JSON"))
        .collect();
    Run {
        output,
        states,
        profile: scratch,
    }
}

/// Whether the official `oag.remix` mod is checked out (`assets/mods/official`), which the
/// game finds on its default search path from the repository root; a test of its page
/// skips without it.
fn official_remix() -> bool {
    let found = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/mods/official/remix/oag-mod.toml")
        .is_file();
    if !found {
        eprintln!("skipped: the official-mods submodule is not checked out");
    }
    found
}

fn pulse() -> Option<PathBuf> {
    oag_testdata::image("pulse-psp-eu.chd")
}

fn hd() -> Option<PathBuf> {
    oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso")
}

fn text<'a>(state: &'a Value, path: &[&str]) -> Option<&'a str> {
    path.iter()
        .try_fold(state, |at, key| at.get(key))
        .and_then(Value::as_str)
}

/// The frame that opens a selection screen waits on no disc read
/// (`docs/rendering/frame-thread-cpu.md`, "A picker's opening read"): Track Select, Ship Select
/// and the way back each open on a read that landed on a worker before the tap, also after a
/// change of mode asked for another. Fails on a build whose opening frame starts the read
/// itself, which logs that it waited.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_selection_screen_opens_on_a_read_that_has_landed() {
    let Some(image) = pulse() else {
        return;
    };
    let run = drive_with(
        &image,
        "opening-reads",
        "boot; select racebox; press cross; until page=race; \
         until opening_reads=landed; set race.mode=speed_lap; \
         until opening_reads=landed; select launch_race; press cross; \
         until screen.id=track-select; until opening_reads=landed; press cross; \
         until screen.id=ship-select; until opening_reads=landed; press circle; \
         until screen.id=track-select",
        None,
        &[("RUST_LOG", "oag_game=debug")],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let stderr = run.stderr();
    assert!(
        !stderr.contains("opens waiting for its read"),
        "an opening frame waited:\n{stderr}"
    );
    assert_eq!(
        stderr.matches("opens on a read that has landed").count(),
        3,
        "Track Select, Ship Select and Track Select again:\n{stderr}"
    );
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_race_box_launches_the_track_and_craft_it_was_told_to_pick() {
    let Some(image) = pulse() else {
        return;
    };
    let run = drive(
        &image,
        "racebox",
        "boot; select racebox; press cross; until page=race; \
         set race.mode=speed_lap; select launch_race; press cross; \
         until screen=picker; select 03_Track; press cross; \
         until screen.id=ship-select; select Feisar; press cross; \
         until stage=race within 3000; ticks 30",
        None,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let last = run.last();
    assert_eq!(text(last, &["stage"]), Some("race"));
    assert_eq!(text(last, &["race", "title"]), Some("Wipeout Pulse"));
    assert_eq!(
        text(last, &["race", "track"]),
        Some(r"Data\Environments\03_Track\track.vex"),
        "Moa Therma White was picked"
    );
    assert_eq!(text(last, &["race", "team"]), Some("Feisar"));
    assert_eq!(text(last, &["race", "mode"]), Some("speed_lap"));
    // It went through the loading stage, as a window's launch does, and showed both pickers.
    let stages: Vec<&str> = run
        .states
        .iter()
        .filter_map(|state| text(state, &["stage"]))
        .collect();
    assert!(
        stages.windows(2).any(|pair| pair == ["loading", "race"]),
        "{stages:?}"
    );
    let screens: Vec<&str> = run
        .states
        .iter()
        .filter_map(|state| text(state, &["screen", "id"]))
        .collect();
    assert!(
        screens.contains(&"track-select") && screens.contains(&"ship-select"),
        "{screens:?}"
    );
}

/// HD's Racebox TARGET row (its `Eliminations` slider, `200` to `600` by `20`) reaches the race:
/// an Eliminator launched with 400 ends on 400 points, not the slider's minimum. Fails on a build
/// that drops the row's pick on the way to the loader.
#[test]
#[ignore = "needs an HD disc image in data/images/"]
fn the_race_box_target_row_sets_what_an_hd_eliminator_ends_on() {
    let Some(image) = hd() else {
        return;
    };
    let run = drive(
        &image,
        "hd-target",
        "boot; select racebox; press cross; until page=race; \
         set race.mode=eliminator; set race.score_target=400; \
         select launch_race; press cross; \
         until screen=picker; press cross; \
         until screen.id=ship-select; press cross; \
         until stage=race within 3000; ticks 5",
        None,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let race = &run.last()["race"];
    assert_eq!(text(run.last(), &["race", "mode"]), Some("eliminator"));
    assert_eq!(race["target"].as_u64(), Some(400), "{race}");
}

/// Pulse's Racebox RULES row reaches the race: an Eliminator launched with FURY races HD's score
/// Eliminator to 200 points, and PULSE races kills to five. Fails on a build that drops the row's
/// pick on the way from the RACE page to the loader.
#[test]
#[ignore = "needs a Pulse disc image in data/images/"]
fn the_race_box_rules_row_sets_the_eliminator_rule_set_on_pulse() {
    let Some(image) = pulse() else {
        return;
    };
    for (rules, want_rules, want_target) in [("fury", Some("fury"), 200), ("native", None, 5)] {
        let run = drive(
            &image,
            &format!("pulse-rules-{rules}"),
            &format!(
                "boot; select racebox; press cross; until page=race; \
                 set race.mode=eliminator; set race.eliminator_rules={rules}; \
                 select launch_race; press cross; \
                 until screen=picker; press cross; \
                 until screen.id=ship-select; press cross; \
                 until stage=race within 3000; ticks 5"
            ),
            None,
        );
        assert!(run.output.status.success(), "{}", run.why_not_success());
        let race = &run.last()["race"];
        assert_eq!(text(run.last(), &["race", "mode"]), Some("eliminator"));
        assert_eq!(text(race, &["rules"]), want_rules, "{rules}: {race}");
        assert_eq!(
            race["target"].as_u64(),
            Some(want_target),
            "{rules}: {race}"
        );
    }
}

/// A Race Box race runs the example simulation mods in a build with the `extensions`
/// feature, and none without it: the launch through the menus attaches what `--race` does.
/// With the feature, the energy turbo `--give extension` hands over is held and not spent.
/// (2026-10-29: a Race Box race played on `just play`, a build without the feature, ran
/// no module while the log listed the mods as loaded.)
#[test]
#[ignore = "needs a disc image in data/images/ and the assets/mods/examples submodule"]
fn a_race_box_race_runs_the_simulation_mods_only_with_the_extensions_feature() {
    let Some(image) = pulse() else {
        return;
    };
    if oag_testdata::exact("assets/mods/examples/energy-turbo/oag-mod.toml").is_none() {
        return;
    }
    let run = drive_args(
        &image,
        "racebox-mods",
        "boot; select racebox; press cross; until page=race; \
         set race.mode=single_race; select launch_race; press cross; \
         until screen=picker; select 16_Track; press cross; \
         until screen.id=ship-select; select Feisar; press cross; \
         until stage=race within 3000; ticks 300",
        None,
        &[],
        &["--give", "extension"],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let race = &run.last()["race"];
    let mods: Vec<&str> = race["mods"]
        .as_array()
        .map(|mods| mods.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if cfg!(feature = "extensions") {
        assert_eq!(mods, ["oag.energy-turbo", "oag.wall-penalty"], "{race}");
        assert_eq!(text(race, &["pickup"]), Some("Extension"), "{race}");
    } else {
        assert!(mods.is_empty(), "{race}");
        assert!(
            run.stderr().contains(
                "its simulation module does not run, this build has no `extensions` feature"
            ),
            "a build without the feature says so"
        );
    }
}

/// The HD race the flyby tests start, run for 300 frames with `args`: the race's tick count.
/// The flyby is left in (no `--no-intro`).
fn hd_flyby_ticks(tag: &str, args: &[&str]) -> Option<u64> {
    let image = hd()?;
    let script = "boot; select racebox; press cross; until page=race; \
         select launch_race; press cross; \
         until screen=picker; press cross; \
         until screen.id=ship-select; press cross; \
         until stage=race within 3000; ticks 300";
    let run = drive_flags(
        &image,
        tag,
        script,
        None,
        &[],
        args,
        &["--no-audio", "--no-effects"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    assert_eq!(text(run.last(), &["stage"]), Some("race"), "{}", run.last());
    Some(run.last()["sim_tick"].as_u64().unwrap_or(0))
}

/// HD's pre-race flyby repeats until a press, so a run with nobody to press it stood on the
/// camera tour for ever. `--autopilot` presses the skip: the race's world ticks within a few
/// hundred frames of the race's start.
#[test]
#[ignore = "needs an HD disc image in data/images/"]
fn an_hd_race_under_autopilot_leaves_the_flyby() {
    let Some(ticks) = hd_flyby_ticks("hd-flyby-autopilot", &["--autopilot"]) else {
        return;
    };
    assert!(
        ticks > 100,
        "the autopilot's skip ends the flyby: {ticks} ticks"
    );
}

/// The other half: without the flag nothing presses, and the flyby holds the world at its first tick.
#[test]
#[ignore = "needs an HD disc image in data/images/"]
fn an_hd_race_with_nobody_to_press_stays_in_the_flyby() {
    let Some(ticks) = hd_flyby_ticks("hd-flyby-held", &[]) else {
        return;
    };
    assert_eq!(
        ticks, 0,
        "nothing presses: the world stands at its first tick"
    );
}

/// The process does not exit under a GPU worker: the race's EndRace prefetch is held up for three
/// seconds (a debug-build hook, `OAG_TEST_PREFETCH_DELAY_MS`), the script ends first, and the
/// game says it waited for the worker and exits 0. Dropping `gpu_workers::finish` from `main`
/// removes the line and, on a machine slow enough, the exit status with it.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_process_waits_for_a_running_gpu_worker_before_it_exits() {
    let Some(image) = pulse() else {
        return;
    };
    let race = "boot; select racebox; press cross; until page=race; \
         set race.mode=speed_lap; select launch_race; press cross; \
         until screen=picker; select 03_Track; press cross; \
         until screen.id=ship-select; select Feisar; press cross; \
         until stage=race within 3000; ticks 5";
    let slow = [("OAG_TEST_PREFETCH_DELAY_MS", "3000")];
    for (tag, script) in [
        ("exit-in-race", race.to_string()),
        ("exit-after-escape", format!("{race}; escape; ticks 5")),
    ] {
        let run = drive_with(&image, tag, &script, None, &slow);
        assert!(
            run.output.status.success(),
            "{tag}: {}",
            run.why_not_success()
        );
        assert!(
            run.stderr().contains("waiting for GPU workers before exit"),
            "{tag}: the exit did not wait for the prefetch:\n{}",
            run.stderr()
        );
    }
}

/// A run that ends on the loading screen waits for the race load: its texture sink is inside the
/// driver, and exiting under it crashes NVIDIA's Vulkan driver (`docs/tools/web.md`, "Exit and GPU
/// workers"). On any GPU the line names the worker, so this needs no crash to fail; the load is
/// held up (a debug-build hook) so the script always ends first.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_process_waits_for_the_race_load_before_it_exits() {
    let Some(image) = pulse() else {
        return;
    };
    let run = drive_with(
        &image,
        "exit-in-load",
        "boot; select racebox; press cross; until page=race; \
         set race.mode=speed_lap; select launch_race; press cross; \
         until screen=picker; select 03_Track; press cross; \
         until screen.id=ship-select; select Feisar; press cross; \
         until stage=loading within 3000",
        None,
        &[("OAG_TEST_RACE_LOAD_DELAY_MS", "2000")],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    assert!(
        run.stderr()
            .lines()
            .any(|line| line.contains("waiting for GPU workers before exit")
                && line.contains("\"race-load\"")),
        "the exit did not wait for the race load:\n{}",
        run.stderr()
    );
}

/// A load that is still running when the process starts to leave stops at its next stage instead
/// of finishing: the load is held at each stage (a debug-build hook,
/// `OAG_TEST_RACE_LOAD_STAGE_DELAY_MS`), the script ends during the first hold, and the
/// game says it waited for `race-load` but never reports the later stages. Dropping the checks
/// from `stages::reach` lets the load run to `CraftsBuilt`, three holds later.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_race_load_stops_at_its_next_stage_when_the_process_exits() {
    let Some(image) = pulse() else {
        return;
    };
    let run = drive_with(
        &image,
        "exit-stops-load",
        "boot; select racebox; press cross; until page=race; \
         set race.mode=speed_lap; select launch_race; press cross; \
         until screen=picker; select 03_Track; press cross; \
         until screen.id=ship-select; select Feisar; press cross; \
         until stage=loading within 3000",
        None,
        &[
            ("OAG_TEST_RACE_LOAD_STAGE_DELAY_MS", "1500"),
            ("RUST_LOG", "oag_raceplay=debug,info"),
        ],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let stderr = run.stderr();
    assert!(
        stderr
            .lines()
            .any(|line| line.contains("waiting for GPU workers before exit")
                && line.contains("\"race-load\"")),
        "the exit did not wait for the race load:\n{stderr}"
    );
    assert!(
        stderr.contains("race load reached TrackRead"),
        "the load never started:\n{stderr}"
    );
    assert!(
        !stderr.contains("race load reached TrackBuilt"),
        "the load ran on after the process started to exit:\n{stderr}"
    );
    assert!(
        !stderr.contains("the process is exiting"),
        "a stopped load is not a failure a player reads:\n{stderr}"
    );
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn race_remix_launches_a_track_file_from_its_custom_title() {
    let Some(image) = pulse() else {
        return;
    };
    if !official_remix() {
        return;
    }
    let tracks = Path::new(env!("CARGO_MANIFEST_DIR")).join("../trackfile/tests/fixtures");
    let run = drive(
        &image,
        "remix-file",
        "boot; select remix; press cross; until page=oag.remix/remix; \
         set mod.oag.remix.track_title=CUSTOM; set mod.oag.remix.track=oval.track.toml; \
         select launch_remix; press cross; until stage=race within 3000; ticks 30",
        Some(&tracks),
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let last = run.last();
    assert_eq!(text(last, &["stage"]), Some("race"));
    assert!(
        text(last, &["race", "track_file"]).is_some_and(|path| path.ends_with("oval.track.toml")),
        "the picked track file is the one raced: {last}"
    );
}

/// MODE Zone on RACE REMIX's CUSTOM title races the file's loop as the Zone circuit:
/// the launch used to log "a custom track has no Zone circuit" and stay on the page.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn race_remix_launches_a_track_file_in_zone_mode() {
    let Some(image) = pulse() else {
        return;
    };
    if !official_remix() {
        return;
    }
    let tracks = Path::new(env!("CARGO_MANIFEST_DIR")).join("../trackfile/tests/fixtures");
    let run = drive(
        &image,
        "remix-file-zone",
        "boot; select remix; press cross; until page=oag.remix/remix; \
         set mod.oag.remix.mode=zone; \
         set mod.oag.remix.track_title=CUSTOM; set mod.oag.remix.track=oval.track.toml; \
         select launch_remix; press cross; until stage=race within 3000; ticks 30",
        Some(&tracks),
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let last = run.last();
    assert_eq!(text(last, &["stage"]), Some("race"));
    assert_eq!(text(last, &["race", "mode"]), Some("zone"));
    assert!(
        text(last, &["race", "track_file"]).is_some_and(|path| path.ends_with("oval.track.toml")),
        "the picked track file is the one raced: {last}"
    );
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_row_that_does_not_exist_and_a_wait_that_never_ends_fail_with_the_state() {
    let Some(image) = pulse() else {
        return;
    };
    let missing = drive(
        &image,
        "no-row",
        "boot; select racebox; press cross; until page=race; select nonesuch within 30",
        None,
    );
    assert!(!missing.output.status.success());
    let why = missing.stderr();
    assert!(
        why.contains("no row \"nonesuch\"") && why.contains("race.mode"),
        "{why}"
    );
    assert!(
        why.contains("last state:") && why.contains("\"page\":\"race\""),
        "{why}"
    );

    let stuck = drive(
        &image,
        "timeout",
        "boot; until page=nowhere within 40",
        None,
    );
    assert!(!stuck.output.status.success());
    let why = stuck.stderr();
    assert!(
        why.contains("timed out after 40 ticks") && why.contains("\"page\":\"main\""),
        "{why}"
    );
}

/// A GPU device lost mid-race ends the run with its loss said, no panic, the race's replay and a
/// note for the next run written. Fails on a build with no device-lost handling: wgpu's own
/// handler panics on the first call into the dead device.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_device_lost_mid_race_saves_the_replay_and_ends_without_a_panic() {
    let Some(image) = pulse() else {
        return;
    };
    let run = drive(
        &image,
        "device-lost-race",
        "boot; select racebox; press cross; until page=race; \
         select launch_race; press cross; \
         until screen=picker; select 03_Track; press cross; \
         until screen.id=ship-select; select Feisar; press cross; \
         until stage=race within 3000; ticks 400; lose-device; ticks 30",
        None,
    );
    let why = run.stderr();
    assert!(!run.output.status.success(), "the script must not finish");
    assert!(
        !why.contains("panicked") && !why.contains("Handling wgpu errors as fatal"),
        "the lost device panicked:\n{why}"
    );
    assert!(
        why.contains("the graphics device was lost"),
        "the loss was not said:\n{why}"
    );
    assert_eq!(text(run.last(), &["stage"]), Some("race"));
    let scratch = &run.profile;
    assert!(
        scratch.join("config/oag/device-lost.txt").is_file(),
        "no note for the next run"
    );
    let records =
        std::fs::read_to_string(scratch.join("config/oag/records.toml")).expect("the records file");
    assert!(
        !records.contains("records = []"),
        "the race's result was not written to the records, as leaving it would:\n{records}"
    );
    let replays = scratch.join("data/oag/replays/auto");
    let kept = std::fs::read_dir(&replays)
        .map(|dir| dir.count())
        .unwrap_or(0);
    assert!(kept > 0, "no replay of the race was kept under {replays:?}");
}

/// The labels of the remix TRACK row in every state that shows it, in order.
fn remix_tracks(run: &Run) -> Vec<Vec<String>> {
    let mut seen: Vec<Vec<String>> = Vec::new();
    for state in &run.states {
        let rows = state.pointer("/screen/rows").and_then(Value::as_array);
        let Some(track) = rows.and_then(|rows| {
            rows.iter().find(|row| {
                row.get("setting").and_then(Value::as_str) == Some("mod.oag.remix.track")
            })
        }) else {
            continue;
        };
        let labels: Vec<String> = (track.get("values").and_then(Value::as_array))
            .into_iter()
            .flatten()
            .filter_map(|value| value.get("label").and_then(Value::as_str))
            .map(str::to_string)
            .collect();
        if seen.last() != Some(&labels) {
            seen.push(labels);
        }
    }
    seen
}

/// The labels of RACE CAMPAIGN's picker each time it was on screen, in order, one entry per
/// distinct listing. On Pulse the page always exists (its NEW CAMPAIGN row), so what a mod adds
/// or takes away is its own rows.
fn campaign_picker_listings(run: &Run) -> Vec<Vec<String>> {
    let mut seen: Vec<Vec<String>> = Vec::new();
    for state in run
        .states
        .iter()
        .filter(|s| text(s, &["page"]) == Some("campaigns"))
    {
        let Some(rows) = state.pointer("/screen/rows").and_then(Value::as_array) else {
            continue;
        };
        let labels: Vec<String> = rows
            .iter()
            .filter_map(|row| row.get("label").and_then(Value::as_str))
            .map(str::to_string)
            .collect();
        if !labels.is_empty() && seen.last() != Some(&labels) {
            seen.push(labels);
        }
    }
    seen
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_mods_page_turns_a_mod_off_and_on_and_what_it_adds_goes_and_comes_back_live() {
    let Some(image) = pulse() else {
        return;
    };
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/mods/examples");
    if !examples.join("hillside/oag-mod.toml").is_file() {
        eprintln!("skipped: the mod-examples submodule is not checked out");
        return;
    }
    if !official_remix() {
        return;
    }
    // Hillside is a track-only mod; NIGHT RUN (example-campaign) races its track.
    let run = drive(
        &image,
        "mods-switch",
        "boot; select campaign; press cross; until page=campaigns; ticks 5; press circle; \
         until page=main; \
         select remix; press cross; until page=oag.remix/remix; \
         set mod.oag.remix.track_title=CUSTOM; ticks 120; press circle; until page=main; \
         select mods; press cross; until page=mods; \
         select oag.hillside; press square; ticks 5; expect page=mods; expect focus=oag.hillside; \
         press cross; until page=mod_detail; press circle; until page=mods; \
         expect focus=oag.hillside; press circle; until page=main; \
         select campaign; press cross; until screen=campaign; ticks 5; press circle; \
         until screen!=campaign; until page=main; \
         select remix; press cross; until page=oag.remix/remix; ticks 60; press circle; \
         until page=main; \
         select mods; press cross; until page=mods; \
         select oag.hillside; press cross; until page=mod_detail; set mods.enabled=on; \
         set mods.selected=oag.wall-penalty; press circle; until page=mods; \
         expect focus=oag.wall-penalty; press circle; until page=main; \
         select campaign; press cross; until page=campaigns; ticks 5; press circle; \
         until page=main; select mods; press cross; until page=mods; \
         select oag.energy-turbo; press square; ticks 5; expect focus=oag.energy-turbo",
        None,
    );
    assert!(run.output.status.success(), "{}", run.stderr());
    mod_list::check_the_list_order(&run);
    let tracks = remix_tracks(&run);
    let has = |labels: &[String], name: &str| labels.iter().any(|l| l.contains(name));
    let custom: Vec<&Vec<String>> = tracks.iter().filter(|labels| has(labels, "OCTA")).collect();
    assert!(
        custom.first().is_some_and(|l| has(l, "HILLSIDE")),
        "CUSTOM lists Hillside's track while it is on: {tracks:?}"
    );
    assert!(
        custom.last().is_some_and(|l| !has(l, "HILLSIDE")),
        "and not once it is off, the campaign's own track kept: {tracks:?}"
    );
    let listings = campaign_picker_listings(&run);
    let has_night_run = |labels: &Vec<String>| labels.iter().any(|l| l == "NIGHT RUN");
    // With Hillside off NIGHT RUN is the only mod campaign refused, so there is no picker:
    // RACE CAMPAIGN opens the disc's campaign in one press, and the picker is back once it is on.
    let page = |s: &Value| text(s, &["page"]) == Some("campaigns");
    let picker_visits = run
        .states
        .windows(2)
        .filter(|pair| !page(&pair[0]) && page(&pair[1]))
        .count();
    assert_eq!(picker_visits, 2, "{listings:?}");
    assert!(
        !listings.is_empty() && listings.iter().all(has_night_run),
        "NIGHT RUN's row is listed whenever the picker is: {listings:?}"
    );
    assert!(
        run.states
            .iter()
            .any(|s| text(s, &["screen", "kind"]) == Some("campaign")),
        "with Hillside off RACE CAMPAIGN goes straight to the disc's campaign, no picker"
    );
    assert!(
        listings
            .iter()
            .all(|l| l.iter().any(|label| label == "NEW CAMPAIGN")),
        "the editor's row stays: {listings:?}"
    );
    let why = run.stderr();
    assert!(
        why.contains("\"oag.hillside\" is turned off on the MODS page"),
        "the campaign is refused by name, saying why: {why}"
    );
    let saved = std::fs::read_to_string(run.profile.join("config/oag/settings.toml"))
        .expect("the run saved its settings");
    let saved: toml::Table = saved.parse().unwrap();
    let disabled: Vec<&str> = (saved["mods"]["disabled"].as_array().into_iter().flatten())
        .filter_map(toml::Value::as_str)
        .collect();
    assert_eq!(
        disabled,
        ["oag.energy-turbo"],
        "Hillside turned back on, and the mod Square turned off from the list"
    );
}

/// The SCREEN SIZE row, stepped the way a pad steps it, reaches the settings file and the menus'
/// own picture: it opens on Pulse's 100, a step to 90 saves `[graphics] hud_safe_area`, and the
/// reported row reads 90. Dropping the session's `graphics.hud_safe_area` arm leaves the file
/// without the key.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_screen_size_row_saves_hud_safe_area() {
    let Some(image) = pulse() else {
        return;
    };
    let run = drive(
        &image,
        "screen-size",
        "boot; select options; press cross; until page=options; \
         select display; press cross; until page=display; \
         set graphics.hud_safe_area=90; ticks 5; expect page=display",
        None,
    );
    assert!(run.output.status.success(), "{}", run.stderr());
    let value = |state: &Value| {
        state["screen"]["rows"]
            .as_array()
            .and_then(|rows| {
                rows.iter()
                    .find(|row| row["setting"] == "graphics.hud_safe_area")
            })
            .map(|row| row["value"].as_str().unwrap_or_default().to_string())
    };
    let seen: Vec<String> = run.states.iter().filter_map(value).collect();
    assert_eq!(
        seen.first().map(String::as_str),
        Some("100"),
        "opens on Pulse's own default"
    );
    assert_eq!(
        seen.last().map(String::as_str),
        Some("90"),
        "and ends where the pad left it"
    );
    let saved = std::fs::read_to_string(run.profile.join("config/oag/settings.toml"))
        .expect("the run saved its settings");
    let saved: toml::Table = saved.parse().unwrap();
    assert_eq!(
        saved["graphics"]["hud_safe_area"].as_integer(),
        Some(90),
        "the step wrote the setting: {saved}"
    );
}

/// The rightmost pixel of the HUD's cyan shield bar in the lower right of a frame, which is
/// where the bar's end sits. Pulse's `speed` bar draws pure cyan there at every size.
fn shield_bar_right_edge(path: &Path) -> u32 {
    let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("a PNG");
    let mut pixels = vec![0; reader.output_buffer_size().expect("a buffer size")];
    let info = reader.next_frame(&mut pixels).expect("a frame");
    let channels = info.color_type.samples();
    let (width, height) = (info.width as usize, info.height as usize);
    let mut right = 0;
    for y in height * 3 / 4..height {
        for x in width * 11 / 20..width {
            let at = (y * width + x) * channels;
            let (r, g, b) = (pixels[at], pixels[at + 1], pixels[at + 2]);
            if r < 60 && g > 200 && b > 200 {
                right = right.max(x as u32);
            }
        }
    }
    right
}

/// A race parked behind the menus takes the SCREEN SIZE row the moment it resumes: the same race,
/// paused, through OPTIONS, DISPLAY, back and resumed, draws its HUD pulled in from the screen's
/// edge. Dropping the per-frame `Overlay::set_safe_area` leaves the resumed HUD at the scale the
/// race loaded with.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_race_resumed_from_the_pause_menu_draws_its_hud_at_the_new_screen_size() {
    let Some(image) = pulse() else {
        return;
    };
    let shots = oag_testdata::scratch::dir("drive-screen-size-live");
    let (before, after) = (shots.join("before.png"), shots.join("after.png"));
    let run = drive(
        &image,
        "screen-size-live",
        &format!(
            "boot; select racebox; press cross; until page=race; select launch_race; press cross; \
             until screen=picker; press cross; until screen.id=ship-select; press cross; \
             until stage=race within 4000; ticks 300; screenshot {}; \
             press start; until stage=menu within 300; ticks 20; \
             select pause_options; press cross; until page=options; \
             select display; press cross; until page=display; \
             set graphics.hud_safe_area=90; press circle; until page=options; \
             press circle; until page=pause; press start; until stage=race within 300; \
             ticks 30; screenshot {}",
            before.display(),
            after.display()
        ),
        None,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let (was, now) = (
        shield_bar_right_edge(&before),
        shield_bar_right_edge(&after),
    );
    assert!(
        was > 0 && now + 30 < was,
        "the shield bar's end moved in from {was} to {now}"
    );
}

/// A texture pack switched on the MODS page changes the front end's faces at once, and
/// switched off puts the disc's back: the faces are built with the shell, so the switch
/// reloads it. The loader report names every face drawn from the pack.
#[test]
#[ignore = "needs a disc image in data/images/ and the Pulse pack (just fetch-texture-packs)"]
fn the_mods_page_turns_a_texture_pack_on_and_off_and_the_front_ends_faces_follow_live() {
    let Some(image) = pulse() else {
        return;
    };
    let id = "ppsspp.wipeout-pulse-upscale-version";
    let pack = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/texture-packs/WipEout-Pulse-Upscale-Version/textures.ini");
    if !pack.is_file() {
        eprintln!(
            "skipped: {} is absent (just fetch-texture-packs)",
            pack.display()
        );
        return;
    }
    let run = drive_with(
        &image,
        "mods-texture-pack",
        &format!(
            "boot; ticks 5; select mods; press cross; until page=mods; \
             select {id}; press cross; until page=mod_detail; \
             set mods.enabled=on; ticks 5; expect page=mod_detail; \
             set mods.enabled=off; ticks 5; expect page=mod_detail; press circle; \
             until page=mods; expect focus={id}; press circle; until page=main"
        ),
        None,
        &[("RUST_LOG", "warn,oag_game=info,oag_raceplay=debug")],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let stderr = run.stderr();
    let turned_on = stderr
        .find(&format!("mod {id}: turned on"))
        .unwrap_or_else(|| panic!("the pack was never turned on:\n{stderr}"));
    let turned_off = stderr
        .find(&format!("mod {id}: turned off"))
        .unwrap_or_else(|| panic!("the pack was never turned off:\n{stderr}"));
    let from_pack = |text: &str| {
        text.lines()
            .filter(|line| line.contains(".fnt") && line.contains("from the texture pack"))
            .count()
    };
    let art_from_pack = |text: &str| {
        text.lines()
            .filter(|line| line.contains(".mip") && line.contains("from the texture pack, for"))
            .count()
    };
    assert_eq!(
        from_pack(&stderr[..turned_on]),
        0,
        "the boot is the disc's own:\n{stderr}"
    );
    assert!(
        from_pack(&stderr[turned_on..turned_off]) >= 1,
        "turning the pack on redraws the faces from it:\n{stderr}"
    );
    assert_eq!(
        from_pack(&stderr[turned_off..]),
        0,
        "turning it off builds the disc's faces again:\n{stderr}"
    );
    assert_eq!(
        art_from_pack(&stderr[..turned_on]),
        0,
        "the boot's sheet is the disc's:\n{stderr}"
    );
    assert!(
        art_from_pack(&stderr[turned_on..turned_off]) >= 1,
        "turning the pack on rebuilds the sprite sheet from it:\n{stderr}"
    );
    assert_eq!(
        art_from_pack(&stderr[turned_off..]),
        0,
        "turning it off builds the disc's sheet again:\n{stderr}"
    );
}

/// The ticks a Pulse main menu waits before it starts a demo (`oag_title::demo::Demo::PULSE`).
const PULSE_IDLE_TICKS: u32 = 60 * 60;

/// The states of a run that were `stage=race` with `demo=running`.
fn demo_races(run: &Run) -> Vec<&Value> {
    run.states
        .iter()
        .filter(|state| text(state, &["demo"]) == Some("running"))
        .collect()
}

/// An untouched main menu starts an attract demo after the title's idle time, and the demo is a
/// race with nobody in it: no slot a person flies, every craft flown by the AI. Fails on a build
/// that never launches one, or whose race still seats a person.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn an_idle_main_menu_launches_a_demo_with_nobody_in_it() {
    let Some(image) = pulse() else {
        return;
    };
    let run = drive(
        &image,
        "demo-idle",
        &format!(
            "boot; ticks {before}; expect stage=menu; expect page=main; ticks 20; \
             until stage=race within 3000; expect demo=running; expect humans=0; expect hud=off; \
             expect race.mode=single_race; ticks 300",
            before = PULSE_IDLE_TICKS - 10,
        ),
        None,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let stages: Vec<&str> = run
        .states
        .iter()
        .filter_map(|state| text(state, &["stage"]))
        .collect();
    assert!(
        stages.windows(2).any(|pair| pair == ["loading", "race"]),
        "the demo went through the loading stage: {stages:?}"
    );
    let demo = demo_races(&run);
    assert!(!demo.is_empty(), "no demo race was reported");
    assert!(
        demo.iter().all(|state| state["humans"] == 0),
        "a demo seated a person"
    );
    // The race ran: its hash moved with every tick.
    let hashes: std::collections::BTreeSet<_> = demo
        .iter()
        .filter_map(|state| text(state, &["hash"]))
        .collect();
    assert!(hashes.len() > 100, "the demo's race did not tick");
}

/// A press before the threshold starts the count again, so a menu touched every minute never
/// launches one.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_press_on_the_main_menu_restarts_the_idle_count() {
    let Some(image) = pulse() else {
        return;
    };
    let run = drive(
        &image,
        "demo-reset",
        &format!(
            "boot; ticks {first}; press down; ticks {second}; expect stage=menu; \
             ticks {rest}; until stage=race within 3000; expect demo=running",
            first = PULSE_IDLE_TICKS - 600,
            second = PULSE_IDLE_TICKS - 100,
            rest = 200,
        ),
        None,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
}

/// Any input in a demo returns to the main menu, and is not also read by it: a pad button (START
/// would pause a race), a key no button is bound to, the mouse moving and a click. Each is its own
/// run, since the first ends the demo.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn any_input_in_a_demo_returns_to_the_main_menu() {
    let Some(image) = pulse() else {
        return;
    };
    for (tag, input) in [
        ("pad", "press start"),
        ("key", "key"),
        ("mouse", "mouse 300 200"),
        ("click", "click"),
    ] {
        let run = drive(
            &image,
            &format!("demo-exit-{tag}"),
            &format!(
                "boot; ticks {PULSE_IDLE_TICKS}; until stage=race within 3000; ticks 60; \
                 expect demo=running; {input}; until stage=menu within 300; expect page=main; \
                 ticks 30; expect page=main"
            ),
            None,
        );
        assert!(
            run.output.status.success(),
            "{tag}: {}",
            run.why_not_success()
        );
        let last = run.last();
        assert_eq!(text(last, &["stage"]), Some("menu"), "{tag}");
        assert_eq!(
            text(last, &["page"]),
            Some("main"),
            "{tag}: back on the main menu, not paused"
        );
        assert_eq!(text(last, &["demo"]), None, "{tag}");
    }
}

/// `--demo` skips the front end, starts in a demo and goes on to the next when one ends, never
/// touching the menus in between: the run is a chain of races on different circuits, through the
/// loading stage each time. Any input then hands it back to the main menu.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_demo_flag_chains_demos_until_somebody_takes_over() {
    let Some(image) = pulse() else {
        return;
    };
    let length = 120 * 60;
    let run = drive_args(
        &image,
        "demo-flag",
        &format!(
            "until stage=race within 3000; expect demo=running; expect humans=0; expect hud=off; \
             ticks {}; until demo=running within 3000; ticks 100; key; \
             until stage=menu within 300; expect page=main",
            length + 100
        ),
        None,
        &[],
        &["--demo"],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let mut stages: Vec<&str> = run
        .states
        .iter()
        .filter_map(|state| text(state, &["stage"]))
        .collect();
    stages.dedup();
    let first_menu = stages
        .iter()
        .position(|stage| *stage == "menu")
        .expect("a menu at the end");
    assert_eq!(
        first_menu,
        stages.len() - 1,
        "no menu between the demos, only after the input: {stages:?}"
    );
    assert!(
        stages
            .windows(3)
            .any(|three| three == ["race", "loading", "race"]),
        "the first demo's end loaded the next: {stages:?}"
    );
    let tracks: std::collections::BTreeSet<_> = demo_races(&run)
        .iter()
        .filter_map(|state| text(state, &["race", "track"]))
        .collect();
    assert!(
        tracks.len() >= 2,
        "two demos on different circuits: {tracks:?}"
    );
}

/// A demo leaves nothing in the profile: where a race left mid-way (here by a lost device, as
/// `a_device_lost_mid_race_saves_the_replay_and_ends_without_a_panic` leaves one) writes its
/// result into the records and a replay, a demo writes neither, and no ghost. Held by two gates
/// (`result_saved` set at the demo's start, `Session::race_is_unofficial`); dropping both fails it.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_demo_left_mid_way_writes_nothing_to_the_profile() {
    let Some(image) = pulse() else {
        return;
    };
    let run = drive_args(
        &image,
        "demo-writes-nothing",
        "until stage=race within 3000; expect demo=running; ticks 400; lose-device; ticks 30",
        None,
        &[],
        &["--demo"],
    );
    assert!(!run.output.status.success(), "the script must not finish");
    assert_eq!(text(run.last(), &["demo"]), Some("running"));
    let scratch = &run.profile;
    let records =
        std::fs::read_to_string(scratch.join("config/oag/records.toml")).unwrap_or_default();
    assert!(
        !records.contains("[[records]]"),
        "the demo wrote into the records:\n{records}"
    );
    for dir in ["data/oag/replays/auto", "config/oag/ghosts"] {
        let kept = std::fs::read_dir(scratch.join(dir)).map_or(0, Iterator::count);
        assert_eq!(kept, 0, "the demo left {kept} file(s) under {dir}");
    }
}

/// `--wallpaper`: input is ignored (a pad button, a key, the mouse, a click all leave the demo
/// running), Escape quits, and the HUD is not drawn.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_wallpaper_ignores_input_and_quits_on_escape() {
    let Some(image) = pulse() else {
        return;
    };
    let run = drive_args(
        &image,
        "wallpaper",
        "until stage=race within 3000; expect demo=running; ticks 100; \
         key; click; mouse 5 5; press start; press cross; ticks 30; \
         expect stage=race; expect demo=running; escape",
        None,
        &[],
        &["--wallpaper"],
    );
    let stderr = run.stderr();
    assert!(
        stderr.contains("escape: the game quit"),
        "Escape ended the run, which nothing else did:\n{stderr}"
    );
    assert!(
        !stderr.contains("expect") && !stderr.contains("does not hold"),
        "input left the wallpaper:\n{stderr}"
    );
    assert!(
        run.states
            .iter()
            .all(|state| text(state, &["stage"]) != Some("menu")),
        "the wallpaper reached the menu"
    );
}

/// The same idle launch on HD (Pulse's 60 s, inherited).
#[test]
#[ignore = "needs an HD disc image in data/images/"]
fn an_idle_main_menu_launches_a_demo_on_hd() {
    if let Some(image) = hd() {
        let run = drive(
            &image,
            "demo-idle-hd",
            &format!(
                "boot; ticks {PULSE_IDLE_TICKS}; until stage=race within 3000; expect demo=running; \
                 expect humans=0; expect hud=off; ticks 30"
            ),
            None,
        );
        assert!(run.output.status.success(), "hd: {}", run.why_not_success());
    }
}

/// The same idle launch on Omega, whose `DemoConfig.xml` authors 30 s: the demo is on screen
/// well before a minute, not after. Fails when the authored timeout is not laid over the title's.
#[test]
#[ignore = "needs data/extracted/ps4"]
fn an_idle_main_menu_launches_a_demo_at_omegas_authored_30_seconds() {
    let omega = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/extracted/ps4");
    if omega.exists() {
        let run = drive(
            &omega,
            "demo-idle-omega",
            "boot; ticks 1780; expect stage=menu; ticks 20; until stage=race within 100; \
             expect demo=running; expect humans=0; expect hud=off; ticks 30",
            None,
        );
        assert!(
            run.output.status.success(),
            "omega: {}",
            run.why_not_success()
        );
    }
}

fn omega() -> Option<PathBuf> {
    oag_testdata::exact("data/extracted/ps4")
}

/// Every state line the game reported, as `(stage, frontend state, screen kind)`.
fn stages(run: &Run) -> Vec<(String, Option<String>, Option<String>)> {
    run.states
        .iter()
        .map(|state| {
            (
                text(state, &["stage"]).unwrap_or_default().to_string(),
                text(state, &["frontend"]).map(str::to_string),
                text(state, &["screen", "kind"]).map(str::to_string),
            )
        })
        .collect()
}

/// Choosing 2048 at Omega's `Campaign Selection` opens the 2048 campaign map (`newFEshell`, in
/// the front end's own stage), and Back lands on the chooser again with the menus intact.
/// Fails on a build whose chooser has no hand-off: it stays in the menus and the map is never
/// reached.
#[test]
#[ignore = "needs the decrypted PS4 package pair"]
fn omegas_chooser_opens_the_2048_map_and_back_returns_to_it() {
    let Some(image) = omega() else {
        return;
    };
    let run = drive(
        &image,
        "omega-map-back",
        "boot; select campaign; press cross; until screen=campaign; ticks 20; press cross; \
         until frontend=newFEshell; ticks 20; press circle; until stage=menu; ticks 5",
        None,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let stages = stages(&run);
    let at_map = stages
        .iter()
        .position(|(stage, frontend, _)| {
            stage == "frontend" && frontend.as_deref() == Some("newFEshell")
        })
        .unwrap_or_else(|| panic!("the map never opened: {stages:?}"));
    let (stage, _, kind) = stages.last().expect("a state");
    assert_eq!(
        (stage.as_str(), kind.as_deref()),
        ("menu", Some("campaign"))
    );
    assert!(
        stages[at_map..].iter().any(|(stage, ..)| stage == "menu"),
        "Back returned to the menus after the map: {stages:?}"
    );
    assert!(
        text(run.last(), &["screen", "id"]) == Some("selection"),
        "the chooser, not the menu root: {}",
        run.last()
    );
}

/// An event launched from Omega's 2048 map starts a race on Omega's own source, through the
/// same `Launch 2048` the Vita front end ends on.
#[test]
#[ignore = "needs the decrypted PS4 package pair"]
fn an_event_launched_from_omegas_2048_map_starts_a_race() {
    let Some(image) = omega() else {
        return;
    };
    let run = drive(
        &image,
        "omega-map-launch",
        "boot; select campaign; press cross; until screen=campaign; ticks 20; press cross; \
         until frontend=newFEshell; ticks 20; press cross; ticks 20; press cross; \
         until stage=loading",
        None,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let race = run
        .last()
        .get("race")
        .expect("a race was handed to the loader");
    assert!(
        text(race, &["source"]).is_some_and(|source| source.ends_with("ps4")),
        "{race}"
    );
}

/// On HD's Ship Select a wheel turned toward the screen over the craft's frame zooms the craft
/// and leaves the team alone; turned anywhere else it steps the team as it always did. With the
/// craft zoomed the d-pad is the pan's and does not also step the team.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_wheel_over_the_craft_zooms_it_and_elsewhere_steps_the_team() {
    let Some(image) = hd() else {
        return;
    };
    let to_ship_select = "boot; select racebox; press cross; until page=race; \
         select launch_race; press cross; until screen=picker; press cross; \
         until screen.id=ship-select; ticks 120";
    let read = |tag: &str, tail: &str| {
        let run = drive(
            &image,
            tag,
            &format!("{to_ship_select}; {tail}; ticks 30"),
            None,
        );
        assert!(run.output.status.success(), "{}", run.why_not_success());
        let focus = text(run.last(), &["screen", "focus", "id"]).map(str::to_owned);
        let zoom = text(run.last(), &["screen", "craft_zoom"]).and_then(|z| z.parse::<f32>().ok());
        (focus, zoom)
    };
    let (before, rest_zoom) = read("hd-wheel-before", "ticks 1");
    assert!(before.is_some());
    assert_eq!(rest_zoom, Some(0.0), "the craft starts unzoomed");
    let (focus, zoom) = read("hd-wheel-craft", "mouse 900 380; wheel -5");
    assert_eq!(
        focus, before,
        "over the craft the wheel does not step the team"
    );
    assert!(
        zoom.is_some_and(|z| z > 20.0),
        "it zooms the craft: {zoom:?}"
    );
    let (focus, zoom) = read("hd-wheel-away", "mouse 150 780; wheel 1");
    assert_ne!(focus, before, "off the craft it steps the team");
    assert_eq!(zoom, Some(0.0));
    let (focus, _) = read(
        "hd-wheel-dpad",
        "mouse 900 380; wheel -5; ticks 30; press right",
    );
    assert_eq!(
        focus, before,
        "zoomed, the d-pad pans and does not step the team"
    );
}

/// The real session takes SCREEN FILTER STRENGTH off the page for a filter with a fixed
/// strength, both when the menus open on one and when the row is moved onto one.
#[test]
#[ignore = "needs the Pulse PSP image"]
fn the_strength_row_follows_the_screen_filter() {
    let Some(image) = pulse() else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("drive-filter-row-profile");
    std::fs::create_dir_all(scratch.join("config/oag")).expect("a profile");
    std::fs::create_dir_all(scratch.join("no-mods")).expect("a mods directory");
    std::fs::write(
        scratch.join("config/oag/settings.toml"),
        "[render_profiles.\"Wipeout Pulse (PSP)\"]\n\
         screen_filter = \"crt-shadow-mask\"\nscreen_filter_strength = 50\n",
    )
    .expect("a settings file");
    let config = scratch.join("config");
    let mods = scratch.join("no-mods");
    let run = drive_with(
        &image,
        "filter-row",
        "boot; select OPTIONS; press cross; until page=options; select GRAPHICS; press cross; \
         until page=graphics; select ADVANCED; press cross; until page=graphics_advanced; \
         expect rows!=\"SCREEN FILTER STRENGTH\"; \
         set graphics.screen_filter=crt-aperture; \
         expect rows=\"SCREEN FILTER STRENGTH\"; \
         set graphics.screen_filter=crt-interlaced; \
         expect rows!=\"SCREEN FILTER STRENGTH\"",
        None,
        &[
            ("XDG_CONFIG_HOME", config.to_str().expect("a path")),
            ("OAG_MODS", mods.to_str().expect("a path")),
        ],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
}
