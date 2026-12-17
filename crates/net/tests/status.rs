//! What a lobby says of itself (`docs/networking/self-hosting.md`, "Is it running?"): the
//! snapshot through a lobby's life, that it names nobody, and the `status` command over files.
//! The real process writing the file is `status_ground_truth`.

use std::process::Command;
use std::time::{Duration, SystemTime};

use oag_net::online::hostkey::PlayerKey;
use oag_net::online::status::{EVERY, State, Status};

use crate::online::{Lab, TITLE, thread_runner};

/// The server's own words, as the file holds them.
fn said(lab: &Lab) -> (Status, String) {
    let status = lab.server.status(EVERY);
    let text = status.to_json();
    (status, text)
}

#[test]
fn the_status_follows_a_lobby_from_idle_to_closing_and_names_nobody() {
    let mut lab = Lab::new(thread_runner(600));
    let (idle, _) = said(&lab);
    assert_eq!(idle.state, State::Running);
    assert_eq!((idle.people, idle.rooms, idle.races), (0, 0, 0));
    assert_eq!(idle.version, oag_net::BUILD_VERSION);
    assert!(!idle.slots[0].racing);
    let ends = idle
        .certificate_ends
        .as_deref()
        .expect("a minted certificate ends");
    let ends = oag_log::stamp::parse(ends).expect("a stamp");
    let days = ends
        .duration_since(SystemTime::now())
        .expect("in the future")
        .as_secs()
        / 86_400;
    assert!((12..=13).contains(&days), "{days} days");

    let keys = [PlayerKey::generate(), PlayerKey::generate()].map(|k| k.expect("a key"));
    let ada = lab.join_keyed("Zebediah", keys[0].public());
    let bob = lab.join_keyed("Quillon", keys[1].public());
    lab.until("both connected", |lab| lab.server.connected() == 2);
    let (two, _) = said(&lab);
    assert_eq!((two.people, two.rooms), (2, 0));
    assert!(two.changed_from(&idle));

    lab.room_starts(ada, bob, ["Feisar", "Qirex"]);
    let (room, _) = said(&lab);
    assert_eq!(room.rooms, 1);
    lab.until("the race", |lab| {
        lab.people[ada].has_handoff() && lab.people[bob].has_handoff()
    });
    let (racing, text) = said(&lab);
    assert_eq!(racing.races, 1);
    assert_eq!(racing.player_hosted_races, 0);
    assert!(racing.slots[0].racing);
    assert_eq!(racing.slots[0].title.as_deref(), Some(TITLE));
    assert!(racing.slots[0].for_seconds.is_some());

    let seat = lab.people[ada].take_handoff().expect("handoff");
    let mut secrets = vec![
        "zebediah".to_string(),
        "quillon".to_string(),
        "127.0.0.1".to_string(),
        "::1".to_string(),
        "feisar".to_string(),
        seat.token.clone(),
        lab.people[ada].token.clone().expect("welcomed"),
        lab.people[bob].token.clone().expect("welcomed"),
        lab.server.cert_hash_hex(),
        oag_net::wt::hex(&seat.cert_hash),
    ];
    secrets.extend(keys.iter().map(|k| oag_net::wt::hex(&k.public())));
    let lower = text.to_lowercase();
    for secret in &secrets {
        assert!(
            !lower.contains(&secret.to_lowercase()),
            "{secret} in {text}"
        );
    }

    lab.server.begin_closing();
    let (closing, _) = said(&lab);
    assert_eq!(closing.state, State::Closing);
    assert!(closing.changed_from(&racing));
}

/// `oag-server status` on `text`, as its exit code and everything it printed.
fn status_of(text: Option<&str>, more: &[&str]) -> (Option<i32>, String) {
    let dir = oag_testdata::scratch::dir("net-status-reader");
    let file = dir.path().join("status.json");
    if let Some(text) = text {
        std::fs::write(&file, text).expect("writes");
    }
    let out = Command::new(env!("CARGO_BIN_EXE_oag-server"))
        .arg("status")
        .arg(&file)
        .args(more)
        .output()
        .expect("runs");
    let said = [out.stdout, out.stderr].concat();
    (
        out.status.code(),
        String::from_utf8_lossy(&said).into_owned(),
    )
}

#[test]
fn the_status_command_exits_by_what_the_file_says_and_how_old_it_is() {
    let lab = Lab::new(thread_runner(60));
    let mut status = lab.server.status(EVERY);

    let (code, said) = status_of(Some(&status.to_json()), &[]);
    assert_eq!(code, Some(0), "{said}");
    for line in [
        "lobby: running",
        "people: 0, rooms: 0, races: 0",
        "race slot 0: free",
    ] {
        assert!(said.contains(line), "{line:?} missing: {said}");
    }
    assert!(said.lines().count() <= 7, "{said}");

    let (code, json) = status_of(Some(&status.to_json()), &["--json"]);
    assert_eq!((code, json), (Some(0), status.to_json()));

    status.state = State::Closing;
    let (code, said) = status_of(Some(&status.to_json()), &[]);
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("closing"), "{said}");

    status.state = State::Stopped;
    let (code, said) = status_of(Some(&status.to_json()), &[]);
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("lobby: stopped"), "{said}");

    status.state = State::Running;
    status.written = oag_log::stamp::format(SystemTime::now() - Duration::from_secs(60));
    let (code, said) = status_of(Some(&status.to_json()), &[]);
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("not running"), "{said}");

    for unreadable in [None, Some("half a"), Some("{\"format\": 99}")] {
        let (code, said) = status_of(unreadable, &[]);
        assert_eq!(code, Some(2), "{said}");
        assert!(said.contains("not running"), "{said}");
    }
}
