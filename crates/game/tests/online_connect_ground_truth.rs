//! The menus' ONLINE row against a real `oag-server lobby` on localhost: the default lobby, the
//! one name question, the screen an unreachable lobby leads to, CHANGE LOBBY both ways, and HOST
//! GAME: the address notice, what it says when hosting fails, and a hosted race to its end.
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

use std::net::UdpSocket;
use std::path::Path;

use oag_ui_screens::prompt::{ADDRESS_KEYS, COLUMNS};

use crate::net_fake_router::FakeRouter;
use crate::net_rejoin_ground_truth::{Lab, Proc};
use crate::pki::Authority;

/// [`TO_ONLINE`] on HD, whose front end opens on a carousel before the menus.
const HD_TO_ONLINE: &str = "boot; until stage=menu within 3000; ticks 100; press right; \
                            ticks 40; press right; ticks 40; press cross; ticks 60; \
                            select multiplayer_online; press cross";

/// Nothing listens here.
const CLOSED: &str = "127.0.0.1:1";

/// From the disc's front end to the ONLINE row, confirmed.
const TO_ONLINE: &str = "boot; until stage=menu within 3000; select multiplayer; press cross; \
                         select multiplayer_online; press cross";

fn lab(tag: &str) -> Option<(Lab, std::path::PathBuf, oag_testdata::scratch::TempDir)> {
    lab_with(tag, &[])
}

/// [`lab`], the lobby started with more arguments.
fn lab_with(
    tag: &str,
    lobby: &[&str],
) -> Option<(Lab, std::path::PathBuf, oag_testdata::scratch::TempDir)> {
    let image = oag_testdata::image("pulse-psp-eu.chd")?;
    lab_on(tag, image, lobby)
}

/// [`lab_with`] on `image`, for the lobby and the games alike.
fn lab_on(
    tag: &str,
    image: std::path::PathBuf,
    lobby: &[&str],
) -> Option<(Lab, std::path::PathBuf, oag_testdata::scratch::TempDir)> {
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

impl Lab {
    fn read_states(&self, log: &str) -> String {
        std::fs::read_to_string(self.dir.join(format!("{log}.jsonl"))).unwrap_or_default()
    }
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
         until screen=join within 600; press down; select seat(0) within 3000; press cross; \
         until screen=picker within 600; ticks 60; press cross; until stage=race within 6000; \
         until sim_tick>=600 background_reads=idle within 6000; screenshot {shot}; escape; ticks 5; expect stage=race; escape; ticks 30; quit",
        shot = lab.dir.join("guest-race.png").display(),
    );
    walk(&lab, &root, "guest", "race", &lab.addr, &script);
    assert!(
        lab.read("guest-race").contains("online: the race is on"),
        "{}",
        lab.read("guest-race")
    );
    // A network race that is left counts in the lifetime statistics and files nothing else, as
    // when it is finished.
    let text =
        std::fs::read_to_string(lab.dir.join("guest/config/oag/records.toml")).unwrap_or_default();
    let records: toml::Table = toml::from_str(&text).expect("the records are TOML");
    for kept in ["records", "campaign", "campaign_difficulty"] {
        let rows = records
            .get(kept)
            .and_then(toml::Value::as_array)
            .map_or(0, Vec::len);
        assert_eq!(rows, 0, "the network race filed {kept}:\n{text}");
    }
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

/// 2048 has no Ship Select online, so the room's line under its settings names the ship.
#[test]
#[ignore = "needs a disc image"]
fn a_2048_room_names_the_players_ship() {
    let image = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/extracted/vita/PCSF00007");
    if !image.exists() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {} is missing",
            image.display()
        );
        return;
    }
    let Some((lab, root, _pki)) = lab_on("ship-2048", image, &[]) else {
        return;
    };
    let script = "until frontend=\"Boot Intro Movie\" within 600; press start; \
         until frontend=TitleScreen within 600; press cross; \
         until frontend=GameModeChoice within 600; ticks 60; press right; ticks 20; \
         press right; ticks 20; press right; ticks 20; press cross; \
         until page=multiplayer within 600; ticks 20; select multiplayer_online; press cross; \
         until screen=prompt within 600; press start; until screen=page page=online within 3000; \
         select online_create; press cross; until page=race within 600; select launch_race; \
         press cross; until rows=start within 6000; wait 1000; quit";
    let states = walk(&lab, &root, "host", "ship", &lab.addr, script);
    assert!(
        states.contains("TEAM FEISAR 2048"),
        "the room names the ship:\n{}",
        states.lines().rev().take(3).collect::<Vec<_>>().join("\n")
    );
}

/// Walks HOST GAME's notice with yes, then CREATE GAME's pages; the room is offered at the end.
const HOST_PAGES: &str = "select online_host; press cross; expect screen.id=hostnotice; \
                          press right; press cross; until page=race within 600; \
                          set race.mode=single_race; select launch_race; press cross; \
                          until screen=picker within 600; ticks 30; press cross; \
                          until screen.id=ship-select within 600; ticks 30; press cross";

/// `who`'s profile hosts on a port nothing else holds, on the default lobby under its own name.
fn hosting_profile(lab: &Lab, who: &str, port: u16) {
    let config = lab.dir.join(who).join("config/oag");
    std::fs::create_dir_all(&config).expect("a folder");
    std::fs::write(
        config.join("settings.toml"),
        format!("[player]\nname = \"{who}\"\n\n[online]\nhost_port = {port}\n"),
    )
    .expect("written");
}

fn free_port() -> u16 {
    UdpSocket::bind("127.0.0.1:0")
        .and_then(|socket| socket.local_addr())
        .expect("a port")
        .port()
}

/// Ends a walk that stands on the ONLINE page: left before quitting, or the lobby holds the
/// name for the next walk of the same profile.
const LEAVE: &str = "press circle; until screen=page page=multiplayer within 600; ticks 120";

/// Starts `who`'s game on `script`, with the host thread's lines in its log.
fn drive(lab: &Lab, root: &Path, who: &str, log: &str, script: &str) -> Proc {
    drive_env(lab, root, who, log, script, &[])
}

/// [`drive`], the game given `env` as well.
fn drive_env(
    lab: &Lab,
    root: &Path,
    who: &str,
    log: &str,
    script: &str,
    env: &[(&str, &str)],
) -> Proc {
    let state = lab.dir.join(format!("{log}.jsonl")).display().to_string();
    let root = root.display().to_string();
    let mut told = vec![("RUST_LOG", "warn,oag=info,oag_game=info,oag_net=debug")];
    told.extend(env);
    lab.game_env(
        who,
        log,
        &[
            "--default-lobby",
            &lab.addr,
            "--lobby-ca",
            &root,
            "--drive",
            script,
            "--state-log",
            &state,
        ],
        &told,
    )
}

fn finished(lab: &Lab, log: &str, mut game: Proc) {
    let status = game.finish(240);
    let states = lab.read_states(log);
    assert!(
        status.is_some_and(|status| status.success()),
        "{log} failed: {status:?}\n{}\n{}",
        lab.read(log),
        states.lines().rev().take(5).collect::<Vec<_>>().join("\n")
    );
}

/// The whole claim: a game hosted from the menus is listed, joined from another game's menus,
/// raced to the line and both are back in the room. The end screens are pressed through at once,
/// which is how a host's finish was once left out of the result.
#[test]
#[ignore = "needs a disc image"]
fn a_game_hosted_from_the_menus_is_joined_raced_to_the_end_and_left_in_the_room() {
    let Some((lab, root, _pki)) = lab("hosted") else {
        return;
    };
    let listening = free_port();
    hosting_profile(&lab, "ada", listening);
    // A home router that hands out a port nothing answers on: the lobby's check of it fails and
    // the host offers its own port instead (`docs/networking/online-lobby.md`, part 19).
    let router = FakeRouter::granting(Some(free_port()));
    let to_end = "until stage=race within 6000; until endrace=photo within 30000; ticks 100; \
                  press cross; until endrace=other within 3000; ticks 100; press cross; \
                  ticks 100; press cross; until stage=menu within 3000";
    let host = drive_env(
        &lab,
        &root,
        "ada",
        "ada",
        &format!(
            "{TO_ONLINE}; until screen=page page=online within 3000; {HOST_PAGES}; \
             wait 3000; press down; select setting(laps) within 30000; press right; select seat(1) within 30000; \
             wait 4000; select start; press cross; {to_end}; \
             until rows=seat(1) within 6000; wait 8000"
        ),
        &[("OAG_TEST_ROUTER", router.env.as_str())],
    );
    lab.wait("the room to be listed", 180, |lab| {
        lab.read("lobby").contains("hosts room")
    });
    let guest = drive(
        &lab,
        &root,
        "bob",
        "bob",
        &format!(
            "{TO_ONLINE}; until screen=prompt within 600; press start; \
             until screen=page page=online within 3000; select online_join; press cross; \
             until screen=join within 600; press down; select seat(0) within 3000; press cross; \
             until screen=picker within 600; ticks 60; press cross; {to_end}; \
             until rows=seat(1) within 6000; wait 4000"
        ),
    );
    finished(&lab, "bob", guest);
    finished(&lab, "ada", host);
    router.assert_held_and_removed(listening);
    assert!(
        lab.read("lobby")
            .contains("could not reach you on UDP port"),
        "the router's port was offered first:\n{}",
        lab.read("lobby")
    );
    let (ada, bob) = (lab.read("ada"), lab.read("bob"));
    for (who, log) in [("ada", "ada"), ("bob", "bob")] {
        let (ticks, ok, bad) = lab.progress(log).expect("raced");
        assert!(
            ticks >= 500 && ok > 0 && bad == 0,
            "{who}: tick {ticks}, hashes {ok} ok {bad} bad"
        );
    }
    for slot in [0, 1] {
        let line = ada
            .lines()
            .find(|line| line.contains("board ") && line.contains(&format!("slot {slot} ")))
            .unwrap_or_else(|| panic!("no board line for slot {slot}:\n{ada}"));
        assert!(
            line.contains("(person)") && line.contains("finish tick Some"),
            "slot {slot} has its finish in the result: {line}"
        );
    }
    assert!(
        lab.read("lobby")
            .contains("hosted race is over: every person has finished"),
        "{}",
        lab.read("lobby")
    );
    assert!(bob.contains("online: the race is on"), "{bob}");
}

/// A player loaded before the others keeps the loading screen, which says it waits for them. One
/// who then leaves the race and its room can host a room of their own.
#[cfg(unix)]
#[test]
#[ignore = "needs a disc image"]
fn a_player_waits_for_a_slow_one_then_leaves_and_hosts_their_own_room() {
    let Some((lab, root, _pki)) = lab("wait-host") else {
        return;
    };
    hosting_profile(&lab, "bob", free_port());
    let mut slow = lab.client_env("ada", true, &[], &[]);
    lab.wait("the room to open", 90, |lab| {
        lab.read("ada").contains("online: room 1: 1 in it")
    });
    let shot = lab.dir.join("bob-waits.png");
    let router = FakeRouter::granting(None);
    let bob = drive_env(
        &lab,
        &root,
        "bob",
        "bob",
        &format!(
            "{TO_ONLINE}; until screen=page page=online within 3000; select online_join; \
             press cross; until screen=join within 600; \
             press down; select seat(0) within 3000; press cross; until screen=picker within 600; ticks 60; press cross; \
             until notice=\"WAITING FOR PLAYERS\" within 6000; expect stage=loading; \
             screenshot {}; until stage=race within 6000; ticks 60; escape; ticks 5; expect stage=race; escape; \
             until screen=join within 600; ticks 60; press circle; \
             until screen=page page=online within 600; ticks 60; {HOST_PAGES}; \
             until rows=start within 6000; wait 2000; expect screen=join",
            shot.display()
        ),
        &[("OAG_TEST_ROUTER", router.env.as_str())],
    );
    lab.wait("the race to be handed out", 180, |lab| {
        lab.read("ada").contains("online: the race is on")
    });
    slow.signal("STOP");
    lab.wait("the wait to be said", 60, |lab| {
        lab.read_states("bob").contains("WAITING FOR PLAYERS")
    });
    slow.signal("CONT");
    finished(&lab, "bob", bob);
    slow.kill();
    let lobby = lab.read("lobby");
    assert!(lobby.contains("\"bob\" hosts room Some(2)"), "{lobby}");
}

/// The wait's "PRESS BACK TO LEAVE THE RACE" line is a target: a phone's screen has no BACK
/// button, so a tap on it leaves the race for the room.
#[cfg(unix)]
#[test]
#[ignore = "needs a disc image"]
fn a_tap_on_the_waiting_line_leaves_the_race() {
    let Some((lab, root, _pki)) = lab("wait-tap") else {
        return;
    };
    let mut slow = lab.client_env("ada", true, &[], &[]);
    lab.wait("the room to open", 90, |lab| {
        lab.read("ada").contains("online: room 1: 1 in it")
    });
    let bob = drive_env(
        &lab,
        &root,
        "bob",
        "bob",
        &format!(
            "{TO_ONLINE}; until screen=prompt within 600; press start; \
             until screen=page page=online within 3000; select online_join; \
             press cross; until screen=join within 600; \
             press down; select seat(0) within 3000; press cross; until screen=picker within 600; ticks 60; press cross; \
             until notice=\"WAITING FOR PLAYERS\" within 6000; expect stage=loading; \
             draw; touch tap 720 455; until screen=join within 600"
        ),
        &[("OAG_TOUCH_CONTROLS", "1")],
    );
    lab.wait("the race to be handed out", 180, |lab| {
        lab.read("ada").contains("online: the race is on")
    });
    slow.signal("STOP");
    lab.wait("the wait to be said", 60, |lab| {
        lab.read_states("bob").contains("WAITING FOR PLAYERS")
    });
    finished(&lab, "bob", bob);
    slow.signal("CONT");
    slow.kill();
    let bob = lab.read("bob");
    assert!(bob.contains("leaving the race before its start"), "{bob}");
}

/// The RECONNECTING overlay's way out is a target too: a tap on it gives up at once.
#[test]
#[ignore = "needs a disc image"]
fn a_tap_on_the_reconnecting_line_gives_up() {
    let Some((mut lab, root, _pki)) = lab("reconnect-tap") else {
        return;
    };
    let mut ada = lab.client_env("ada", true, &[], &[]);
    lab.wait("the room to open", 90, |lab| {
        lab.read("ada").contains("online: room 1: 1 in it")
    });
    let bob = drive_env(
        &lab,
        &root,
        "bob",
        "bob",
        &format!(
            "{TO_ONLINE}; until screen=prompt within 600; press start; \
             until screen=page page=online within 3000; select online_join; press cross; \
             until screen=join within 600; \
             press down; select seat(0) within 3000; press cross; until screen=picker within 600; ticks 60; press cross; \
             until stage=race within 6000; until notice=RECONNECTING within 6000; \
             draw; touch tap 718 470; until stage=menu within 600"
        ),
        &[("OAG_TOUCH_CONTROLS", "1")],
    );
    lab.wait("the race to run", 180, |lab| {
        lab.progress("bob")
            .is_some_and(|(ticks, _, _)| ticks >= 120)
    });
    lab.kill_lobby();
    finished(&lab, "bob", bob);
    ada.kill();
}

/// A race process that dies says nothing on its link: the lobby's word that the room is
/// waiting again ends the race for its players, well inside the 30 s a redial would take.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "needs a disc image"]
fn a_dead_race_process_puts_its_players_back_in_the_room() {
    let Some((lab, root, _pki)) = lab("race-died") else {
        return;
    };
    let mut ada = lab.client_env("ada", true, &[], &[]);
    lab.wait("the room to open", 90, |lab| {
        lab.read("ada").contains("online: room 1: 1 in it")
    });
    let shot = lab.dir.join("room.png").display().to_string();
    let bob = drive(
        &lab,
        &root,
        "bob",
        "bob",
        &format!(
            "{TO_ONLINE}; until screen=prompt within 600; press start; \
             until screen=page page=online within 3000; select online_join; press cross; \
             until screen=join within 600; \
             press down; select seat(0) within 3000; press cross; until screen=picker within 600; ticks 60; press cross; \
             until stage=race within 6000; until stage=menu within 60000; \
             until screen=join within 600; ticks 60; screenshot {shot}; quit"
        ),
    );
    lab.wait("the race to run", 180, |lab| {
        lab.progress("bob")
            .is_some_and(|(ticks, _, _)| ticks >= 120)
    });
    lab.kill_race();
    lab.wait("bob to leave the dead race", 20, |lab| {
        lab.read("bob")
            .contains("the network race ended before the finish")
    });
    finished(&lab, "bob", bob);
    assert!(
        lab.read("bob").contains(oag_net::ended::LOBBY_OVER),
        "{}",
        lab.read("bob")
    );
    ada.kill();
}

/// Escape or a pad's BACK while a network race loads leaves that race, not the game: the player
/// is back in the room, and can leave it and make another.
#[test]
#[ignore = "needs a disc image"]
fn back_while_the_race_loads_leads_back_to_the_room() {
    for (tag, back) in [("load-escape", "escape"), ("load-back", "press circle")] {
        leaves_the_loading_screen(tag, back);
    }
}

fn leaves_the_loading_screen(tag: &str, back: &str) {
    let Some((lab, root, _pki)) = lab(tag) else {
        return;
    };
    hosting_profile(&lab, "bob", free_port());
    let mut ada = lab.client_env("ada", true, &[], &[]);
    lab.wait("the room to open", 90, |lab| {
        lab.read("ada").contains("online: room 1: 1 in it")
    });
    let bob = drive(
        &lab,
        &root,
        "bob",
        "bob",
        &format!(
            "{TO_ONLINE}; until screen=page page=online within 3000; select online_join; \
             press cross; until screen=join within 600; press down; select seat(0) within 3000; \
             press cross; until screen=picker within 600; ticks 60; press cross; \
             until stage=loading within 6000; ticks 2; {back}; until screen=join within 600; \
             ticks 60; press circle; until screen=page page=online within 600; ticks 60; \
             select online_create; press cross; until page=race within 600"
        ),
    );
    finished(&lab, "bob", bob);
    ada.kill();
    let bob = lab.read("bob");
    assert!(bob.contains("leaving the race before its start"), "{bob}");
}

/// The person who made a room quits its race; the other finishes it alone. The world runs on
/// behind their end screens though the server has ended the race, and once they are back in the
/// room, the one who quit joins it again and both race once more.
#[test]
#[ignore = "needs a disc image"]
fn a_race_finished_alone_runs_on_and_its_room_is_joined_again() {
    let Some((lab, root, _pki)) = lab("alone") else {
        return;
    };
    let mut ada = lab.client_env("ada", true, &[], &[]);
    lab.wait("the room to open", 90, |lab| {
        lab.read("ada").contains("online: room 1: 1 in it")
    });
    let bob = drive(
        &lab,
        &root,
        "bob",
        "bob",
        &format!(
            "{TO_ONLINE}; until screen=prompt within 600; press start; \
             until screen=page page=online within 3000; select online_join; press cross; \
             until screen=join within 600; press down; select seat(0) within 3000; press cross; \
             until screen=picker within 600; ticks 60; press cross; until stage=race within 6000; \
             until endrace=photo within 30000; ticks 100; press cross; \
             until endrace=other within 3000; wait 6000; ticks 300; press cross; ticks 100; press cross; until stage=menu within 3000; \
             until rows=seat(1) within 30000; wait 6000; select start; \
             press cross; until stage=race within 6000"
        ),
    );
    lab.wait("the race to run", 180, |lab| {
        lab.progress("ada")
            .is_some_and(|(ticks, _, _)| ticks >= 300)
    });
    ada.kill();
    lab.wait("the server to end the race", 240, |lab| {
        lab.read("lobby").contains("every person has finished")
    });
    let mut back = lab.client_with("ada", false, &[]);
    finished(&lab, "bob", bob);
    back.kill();
    let states: Vec<serde_json::Value> = lab
        .read_states("bob")
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    let behind: Vec<(u64, u64)> = states
        .iter()
        .filter(|state| state["endrace"] == "other")
        .filter_map(|state| Some((state["tick"].as_u64()?, state["sim_tick"].as_u64()?)))
        .collect();
    let (first, last) = (behind[0], behind[behind.len() - 1]);
    assert!(lab.read("bob").contains("net: the server's board matches"));
    assert!(
        last.1 - first.1 >= 300,
        "the world stood still behind the results: {first:?} to {last:?}"
    );
    for pair in behind.windows(2) {
        assert!(
            pair[1].1 >= pair[0].1,
            "the world jumped back behind the results: {:?} to {:?}",
            pair[0],
            pair[1]
        );
    }
}

/// A lobby that goes away on CREATE GAME's pages is said there, and BACK leads to the
/// MULTIPLAYER page: neither a page of a room nobody can make is left nor an ONLINE page with
/// no lobby behind it.
#[test]
#[ignore = "needs a disc image"]
fn a_lobby_lost_on_create_games_pages_leaves_no_dead_page() {
    let to_picker = "set race.mode=single_race; select launch_race; press cross; \
                     until screen=picker within 600; ticks 30; ";
    for (tag, further) in [("lost-race-page", ""), ("lost-track-select", to_picker)] {
        let Some((mut lab, root, _pki)) = lab(tag) else {
            return;
        };
        hosting_profile(&lab, "ada", free_port());
        let game = drive(
            &lab,
            &root,
            "ada",
            tag,
            &format!(
                "{TO_ONLINE}; until screen=page page=online within 3000; select online_create; \
                 press cross; until page=race within 600; ticks 30; {further}\
                 screenshot {}; until screen=join within 30000; ticks 60; press circle; ticks 60; \
                 expect screen=page page=multiplayer",
                lab.dir.join("there.png").display()
            ),
        );
        lab.wait("the page", 120, |lab| lab.dir.join("there.png").exists());
        lab.kill_lobby();
        finished(&lab, tag, game);
    }
}

/// HOST GAME says who learns the address, and says why when it cannot host; no and BACK leave
/// nothing on the lobby; a lobby that goes away is said once, on a screen to leave.
#[test]
#[ignore = "needs a disc image"]
fn hosting_says_who_learns_the_address_and_why_it_cannot_go_on() {
    let bans = oag_testdata::scratch::dir("online-bans");
    let ban_file = bans.path().join("bans.txt");
    std::fs::write(&ban_file, "").expect("an empty ban file");
    let bans_at = ban_file.display().to_string();
    let Some((mut lab, root, _pki)) = lab_with("host-failures", &["--ban-file", &bans_at]) else {
        return;
    };
    let port = free_port();
    hosting_profile(&lab, "ada", port);
    let held = UdpSocket::bind(("0.0.0.0", port)).expect("the hosting port");
    let refused = drive(
        &lab,
        &root,
        "ada",
        "held",
        &format!(
            "{TO_ONLINE}; until screen=page page=online within 3000; select online_host; press cross; \
             expect screen.id=hostnotice; press cross; expect screen=page page=online; ticks 60; \
             select online_host; press cross; mouse 290 672; ticks 5; click; \
             expect screen=page page=online; select online_host; press cross; mouse 800 672; \
             ticks 5; click; until page=race within 600; press circle; \
             until screen=page page=online within 600; \
             {HOST_PAGES}; until screen=join within 600; ticks 30; expect rows!=seat(0); \
             press circle; until screen=page page=online within 600; {LEAVE}"
        ),
    );
    finished(&lab, "held", refused);
    drop(held);
    assert!(
        lab.read("held").contains("online: cannot host:"),
        "{}",
        lab.read("held")
    );
    assert!(
        !lab.read("lobby").contains("hosts room"),
        "saying no, or a port that would not open, registered a room:\n{}",
        lab.read("lobby")
    );
    // BACK while the lobby is still checking the port withdraws the offer quietly.
    let back = drive(
        &lab,
        &root,
        "ada",
        "back",
        &format!(
            "{TO_ONLINE}; until screen=page page=online within 3000; {HOST_PAGES}; \
             press circle; wait 6000; expect screen=page page=online; {LEAVE}"
        ),
    );
    finished(&lab, "back", back);
    assert!(
        !lab.read("back").contains("the lobby refused"),
        "{}",
        lab.read("back")
    );
    // Leaving the room takes the router's port back then, not at the quit six seconds later.
    let router = FakeRouter::granting(None);
    let left = drive_env(
        &lab,
        &root,
        "ada",
        "left",
        &format!(
            "{TO_ONLINE}; until screen=page page=online within 3000; {HOST_PAGES}; \
             wait 3000; press circle; wait 6000; expect screen=page page=online; {LEAVE}"
        ),
        &[("OAG_TEST_ROUTER", router.env.as_str())],
    );
    finished(&lab, "left", left);
    let quit = std::time::Instant::now();
    let removed = router.assert_held_and_removed(port);
    assert!(
        quit - removed > std::time::Duration::from_secs(4),
        "removed {:?} before the quit",
        quit - removed
    );
    // A banned key is told so, on a screen with BACK.
    let key = oag_game::identity::load_or_create_at(&lab.dir.join("ada/config/oag/identity.toml"))
        .expect("the profile's key");
    let line = format!(
        "key {} 2026-01-01T00:00:00.000Z altered a race\n",
        oag_net::wt::hex(&key.public())
    );
    std::fs::write(&ban_file, line).expect("a ban");
    // The lobby reads the file again within two seconds of a change.
    std::thread::sleep(std::time::Duration::from_secs(3));
    let banned = drive(
        &lab,
        &root,
        "ada",
        "banned",
        &format!(
            "{TO_ONLINE}; until screen=page page=online within 3000; {HOST_PAGES}; \
             until screen=join within 600; wait 3000; expect rows!=seat(0); press circle; \
             until screen=page page=online within 600; {LEAVE}"
        ),
    );
    finished(&lab, "banned", banned);
    assert!(
        lab.read("banned")
            .contains("you may not host on this lobby"),
        "{}",
        lab.read("banned")
    );
    std::fs::write(&ban_file, "").expect("the ban lifted");
    std::thread::sleep(std::time::Duration::from_secs(3));
    let lost = drive(
        &lab,
        &root,
        "ada",
        "lost",
        &format!(
            "{TO_ONLINE}; until screen=page page=online within 3000; {HOST_PAGES}; \
             wait 3000; press down; select setting(laps) within 30000; until rows!=seat(0) within 30000; \
             wait 2000; press circle; until screen=page page=multiplayer within 600"
        ),
    );
    let mut lost = lost;
    lab.wait("the room to be listed", 180, |lab| {
        assert!(
            lost.0.try_wait().expect("a child").is_none(),
            "the walk ended early:\n{}",
            lab.read("lost")
        );
        lab.read("lost").contains("online: hosting on UDP port")
    });
    std::thread::sleep(std::time::Duration::from_secs(3));
    lab.kill_lobby();
    finished(&lab, "lost", lost);
    let log = lab.read("lost");
    assert_eq!(
        log.matches("online: the lobby link is lost").count(),
        1,
        "a lost lobby is said once:\n{log}"
    );
}

/// A Fury player who raced once offline, confirming Ship Select as it opened, makes a room and
/// a plain HD install joins it: both ready and race without anybody picking a ship. Fails if
/// the host is put on a Fury model online, or if offline moves off the Concept ship.
#[test]
#[ignore = "needs the HD Fury disc and the extracted PSN install"]
fn a_fresh_fury_player_and_a_plain_hd_player_race_without_picking_a_ship() {
    let (Some(fury), Some(plain)) = (
        oag_testdata::exact("hdfury-ps3-eu-dec.iso"),
        oag_testdata::exact("data/extracted/ps3/hd-psn-eu"),
    ) else {
        return;
    };
    let pki = oag_testdata::scratch::dir("online-pki-fresh-hd");
    let authority = Authority::new();
    let files = authority.issue(pki.path(), "127.0.0.1");
    let root = authority.root_file(pki.path()).display().to_string();
    let (chain, key) = (
        files.chain.display().to_string(),
        files.key.display().to_string(),
    );
    let mut lab = Lab::with_lobby_args(
        "fresh-hd",
        fury,
        1200,
        &["--cert-chain", &chain, "--cert-key", &key],
    );
    // Racebox to a race, confirming Ship Select as it opens.
    let offline = "ticks 100; press right; ticks 40; press cross; ticks 60; \
                   until page=race within 3000; set race.mode=single_race; \
                   select launch_race; press cross; until screen=picker within 3000; ticks 60; \
                   press cross; until screen.id=ship-select within 3000; ticks 30; press cross; \
                   until stage=race within 12000";
    let start = |lab: &Lab, who: &str, rest: &str| {
        // The Fury player has raced once offline first, in the same session.
        let to_online = if who == "fury" {
            format!(
                "boot; until stage=menu within 3000; {offline}; ticks 400; press start; \
                 until stage=menu within 3000; expect page=pause; ticks 40; select pause_quit; \
                 press cross; until page=main within 3000; ticks 120; press right; ticks 40; \
                 press right; ticks 40; press cross; ticks 60; \
                 select multiplayer_online; press cross"
            )
        } else {
            HD_TO_ONLINE.to_string()
        };
        let script = format!(
            "{to_online}; until screen=prompt within 3000; press start; \
             until screen=page page=online within 3000; {rest}; \
             until stage=race within 12000; quit"
        );
        // The name question opens on the account's name, and a lobby refuses it twice.
        lab.game_env(
            who,
            who,
            &[
                "--default-lobby",
                &lab.addr,
                "--lobby-ca",
                &root,
                "--drive",
                &script,
            ],
            &[("USER", who)],
        )
    };
    let ship = "until screen.id=ship-select within 3000; ticks 30; press cross; \
                until screen=join within 3000";
    let mut host = start(
        &lab,
        "fury",
        &format!(
            "select online_create; press cross; until page=race within 3000; \
             set race.mode=single_race; select launch_race; press cross; \
             until screen=picker within 3000; ticks 60; press cross; {ship}; \
             until rows=seat(1) within 90000; ticks 120; press down; \
             select start within 3000; press cross"
        ),
    );
    lab.wait("the room to open", 180, |lab| {
        lab.read("fury").contains(r#""id":"seat(0)""#)
    });
    lab.game_image = Some(plain);
    let mut guest = start(
        &lab,
        "plain",
        // Plain HD goes straight to the room list: it shows no Ship Select on JOIN GAME.
        "select online_join; press cross; until screen=join within 3000; ticks 120; \
         press down; select seat(0) within 3000; press cross",
    );
    for (who, game) in [("fury", &mut host), ("plain", &mut guest)] {
        let status = game.finish(240);
        assert!(
            status.is_some_and(|status| status.success()),
            "{who}: {status:?}\n{}\n{}",
            lab.read(who),
            lab.read("lobby")
        );
    }
    assert!(
        lab.read("fury").contains("Assegai_c1"),
        "offline flew the Concept ship first"
    );
    let saved = settings(&lab, "fury");
    assert!(
        saved.contains("variant_chosen = false"),
        "neither the bare confirms nor the room picked a model:\n{saved}"
    );
    lab.game_image = None;
    let script = format!("boot; until stage=menu within 3000; {offline}; quit");
    let status = lab
        .game_env("fury", "after", &["--drive", &script], &[("USER", "fury")])
        .finish(240);
    assert!(
        status.is_some_and(|status| status.success()),
        "{}",
        lab.read("after")
    );
    assert!(
        lab.read("after").contains("Assegai_c1"),
        "offline still flies the Concept ship:\n{}",
        lab.read("after")
    );
}

/// 2048's front end down to the ONLINE page, the name question answered.
const VITA_TO_ONLINE: &str = "until frontend=\"Boot Intro Movie\" within 600; press start; \
     until frontend=TitleScreen within 600; press cross; \
     until frontend=GameModeChoice within 600; ticks 60; \
     press right; ticks 20; press right; ticks 20; press right; ticks 20; \
     press cross; until page=multiplayer within 600; ticks 20; \
     select multiplayer_online; press cross; until screen=prompt within 600; press start; \
     until screen=page page=online within 3000";

/// The TEAM row values and selection last seen on each circuit, off a run's state lines.
fn team_rows(states: &str) -> std::collections::BTreeMap<String, (usize, String)> {
    let mut offered = std::collections::BTreeMap::new();
    for line in states.lines() {
        let state: serde_json::Value = serde_json::from_str(line).expect("a state line");
        let mut track = None;
        let mut teams = None;
        for row in state["screen"]["rows"].as_array().into_iter().flatten() {
            match row["setting"].as_str() {
                Some("race.track") => track = row["value"].as_str().map(str::to_string),
                Some("race.team") => {
                    teams = row["values"]
                        .as_array()
                        .map(Vec::len)
                        .zip(row["value"].as_str().map(str::to_string));
                }
                _ => {}
            }
        }
        if let (Some(track), Some(teams)) = (track, teams) {
            offered.insert(track, teams);
        }
    }
    offered
}

/// A 2048 owner can fly an HD craft where the lobby's room may be raced with HD players: the
/// TEAM row of CREATE GAME offers HD's twelve on a shared circuit, and only there. A stored HD
/// pick falls back to one of 2048's own on a 2048 circuit, and the room made there takes it.
#[test]
#[ignore = "needs the extracted 2048 package"]
fn a_2048_creating_online_may_fly_an_hd_craft_on_an_hd_circuit() {
    let Some(image) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let Some((lab, root, _pki)) = lab_on("vita-create", image, &[]) else {
        return;
    };
    let script = format!(
        "{VITA_TO_ONLINE}; select online_create; press cross; until page=race within 3000; ticks 20; \
         set race.mode=single_race; set race.track=square; ticks 5; \
         set race.track=Moa_Therma; ticks 5; set race.team=Triakis; ticks 5; \
         set race.track=square; ticks 5; select launch_race; press cross; \
         until screen=join within 3000; wait 4000; press circle; \
         until screen=page page=online within 600; {LEAVE}"
    );
    let states = walk(&lab, &root, "vita", "create", &lab.addr, &script);
    let offered = team_rows(&states);
    let (square, team) = offered.get("square").expect("square");
    assert_eq!(*square, 5, "{offered:?}");
    assert!(team.ends_with("2048\\3"), "{offered:?}");
    assert_eq!(
        offered.get("Moa_Therma").map(|row| row.0),
        Some(17),
        "{offered:?}"
    );
    let said = lab.read("vita-create");
    assert!(!said.contains("the lobby refused"), "{said}");
}

/// A server with the HD disc alone makes no room a 2048 in its own craft could never start:
/// CREATE GAME says so instead.
#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn a_2048_in_its_own_craft_makes_no_room_on_a_server_without_2048() {
    let (Some(hd), Some(vita)) = (
        oag_testdata::image("hdfury-ps3-eu-dec.iso"),
        oag_testdata::exact("data/extracted/vita/PCSF00007"),
    ) else {
        return;
    };
    let Some((mut lab, root, _pki)) = lab_on("vita-hd-server", hd, &[]) else {
        return;
    };
    lab.game_image = Some(vita);
    let script = format!(
        "{VITA_TO_ONLINE}; select online_create; press cross; until page=race within 3000; ticks 20; \
         set race.mode=single_race; set race.track=Moa_Therma; ticks 5; select launch_race; \
         press cross; wait 3000; press circle; ticks 60; expect screen=page page=online; \
         wait 3000"
    );
    walk(&lab, &root, "vita", "create", &lab.addr, &script);
    let said = lab.read("vita-create");
    assert!(
        said.contains("online: HD SHIPS AND CIRCUITS ONLY"),
        "{said}"
    );
    assert!(
        !said.contains("the lobby refused"),
        "no room was made to refuse: {said}"
    );
}
