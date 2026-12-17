//! The menus' ONLINE row against a real `oag-server lobby` on localhost: the default lobby, the
//! one name question, the screen an unreachable lobby leads to and CHANGE LOBBY both ways.
//!
//! **`#[ignore]`d and never run in CI.** It needs a disc image. No run here may dial the
//! built-in default lobby: every one passes `--default-lobby`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/^online_connect_ground_truth::/)'
//! ```
//!
//! The lobby presents an authority's certificate for `127.0.0.1` (`--lobby-ca`), so the default
//! lobby is judged as the real one is: by name, against an authority.

use std::path::Path;

use oag_ui_screens::prompt::{ADDRESS_KEYS, COLUMNS};

use crate::net_rejoin_ground_truth::Lab;
use crate::pki::Authority;

/// Nothing listens here.
const CLOSED: &str = "127.0.0.1:1";

/// From the disc's front end to the ONLINE row, confirmed.
const TO_ONLINE: &str = "boot; until stage=menu within 3000; select multiplayer; press cross; \
                         select multiplayer_online; press cross";

fn lab(tag: &str) -> Option<(Lab, std::path::PathBuf, oag_testdata::scratch::TempDir)> {
    lab_with(tag, &[])
}

fn lab_with(
    tag: &str,
    lobby: &[&str],
) -> Option<(Lab, std::path::PathBuf, oag_testdata::scratch::TempDir)> {
    let image = oag_testdata::image("pulse-psp-eu.chd")?;
    let pki = oag_testdata::scratch::dir(&format!("online-pki-{tag}"));
    let authority = Authority::new();
    let files = authority.issue(pki.path(), "127.0.0.1");
    let root = authority.root_file(pki.path());
    let (chain, key) = (
        files.chain.display().to_string(),
        files.key.display().to_string(),
    );
    let mut args = vec!["--cert-chain", &chain, "--cert-key", &key];
    args.extend(lobby);
    // Long enough that the race is still on when a test quits one of its players.
    let lab = Lab::with_lobby_args(tag, image, 9000, &args);
    Some((lab, root, pki))
}

/// Drives `who`'s game through `script`, with `default` as the default lobby, and answers its
/// state lines. Fails when a step does.
fn walk(lab: &Lab, root: &Path, who: &str, run: &str, default: &str, script: &str) -> String {
    let state = lab.dir.join(format!("{who}-{run}.jsonl"));
    let state_path = state.display().to_string();
    let root = root.display().to_string();
    let log = format!("{who}-{run}");
    let mut game = lab.game(
        who,
        &log,
        &[
            "--default-lobby",
            default,
            "--lobby-ca",
            &root,
            "--drive",
            script,
            "--state-log",
            &state_path,
        ],
    );
    let status = game.finish(240);
    assert!(
        status.is_some_and(|status| status.success()),
        "{log} failed: {status:?}\n{}\n{}",
        lab.read(&log),
        std::fs::read_to_string(&state)
            .unwrap_or_default()
            .lines()
            .rev()
            .take(5)
            .collect::<Vec<_>>()
            .join("\n")
    );
    std::fs::read_to_string(&state).expect("a state log")
}

fn settings(lab: &Lab, who: &str) -> String {
    std::fs::read_to_string(lab.dir.join(who).join("config/oag/settings.toml"))
        .expect("the menus saved their settings")
}

/// The presses that type `text` on the address keyboard from its first cell. Every character
/// asked for is above the grid's short last row, so no step wraps or clamps.
fn type_address(text: &str) -> String {
    let (mut row, mut column) = (0_usize, 0_usize);
    let mut presses = Vec::new();
    for c in text.chars() {
        let cell = ADDRESS_KEYS.find(c).expect("an address character");
        let (to_row, to_column) = (cell / COLUMNS, cell % COLUMNS);
        let across = if to_column < column { "left" } else { "right" };
        presses.extend(std::iter::repeat_n(across, to_column.abs_diff(column)));
        let along = if to_row < row { "up" } else { "down" };
        presses.extend(std::iter::repeat_n(along, to_row.abs_diff(row)));
        presses.push("cross");
        (row, column) = (to_row, to_column);
    }
    format!("press {}", presses.join(" "))
}

#[test]
#[ignore = "needs a disc image"]
fn a_fresh_profile_types_a_name_once_and_is_on_the_default_lobby() {
    let Some((lab, root, _pki)) = lab("fresh") else {
        return;
    };
    let script = format!(
        "{TO_ONLINE}; until screen=prompt screen.id=online within 600; press start; \
         until screen=page page=online within 3000; \
         press circle; until screen=page page=multiplayer within 600; ticks 120"
    );
    // Left before quitting, or the lobby holds the name for the second visit below.
    walk(&lab, &root, "fresh", "first", &lab.addr, &script);
    let saved = settings(&lab, "fresh");
    assert!(
        saved.contains("[online]\naddress = \"\"\nhash = \"\""),
        "the default lobby is saved as no address:\n{saved}"
    );
    assert!(
        saved.contains("[player]\nname = \"") && !saved.contains("[player]\nname = \"\""),
        "the name is kept as the player's:\n{saved}"
    );
    // Again: nothing is asked.
    let again = format!("{TO_ONLINE}; until screen=page page=online within 3000");
    let states = walk(&lab, &root, "fresh", "again", &lab.addr, &again);
    assert!(
        !states.contains("\"kind\":\"prompt\""),
        "a second visit asked something:\n{states}"
    );
}

#[test]
#[ignore = "needs a disc image"]
fn an_unreachable_lobby_offers_another_and_the_default_can_be_restored() {
    let Some((lab, root, _pki)) = lab("unreachable") else {
        return;
    };
    let typed = type_address(&lab.addr);
    let join = format!(
        "{TO_ONLINE}; until screen=prompt within 600; press start; \
         until screen=join focus=action(0) within 6000; screenshot {failed}; \
         press cross; until screen=join focus=action(0) within 6000; \
         press down; expect focus=action(1); press cross; until screen=prompt within 600; \
         {typed}; press start; ticks 5; expect screen=prompt; press start; \
         until screen=page page=online within 3000",
        failed = lab.dir.join("failed.png").display(),
    );
    walk(&lab, &root, "walk", "join", CLOSED, &join);
    let saved = settings(&lab, "walk");
    assert!(
        saved.contains(&format!("address = \"{}\"", lab.addr)),
        "the lobby joined is remembered:\n{saved}"
    );
    let restore = format!(
        "{TO_ONLINE}; until screen=page page=online within 3000; \
         select online_lobby; press cross; until screen=join focus=action(0) within 600; \
         press down; press cross; until screen=join focus=action(0) within 6000; \
         press circle; until screen=page page=multiplayer within 600"
    );
    walk(&lab, &root, "walk", "restore", CLOSED, &restore);
    let saved = settings(&lab, "walk");
    assert!(
        saved.contains("[online]\naddress = \"\""),
        "DEFAULT LOBBY restores it:\n{saved}"
    );
}

/// A game killed on the ONLINE page is relaunched while the lobby still holds it: the menus'
/// hello is signed, so the player is let back in under their own name.
#[test]
#[ignore = "needs a disc image"]
fn a_game_killed_on_the_online_page_gets_back_in_from_the_menus() {
    let Some((lab, root, _pki)) = lab("killed") else {
        return;
    };
    let stays = format!(
        "{TO_ONLINE}; until screen=prompt screen.id=online within 600; press start; \
         until screen=page page=online within 3000; ticks 1000000"
    );
    let ca = root.display().to_string();
    let state = lab.dir.join("first.jsonl").display().to_string();
    let mut first = lab.game(
        "killed",
        "killed-first",
        &[
            "--default-lobby",
            &lab.addr,
            "--lobby-ca",
            &ca,
            "--drive",
            &stays,
            "--state-log",
            &state,
        ],
    );
    lab.wait("the first game to be welcomed", 90, |lab| {
        lab.read("lobby").contains("joined as client 1")
    });
    first.kill();
    let again = format!("{TO_ONLINE}; until screen=page page=online within 3000");
    walk(&lab, &root, "killed", "again", &lab.addr, &again);
    assert!(
        lab.read("lobby").contains("signed in again"),
        "{}",
        lab.read("lobby")
    );
}

/// A room another `oag-game` made is joined from the menus of a fresh profile on the default
/// lobby, and both race it. The guest quits mid-race, and the lobby lets them go at once: a
/// seat keeps a lost link for 30 s, not a game that said goodbye.
#[test]
#[ignore = "needs a disc image"]
fn a_room_is_joined_from_the_menus_and_raced() {
    let out = oag_testdata::scratch::dir("online-connect-status");
    let status = out.path().join("status.json");
    let file = status.display().to_string();
    let Some((lab, root, _pki)) = lab_with("race", &["--status-out", &file]) else {
        return;
    };
    let mut host = lab.client_env("host", true, &[], &[]);
    lab.wait("the room to open", 90, |lab| {
        lab.read("host").contains("online: room 1: 1 in it")
    });
    let script = format!(
        "{TO_ONLINE}; until screen=prompt within 600; press start; \
         until screen=page page=online within 3000; select online_join; press cross; \
         until screen=picker within 600; ticks 60; press cross; until screen=join within 600; \
         press down; select seat(0) within 3000; press cross; until stage=race within 6000; \
         until sim_tick=600 background_reads=idle within 6000; screenshot {shot}; quit",
        shot = lab.dir.join("guest-race.png").display(),
    );
    walk(&lab, &root, "guest", "race", &lab.addr, &script);
    assert!(
        lab.read("guest-race").contains("online: the race is on"),
        "{}",
        lab.read("guest-race")
    );
    let people = || {
        let text = std::fs::read_to_string(&status).expect("a status file");
        oag_net::online::status::Status::from_json(&text)
            .expect("parses")
            .people
    };
    let quit = std::time::Instant::now();
    while people() != 1 {
        assert!(
            quit.elapsed() < std::time::Duration::from_secs(10),
            "the lobby still holds the guest who quit: {} people",
            people()
        );
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    host.kill();
    let (ticks, ok, bad) = lab.progress("host").expect("the host raced");
    assert!(
        ticks >= 500 && ok > 0 && bad == 0,
        "host: tick {ticks}, hashes {ok} ok {bad} bad"
    );
}
