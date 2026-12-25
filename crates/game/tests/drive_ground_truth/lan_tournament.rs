//! A LAN Tournament of two one-lap races between two games over loopback, both flown with
//! `--net-bot`: the picks made in the room fly both races, no TEAM row comes between them,
//! and both games end on the standings (`docs/networking/tournament.md`, "LAN").

use std::net::UdpSocket;
use std::path::Path;

use serde_json::Value;

use super::{Run, drive_in, hd};

fn free_port() -> u16 {
    UdpSocket::bind(("127.0.0.1", 0))
        .expect("a free port")
        .local_addr()
        .expect("bound")
        .port()
}

fn play(image: &Path, tag: &str, script: &str, discovery: u16) -> Run {
    let discovery = discovery.to_string();
    let run = drive_in(
        oag_testdata::scratch::dir(&format!("drive-{tag}")),
        "state.jsonl",
        image,
        script,
        None,
        &[("OAG_TEST_DISCOVERY_PORT", &discovery)],
        // A hosted race draws its own seed, which the harness's pin would refuse.
        &[
            "--seed",
            "1",
            "--net-bot",
            "--net-laps",
            "1",
            "--net-port",
            "0",
        ],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    run
}

const TO_LAN: &str = "boot; until stage=menu within 3000; ticks 100; press right; ticks 40; \
                      press right; ticks 40; press cross; ticks 60; select multiplayer_lan; \
                      press cross; until page=lan within 600; ticks 30";

/// From the first race's start to the standings of the second. `between` is what this game
/// does on the board of the first, with the TEAM row looked for once it has asked for more.
fn two_races(between: &str) -> String {
    format!(
        "until stage=race within 100000; until standings=hidden within 100000; ticks 30; \
         press cross; until endrace_options=ER_NEXT_RACE within 600; ticks 10; {between}; \
         until stage=race within 100000; until standings=hidden within 100000; ticks 30; \
         press cross; until standings=shown within 600"
    )
}

/// What each race this game flew named, in order: its circuit, the ship flown here and the
/// craft in the room's two seats.
fn flown(run: &Run) -> Vec<(String, String, Vec<String>)> {
    let mut races: Vec<(String, String, Vec<String>)> = Vec::new();
    for state in run.states.iter().filter(|state| state["stage"] == "race") {
        let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
        let track = text(&state["race"]["track"]);
        let names = text(&state["craft_names"]);
        if names.is_empty() || races.last().is_some_and(|last| last.0 == track) {
            continue;
        }
        let seats = names.split(',').take(2).map(str::to_string).collect();
        races.push((track, text(&state["race"]["team"]), seats));
    }
    races
}

#[test]
#[ignore = "needs an HD Fury disc image in data/images/"]
fn a_lan_tournament_keeps_the_rooms_picks_and_offers_no_team_row_between_races() {
    let Some(image) = hd() else {
        return;
    };
    let discovery = free_port();
    let host = format!(
        "{TO_LAN}; select lan_host; press cross; until page=race within 3000; ticks 60; \
         set race.mode=tournament; ticks 10; set race.tournament_races=2; ticks 10; \
         select launch_race; press cross; until screen=picker within 600; ticks 30; press cross; \
         until rows=ship within 6000; until rows=seat(1) within 20000; wait 4000; \
         select start; press cross; {}",
        // First on: the host's lobby waits for the joiner.
        two_races("press cross; wait 1000; expect stage=menu rows!=ship")
    );
    let joiner = format!(
        "{TO_LAN}; wait 6000; select lan_join; press cross; until screen=join; \
         select empty; press cross; until screen=prompt; type 127.0.0.1; press start; \
         select seat(0) within 6000; press cross; until rows=ship within 6000; \
         select ship; press right; wait 1000; {}",
        two_races("wait 5000; press cross; wait 200; expect rows!=ship")
    );
    let (host, joiner) = std::thread::scope(|scope| {
        let image = &image;
        let joiner = scope.spawn(move || play(image, "lan-cup-joiner", &joiner, discovery));
        let host = play(image, "lan-cup-host", &host, discovery);
        (host, joiner.join().expect("the joiner"))
    });
    let (host, joiner) = (flown(&host), flown(&joiner));
    assert_eq!((host.len(), joiner.len()), (2, 2), "{host:?} {joiner:?}");
    assert_ne!(host[0].0, host[1].0, "the second race is the next circuit");
    let seats = [host[0].1.to_uppercase(), joiner[0].1.to_uppercase()];
    assert_ne!(seats[0], seats[1], "the joiner stepped to another ship");
    for race in host.iter().chain(&joiner) {
        assert_eq!(race.2, seats, "{host:?} {joiner:?}");
    }
    assert_eq!((&host[1].1, &joiner[1].1), (&host[0].1, &joiner[0].1));
}
