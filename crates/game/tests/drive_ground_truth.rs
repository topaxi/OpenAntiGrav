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

use crate::front_end_seed::{PIN, assert_pinned};
use std::path::{Path, PathBuf};

use serde_json::Value;

mod backdrop_rest;
mod between_steps;
mod campaign_replay;
mod cross_disc_campaign;
mod demo;
mod destroyed_race;
mod detonator_end;
mod frame_reads;
mod glow_order;
mod hash_stop;
mod hd_campaign_return;
mod hd_craft_2048;
mod hud_preview;
mod hull_pick;
mod lan_room;
mod lan_tournament;
mod licences;
mod lifetime_once;
mod load_trace;
mod locked_circuits;
mod mod_fallback_switch;
mod mod_list;
#[cfg(unix)]
mod mod_shaders;
mod music;
mod options_hub_2048;
mod own_circuit;
mod page_back;
mod photo_row;
mod player_skin;
mod pure_lists;
mod race_box_rules;
mod read_ahead;
mod rewards_reveal;
mod room_craft_2048;
mod run;
mod save_notice;
mod screens;
mod ship_pick_saved;
mod ship_picker;
mod sol_class_2048;
mod split_ship;
mod start_countdown;
mod stereo;
mod stereo_block;
mod stereo_drs;
mod stereo_menus;
mod stereo_modern;
mod stereo_mono;
mod stereo_overlay;
mod stereo_picker;
mod stereo_slot;
mod texture_file;
mod texture_pack_preview;
mod tier_skill_2048;
mod tournament;
mod tournament_dead_server;
mod tournament_final;
mod tournament_mode;
mod zone_battle_2048;
mod zone_craft_2048;

use run::Run;

fn game_binary() -> std::process::Command {
    std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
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
    let mut command = game_binary();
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
        .env_remove("DISPLAY")
        // Before the caller's `env`, which may name another.
        .env(PIN.0, PIN.1);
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
        .collect::<Vec<Value>>();
    if !args.contains(&"--seed") {
        assert_pinned(&states);
    }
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
         select hud; press cross; until page=hud; \
         set graphics.hud_safe_area=90; ticks 5; expect page=hud",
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

/// The shield bar's end before and after a race parked behind the menus is paused, has `set`
/// stepped on the HUD page, and is resumed.
fn shield_bar_across_a_pause(image: &Path, tag: &str, set: &str) -> (u32, u32) {
    let shots = oag_testdata::scratch::dir(tag);
    let (before, after) = (shots.join("before.png"), shots.join("after.png"));
    let run = drive(
        image,
        tag,
        &format!(
            "boot; select racebox; press cross; until page=race; select launch_race; press cross; \
             until screen=picker; press cross; until screen.id=ship-select; press cross; \
             until stage=race within 4000; ticks 300; screenshot {}; \
             press start; until stage=menu within 300; ticks 20; \
             select pause_options; press cross; until page=options; \
             select hud; press cross; until page=hud; \
             set {set}; press circle; until page=options; \
             press circle; until page=pause; press start; until stage=race within 300; \
             ticks 30; screenshot {}",
            before.display(),
            after.display()
        ),
        None,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    (
        shield_bar_right_edge(&before),
        shield_bar_right_edge(&after),
    )
}

/// A race parked behind the menus takes the SCREEN SIZE row the moment it resumes: the same race,
/// paused, through OPTIONS, HUD, back and resumed, draws its HUD pulled in from the screen's
/// edge. Dropping the per-frame `Overlay::set_safe_area` leaves the resumed HUD at the scale the
/// race loaded with.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_race_resumed_from_the_pause_menu_draws_its_hud_at_the_new_screen_size() {
    let Some(image) = pulse() else {
        return;
    };
    let (was, now) = shield_bar_across_a_pause(
        &image,
        "drive-screen-size-live",
        "graphics.hud_safe_area=90",
    );
    assert!(
        was > 0 && now + 30 < was,
        "the shield bar's end moved in from {was} to {now}"
    );
}

/// The HUD WIDTH row does the same: pulled in to 70 %, the race resumes with its right group
/// that much closer to the middle. Dropping the per-frame `Overlay::set_span` leaves it.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_race_resumed_from_the_pause_menu_draws_its_hud_at_the_new_width() {
    let Some(image) = pulse() else {
        return;
    };
    let (was, now) =
        shield_bar_across_a_pause(&image, "drive-hud-width-live", "graphics.hud_width=70");
    assert!(
        was > 0 && now + 100 < was,
        "the shield bar's end moved in from {was} to {now}"
    );
}

/// HUD WIDTH and HUD HEIGHT, stepped the way a pad steps them: each opens on 100 on a 16:9
/// window, a step saves its key, a step back onto the untouched value forgets it, and HUD
/// WIDTH offers nothing under the window's lowest.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_hud_width_and_height_rows_save_only_what_was_changed() {
    let Some(image) = pulse() else {
        return;
    };
    let run = drive(
        &image,
        "hud-span",
        "boot; select options; press cross; until page=options; \
         select hud; press cross; until page=hud; \
         set graphics.hud_width=68; press left; ticks 5; \
         set graphics.hud_width=70; set graphics.hud_height=80; ticks 5; \
         set graphics.hud_width=100; ticks 5; expect page=hud",
        None,
    );
    assert!(run.output.status.success(), "{}", run.stderr());
    let value = |state: &Value, setting: &str| {
        state["screen"]["rows"]
            .as_array()
            .and_then(|rows| rows.iter().find(|row| row["setting"] == setting))
            .map(|row| row["value"].as_str().unwrap_or_default().to_string())
    };
    for setting in ["graphics.hud_width", "graphics.hud_height"] {
        let first = run.states.iter().find_map(|state| value(state, setting));
        assert_eq!(first.as_deref(), Some("100"), "{setting} opens untouched");
    }
    assert!(
        !run.states
            .iter()
            .any(|state| value(state, "graphics.hud_width").as_deref() == Some("66")),
        "a step under 68 is offered on a 16:9 window"
    );
    let saved = std::fs::read_to_string(run.profile.join("config/oag/settings.toml"))
        .expect("the run saved its settings");
    let saved: toml::Table = saved.parse().unwrap();
    assert_eq!(
        saved["graphics"]["hud_height"].as_integer(),
        Some(80),
        "{saved}"
    );
    assert!(
        saved["graphics"].get("hud_width").is_none(),
        "stepped back: {saved}"
    );
}

/// The lowest row of the shield bar's cyan in the upper view of a two-player race drawn with
/// `settings`.
fn upper_view_shield_bar_row(image: &Path, settings: &str) -> u32 {
    let dir = oag_testdata::scratch::dir("split-hud-height");
    let config = dir.join("config/oag");
    std::fs::create_dir_all(&config).expect("a config folder");
    std::fs::write(config.join("settings.toml"), settings).expect("settings");
    let shot = dir.join("split.png");
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(image)
        .args([
            "--no-audio",
            "--race",
            "--mode",
            "single_race",
            "--seed",
            "1",
        ])
        .args([
            "--players",
            "2",
            "--size",
            "1280x720",
            "--ticks",
            "600",
            "--screenshot",
        ])
        .arg(&shot)
        .env("OAG_NO_AUDIO", "1")
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("XDG_STATE_HOME", dir.join("state"))
        .status()
        .expect("the game runs");
    assert!(status.success(), "{status}");
    let file = std::fs::File::open(&shot).expect("the screenshot");
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("a PNG");
    let mut pixels = vec![0; reader.output_buffer_size().expect("a buffer size")];
    let info = reader.next_frame(&mut pixels).expect("a frame");
    let channels = info.color_type.samples();
    let (width, height) = (info.width as usize, info.height as usize);
    let cyan = |x: usize, y: usize| {
        let at = (y * width + x) * channels;
        pixels[at] < 60 && pixels[at + 1] > 200 && pixels[at + 2] > 200
    };
    // A run of them, which the track's thin blue light strips are not.
    (height / 4..height / 2)
        .filter(|&y| (width / 2..width).filter(|&x| cyan(x, y)).count() > width / 16)
        .max()
        .map_or(0, |y| y as u32)
}

/// A two-player split's views are half the screen's height, so HUD HEIGHT at 70 pulls them in by
/// half as far, as 85 would. Dropping `Span::in_view` from the split's fit pulls them the whole
/// way.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_half_height_view_takes_half_the_height_pull() {
    let Some(image) = pulse() else {
        return;
    };
    let untouched = upper_view_shield_bar_row(&image, "");
    let pulled = upper_view_shield_bar_row(&image, "[graphics]\nhud_height = 70\n");
    let moved = untouched.saturating_sub(pulled);
    println!("untouched {untouched}, pulled {pulled}");
    assert!(
        untouched > 0 && (15..=34).contains(&moved),
        "the bar moved up {moved} px, from {untouched} to {pulled}"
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
        "boot; select OPTIONS; press cross; until page=options; select DISPLAY; press cross; \
         until page=display; select PICTURE; press cross; until page=picture; \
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
