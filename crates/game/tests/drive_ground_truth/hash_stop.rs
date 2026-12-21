//! `--hash-at-tick` on the window's own frame loop (`Session::frame`, driven without a window):
//! the race it steps to tick `N` prints the line a headless capture of the same race prints
//! (`docs/tools/oag-game.md`, "Proving the window by hash").

use super::*;

/// Past the countdown, so the held thrust has moved the craft.
const TICK: &str = "400";

/// The `final_state_hash` line in a run's stdout.
fn hash_line(stdout: &[u8]) -> Option<String> {
    String::from_utf8_lossy(stdout)
        .lines()
        .find(|line| line.contains("final_state_hash"))
        .map(str::to_string)
}

/// The same race captured headless.
fn headless(image: &Path, mods: &str) -> String {
    let scratch = oag_testdata::scratch::dir("drive-hash-headless");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(image)
        .args(["--no-audio", "--race", "--mode", "time_trial"])
        .args(["--seed", "7", "--hold", "cross", "--ticks", TICK])
        .arg("--screenshot")
        .arg(scratch.join("race.png"))
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"))
        .env("OAG_MODS", mods)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .output()
        .expect("running oag-game");
    hash_line(&output.stdout).unwrap_or_else(|| {
        panic!(
            "no hash from the capture:\n{}",
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_windows_race_stopped_at_a_tick_hashes_as_the_headless_one_does() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let none = oag_testdata::scratch::dir("drive-hash-mods");
    let mods = none.to_string_lossy().into_owned();
    // No `--no-intro`: the armed run has to leave the flyby out by itself.
    let run = drive_flags(
        &image,
        "hash",
        "boot; select racebox; press cross; until page=race; set race.mode=time_trial; \
         select launch_race; press cross; until screen=picker; press cross; \
         until screen.id=ship-select; press cross; until stage=race within 4000; ticks 600",
        None,
        &[("OAG_MODS", &mods)],
        &["--seed", "7", "--hold", "cross", "--hash-at-tick", TICK],
        &["--no-audio", "--no-effects"],
        false,
    );
    let stopped = hash_line(&run.output.stdout)
        .unwrap_or_else(|| panic!("no hash: {}", run.why_not_success()));
    assert_eq!(stopped, headless(&image, &mods));
    // It quit there, well short of the ticks the script goes on to ask for.
    assert!(
        run.stderr().contains("the game quit"),
        "the run went on past tick {TICK}: {}",
        run.why_not_success()
    );
}
