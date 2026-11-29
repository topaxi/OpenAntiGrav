//! Spawning the game for a drive: over a fresh profile, or over the one an earlier run left.

use std::path::Path;

use super::Run;

/// A second run of the game over `run`'s profile, so it finds what the first one saved.
pub(super) fn drive_again(run: Run, image: &Path, script: &str, env: &[(&str, &str)]) -> Run {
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
pub(super) fn drive_in(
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
