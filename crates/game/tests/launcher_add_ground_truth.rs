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

/// The real `name` shared at `to`, or `None` where there is no image.
fn link(name: &str, to: &Path) -> Option<()> {
    let real = oag_testdata::exact(name)?.canonicalize().ok()?;
    oag_testdata::scratch::share(&real, to);
    Some(())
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
    let words = oag_ui_screens::shell::launcher::package::Words::default();
    let empty = oag_testdata::scratch::dir("launcher-add-omega-games");
    assert!(matches!(
        oag_game::launcher::verdict(
            &[base.clone(), patch.clone()],
            empty.path(),
            &[],
            &words,
            &Default::default()
        ),
        oag_game::launcher::Verdict::Game { .. }
    ));
    let oag_game::launcher::Verdict::Refused(lines) =
        oag_game::launcher::verdict(&[patch], empty.path(), &[], &words, &Default::default())
    else {
        panic!("an update alone is not a game")
    };
    assert!(lines.join(" ").contains("only the update"), "{lines:?}");
}

/// Profile with one game (`pure-psp-usa.chd`, linked or cloned) installed, so the chooser is the
/// populated one; `None` where there is no image.
fn populated_profile(name: &str) -> Option<oag_testdata::scratch::TempDir> {
    profile_with(name, "pure-psp-usa.chd")
}

/// [`populated_profile`] with `image` as the installed game.
fn profile_with(name: &str, image: &str) -> Option<oag_testdata::scratch::TempDir> {
    let root = oag_testdata::scratch::dir(name);
    std::fs::create_dir_all(root.join("mods")).ok()?;
    std::fs::create_dir_all(root.join("dropped")).ok()?;
    let games = root.join("xdg-data/oag/images");
    std::fs::create_dir_all(&games).ok()?;
    link(image, &games.join("game.chd"))?;
    Some(root)
}

/// Drops `file` on the populated chooser and answers COPY.
fn copy_in(root: &Path, file: &Path) -> Value {
    let script = format!(
        "until page=launcher-cards within 900; drop \"{}\"; until page=launcher-add-ask within 900; \
         press cross; until page=launcher-add-report within 900; expect page=launcher-add-report; quit",
        file.display()
    );
    drive(root, &["--launcher"], &script)
}

#[cfg(unix)]
#[test]
#[ignore = "needs data/images/pure-psp-usa.chd and pulse-psp-eu.chd on the scratch file system"]
fn a_second_game_is_added_from_the_populated_chooser_and_listed_on_the_next_start() {
    let Some(root) = populated_profile("launcher-add-second") else {
        return;
    };
    let second = root.join("dropped/My Pulse.chd");
    let Some(()) = link("pulse-psp-eu.chd", &second) else {
        return;
    };
    let ended = copy_in(&root, &second);
    assert_eq!(ended["page"], "launcher-add-report");
    let games = root.join("xdg-data/oag/images");
    assert!(games.join("My Pulse.chd").exists() && games.join("game.chd").exists());
    assert!(second.exists(), "a copy keeps the original");
    let next = drive(
        &root,
        &["--launcher"],
        "until page=launcher-cards within 900; expect page=launcher-cards; quit",
    );
    assert_eq!(next["screen"]["rows"].as_array().map(Vec::len), Some(2));
}

#[cfg(unix)]
#[test]
#[ignore = "needs data/images/pure-psp-usa.chd and a Pulse DLC zip in data/dlc"]
fn a_real_pulse_dlc_zip_lands_in_the_dlc_folder_and_the_engines_scan_lists_it() {
    let Some(root) = populated_profile("launcher-add-dlc") else {
        return;
    };
    let Some(real) = std::fs::read_dir(oag_testdata::repo_root().join("data/dlc"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.to_string_lossy().contains("Pulse"))
    else {
        return;
    };
    let pack = root.join("dropped/downloaded.bin");
    oag_testdata::scratch::share(&real.canonicalize().unwrap(), &pack);
    let words = oag_ui_screens::shell::launcher::package::Words::default();
    assert!(
        matches!(
            oag_game::launcher::verdict(std::slice::from_ref(&pack), Path::new("games"), &[], &words, &Default::default()),
            oag_game::launcher::Verdict::Dlc { game, .. } if game == oag_pulse::TITLE.name
        ),
        "recognised by content, whatever the name"
    );
    let ended = copy_in(&root, &pack);
    assert_eq!(ended["page"], "launcher-add-report");
    let dlc = root.join("xdg-data/oag/dlc");
    assert!(dlc.join("downloaded.bin").exists());
    assert!(!root.join("xdg-data/oag/images/.oag-adding").exists());
    let scan =
        oag_source::dlc::packs_from_defaults(std::slice::from_ref(&dlc), &root.join("cache"));
    assert_eq!(scan.pulse.len(), 1, "{:?}", scan.problems);
}

#[cfg(unix)]
#[test]
#[ignore = "needs data/images/pure-psp-usa.chd and the example mods checked out"]
fn a_real_mod_lands_in_the_mods_folder_and_the_engines_search_lists_it() {
    let Some(root) = populated_profile("launcher-add-mod") else {
        return;
    };
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/mods/examples/hillside");
    if !example.join("oag-mod.toml").exists() {
        return;
    }
    let module = root.join("dropped/hillside-download.oagmod");
    oag_mod::pack::pack(&example, &module).expect("packing the example mod");
    let ended = copy_in(&root, &module);
    assert_eq!(ended["page"], "launcher-add-report");
    let found = oag_mod::search(&[root.join("mods")]);
    assert_eq!(found.len(), 1, "the engine's own search lists it");
    assert_eq!(
        oag_mod::Mod::open(&found[0].path).unwrap().manifest.name,
        "Hillside"
    );
}

#[cfg(unix)]
#[test]
#[ignore = "needs data/images/pure-psp-usa.chd"]
fn a_file_that_is_none_of_them_is_refused_and_nothing_is_written() {
    let Some(root) = populated_profile("launcher-add-none") else {
        return;
    };
    let text = root.join("dropped/notes.txt");
    std::fs::write(&text, "hello").unwrap();
    let ended = copy_in_refused(&root, &text);
    assert_eq!(ended["page"], "launcher-add-report");
    let data = root.join("xdg-data/oag");
    assert!(!data.join("dlc").exists());
    assert_eq!(std::fs::read_dir(data.join("images")).unwrap().count(), 1);
    assert_eq!(std::fs::read_dir(root.join("mods")).unwrap().count(), 0);
}

/// A drop that is refused goes from the check straight to the report.
fn copy_in_refused(root: &Path, file: &Path) -> Value {
    let script = format!(
        "until page=launcher-cards within 900; drop \"{}\"; until page=launcher-add-report within 900; \
         expect page=launcher-add-report; quit",
        file.display()
    );
    drive(root, &["--launcher"], &script)
}

/// The 2048 package set `scripts/make-test-vpk.sh` builds from the extracted game: a game, a patch
/// and two DLC `.vpk`, shared into `dir`. `None` where there is no set.
fn vita_set(dir: &Path) -> Option<[PathBuf; 4]> {
    let names = ["", "-patch", "-dlc1", "-dlc2"];
    let source = oag_testdata::repo_root().join("data/test-vpk");
    let mut out = Vec::new();
    for suffix in names {
        let name = format!("2048-PCSF00007{suffix}.vpk");
        let real = source.join(&name).canonicalize().ok()?;
        let to = dir.join(&name);
        oag_testdata::scratch::share(&real, &to);
        out.push(to);
    }
    out.try_into().ok()
}

#[cfg(unix)]
#[test]
#[ignore = "needs data/test-vpk/ (scripts/make-test-vpk.sh)"]
fn a_2048_game_is_a_game_and_its_dlc_and_patch_are_kept_beside_it_without_a_row_of_their_own() {
    let root = oag_testdata::scratch::dir("launcher-add-vita");
    let sets = root.join("dropped");
    std::fs::create_dir_all(&sets).unwrap();
    let Some([base, patch, dlc1, dlc2]) = vita_set(&sets) else {
        return;
    };
    let words = oag_ui_screens::shell::launcher::package::Words::default();
    let games = root.join("games");
    std::fs::create_dir_all(&games).unwrap();
    let judge = |files: &[PathBuf], installed: &[String]| {
        oag_game::launcher::verdict(files, &games, installed, &words, &Default::default())
    };
    assert!(
        matches!(
            judge(std::slice::from_ref(&base), &[]),
            oag_game::launcher::Verdict::Game { .. }
        ),
        "a 2048 .vpk is a game, whatever the DLC probe and the mod reader make of a zip"
    );
    for dlc in [&dlc1, &dlc2] {
        let oag_game::launcher::Verdict::Dlc {
            game,
            installed,
            in_games,
            ..
        } = judge(std::slice::from_ref(dlc), &[])
        else {
            panic!("{} is DLC", dlc.display())
        };
        assert_eq!(game, oag_2048::TITLE.name);
        assert!(in_games && !installed);
    }
    assert!(
        matches!(
            judge(std::slice::from_ref(&patch), &[]),
            oag_game::launcher::Verdict::Refused(_)
        ),
        "an update alone has no game to go with"
    );
    assert!(
        matches!(
            judge(&[base.clone(), patch.clone(), dlc1.clone()], &[]),
            oag_game::launcher::Verdict::Game { .. }
        ),
        "the set together is a game"
    );
}

#[cfg(unix)]
#[test]
#[ignore = "needs data/images/pure-psp-usa.chd and data/test-vpk/"]
fn a_2048_dlc_package_dropped_on_the_chooser_is_added_beside_the_games() {
    let Some(root) = populated_profile("launcher-add-vita-dlc") else {
        return;
    };
    let Some([_, _, dlc1, _]) = vita_set(&root.join("dropped")) else {
        return;
    };
    let ended = copy_in(&root, &dlc1);
    assert_eq!(ended["page"], "launcher-add-report");
    assert!(
        root.join("xdg-data/oag/images/2048-PCSF00007-dlc1.vpk")
            .exists()
    );
    assert!(
        !root.join("xdg-data/oag/dlc").exists(),
        "not in the DLC folder"
    );
}

#[cfg(unix)]
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and the example mods checked out"]
fn a_mod_added_on_the_chooser_is_on_the_mods_page_of_the_same_run() {
    let Some(root) = profile_with("launcher-add-mod-same-run", "pulse-psp-eu.chd") else {
        return;
    };
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/mods/examples/hillside");
    if !example.join("oag-mod.toml").exists() {
        return;
    }
    let module = root.join("dropped/hillside.oagmod");
    oag_mod::pack::pack(&example, &module).expect("packing the example mod");
    let script = format!(
        "until page=launcher-cards within 900; drop \"{}\"; until page=launcher-add-ask within 900; \
         press cross; until page=launcher-add-report within 900; press cross; \
         until page=launcher-cards within 900; press cross; boot; until stage=menu within 6000; \
         select mods; press cross; until page=mods within 600; quit",
        module.display()
    );
    let ended = drive(&root, &["--launcher"], &script);
    let rows = ended["screen"]["rows"]
        .as_array()
        .expect("the mods page's rows");
    assert!(
        rows.iter().any(|row| row["label"]
            .as_str()
            .is_some_and(|l| l.to_lowercase().contains("hillside"))),
        "the mod is listed without a restart: {rows:?}"
    );
}
