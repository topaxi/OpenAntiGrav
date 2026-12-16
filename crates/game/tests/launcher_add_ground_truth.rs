//! Adding a game end to end: `oag-game --launcher --drive` from an empty profile and no
//! `data/images`, a real image dropped on the first screen and moved in, and the next start finding
//! it. The image is a hard link of the real one, so a move is a rename and nothing is copied;
//! where a link cannot be made (another file system) the test returns.
//!
//! The Omega pair is judged by `oag_game::launcher::verdict` on hard links of the real packages.
//!
//! `#[ignore]`d: needs `data/images/`. `just test-data`.

use std::path::{Path, PathBuf};

use serde_json::Value;

/// A hard link to the real `name` at `to`, or `None` where there is no image or no link.
fn link(name: &str, to: &Path) -> Option<()> {
    let real = oag_testdata::exact(name)?.canonicalize().ok()?;
    std::fs::hard_link(real, to).ok()
}

/// Runs `script` and returns the last state the game reported.
fn drive(root: &Path, flags: &[&str], script: &str) -> Value {
    let cwd = root.join("cwd");
    std::fs::create_dir_all(&cwd).expect("a working directory with no data/images");
    let log = root.join("state.jsonl");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .args(["--no-audio", "--drive", script])
        .args(flags)
        .arg("--state-log")
        .arg(&log)
        .current_dir(&cwd)
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_DATA_HOME", root.join("xdg-data"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("OAG_MODS", root.join("mods"))
        .env_remove("OAG_IMAGE")
        .env_remove("APPIMAGE")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        // Never a portal window on somebody's desktop.
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .output()
        .expect("running oag-game");
    assert!(
        output.status.success(),
        "{:?}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let states = std::fs::read_to_string(&log).expect("a state log");
    serde_json::from_str(states.lines().last().expect("a state line")).expect("JSON")
}

#[cfg(unix)]
#[test]
#[ignore = "needs data/images/pure-psp-usa.chd on the file system the scratch directory is on"]
fn a_dropped_game_is_moved_into_the_games_folder_and_is_there_on_the_next_start() {
    let root = oag_testdata::scratch::dir("launcher-add");
    std::fs::create_dir_all(root.join("mods")).expect("an empty mods directory");
    std::fs::create_dir_all(root.join("dropped")).expect("a folder to drop from");
    let dropped: PathBuf = root.join("dropped/My Pure.chd");
    let Some(()) = link("pure-psp-usa.chd", &dropped) else {
        return;
    };
    let games = root.join("xdg-data/oag/images");
    assert!(!games.exists(), "an empty profile has no games folder");

    let script = format!(
        "until page=launcher-add within 900; \
         drop \"{}\"; until page=launcher-add-ask within 900; \
         press up; press cross; until page=launcher-add-report within 900; \
         expect page=launcher-add-report; quit",
        dropped.display()
    );
    let ended = drive(&root, &["--launcher"], &script);
    assert_eq!(ended["page"], "launcher-add-report");
    assert!(
        games.join("My Pure.chd").exists(),
        "the game is in the games folder"
    );
    assert!(!dropped.exists(), "a move leaves nothing at the old place");

    let next = drive(
        &root,
        &["--launcher"],
        "until page=launcher-cards within 900; expect page=launcher-cards",
    );
    let label = next["screen"]["rows"][0]["label"].as_str().expect("a card");
    assert!(label.starts_with("My Pure.chd"), "{label}");
}

#[test]
#[ignore = "needs the Omega package pair in data/images/"]
fn the_omega_pair_is_a_game_and_its_update_alone_is_refused_for_want_of_its_game() {
    let dir = oag_testdata::scratch::dir("launcher-add-omega");
    let (base, patch) = (
        dir.join("omega-ps4-eu.pkg"),
        dir.join("omega-ps4-eu-patch.pkg"),
    );
    if link("omega-ps4-eu.pkg", &base).is_none() || link("omega-ps4-eu-patch.pkg", &patch).is_none()
    {
        return;
    }
    let words = oag_game::launcher::package::Words::default();
    let empty = oag_testdata::scratch::dir("launcher-add-omega-games");
    assert!(matches!(
        oag_game::launcher::verdict(&[base.clone(), patch.clone()], empty.path(), &[], &words),
        oag_game::launcher::Verdict::Game { .. }
    ));
    let oag_game::launcher::Verdict::Refused(lines) =
        oag_game::launcher::verdict(&[patch], empty.path(), &[], &words)
    else {
        panic!("an update alone is not a game")
    };
    assert!(lines.join(" ").contains("only the update"), "{lines:?}");
}
