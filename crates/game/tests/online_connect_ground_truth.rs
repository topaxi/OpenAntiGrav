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

use crate::net_rejoin_ground_truth::{Lab, Proc};
use crate::pki::Authority;

/// Nothing listens here.
const CLOSED: &str = "127.0.0.1:1";

/// From the disc's front end to the ONLINE row, confirmed.
const TO_ONLINE: &str = "boot; until stage=menu within 3000; select multiplayer; press cross; \
                         select multiplayer_online; press cross";

fn lab(tag: &str) -> Option<(Lab, std::path::PathBuf, oag_testdata::scratch::TempDir)> {
    lab_banning(tag, None)
}

/// [`lab`], the lobby reading `bans` as its ban file.
fn lab_banning(
    tag: &str,
    bans: Option<&Path>,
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
    let bans = bans.map(|path| path.display().to_string());
    let mut args = vec!["--cert-chain", &chain, "--cert-key", &key];
    if let Some(bans) = &bans {
        args.extend(["--ban-file", bans]);
    }
    let lab = Lab::with_lobby_args(tag, image, 600, &args);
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
        !saved.contains("hash = \"\"\nname = \"\""),
        "the name is kept:\n{saved}"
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

/// A room another `oag-game` made is joined from the menus of a fresh profile on the default
/// lobby, and both race it.
#[test]
#[ignore = "needs a disc image"]
fn a_room_is_joined_from_the_menus_and_raced() {
    let Some((lab, root, _pki)) = lab("race") else {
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
    host.kill();
    let (ticks, ok, bad) = lab.progress("host").expect("the host raced");
    assert!(
        ticks >= 500 && ok > 0 && bad == 0,
        "host: tick {ticks}, hashes {ok} ok {bad} bad"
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
        format!("[online]\nname = \"{who}\"\nhost_port = {port}\n"),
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
    let state = lab.dir.join(format!("{log}.jsonl")).display().to_string();
    let root = root.display().to_string();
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
        &[("RUST_LOG", "warn,oag=info,oag_game=info,oag_net=debug")],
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
    hosting_profile(&lab, "ada", free_port());
    let to_end = "until stage=race within 6000; until endrace=photo within 30000; ticks 100; \
                  press cross; until endrace=other within 3000; ticks 100; press cross; \
                  ticks 100; press cross; until stage=menu within 3000";
    let host = drive(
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
             until screen=picker within 600; ticks 60; press cross; until screen=join within 600; \
             press down; select seat(0) within 3000; press cross; {to_end}; \
             until rows=seat(1) within 6000; wait 4000"
        ),
    );
    finished(&lab, "bob", guest);
    finished(&lab, "ada", host);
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

/// HOST GAME says who learns the address, and says why when it cannot host; no and BACK leave
/// nothing on the lobby; a lobby that goes away is said once, on a screen to leave.
#[test]
#[ignore = "needs a disc image"]
fn hosting_says_who_learns_the_address_and_why_it_cannot_go_on() {
    let bans = oag_testdata::scratch::dir("online-bans");
    let ban_file = bans.path().join("bans.txt");
    std::fs::write(&ban_file, "").expect("an empty ban file");
    let Some((mut lab, root, _pki)) = lab_banning("host-failures", Some(&ban_file)) else {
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
