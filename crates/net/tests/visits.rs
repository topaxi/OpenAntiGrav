//! What a lobby counts each UTC day (`docs/networking/self-hosting.md`, "Visitors per day"),
//! through a real lobby over WebTransport on localhost: who counts, rooms and races, the day
//! turning, a restart, and that the file and the line name nobody. No disc, and the lobby's
//! own clock.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use oag_net::link::Link;
use oag_net::online::client::LobbyClient;
use oag_net::online::hostkey::PlayerKey;
use oag_net::online::race_proc::{Ended, Handle, Runner, Status};
use oag_net::online::visits::{Day, Visits};
use oag_net::wire::board::{Board, BoardRow};
use oag_net::wire::online::RaceJob;

use crate::online::{Lab, TITLE, config, settings};
use crate::player_host::{hosted_room_starts_keyed, player_host};

/// 2026-10-25T00:00:00Z, in seconds since the epoch.
const MIDNIGHT: u64 = 1_792_886_400;

#[derive(Clone)]
struct Hand(Arc<Mutex<SystemTime>>);

impl Hand {
    fn at(seconds: i64) -> Self {
        let hand = Self(Arc::new(Mutex::new(UNIX_EPOCH)));
        hand.set(seconds);
        hand
    }

    fn set(&self, seconds: i64) {
        *self.0.lock().expect("clock") =
            UNIX_EPOCH + Duration::from_secs(MIDNIGHT.saturating_add_signed(seconds));
    }

    fn lab(&self, file: &Path, runner: Box<dyn Runner>) -> Lab {
        let mut lab = Lab::with_config(config(), runner);
        let hand = self.clone();
        lab.server.count_into(
            Visits::open(file.to_path_buf())
                .with_clock(Box::new(move || *hand.0.lock().expect("clock"))),
        );
        lab
    }
}

/// A race that is wherever the test says it is.
#[derive(Clone, Default)]
struct Script(Arc<Mutex<Option<Status>>>);

impl Script {
    fn says(&self, status: Status) {
        *self.0.lock().expect("script") = Some(status);
    }

    fn up(&self) {
        self.says(Status::Up {
            port: 1,
            cert_hash: [7; 32],
        });
    }
}

impl Runner for Script {
    fn launch(&mut self, _: &RaceJob, _: u8) -> Result<Box<dyn Handle>, String> {
        self.says(Status::Starting);
        Ok(Box::new(self.clone()))
    }
}

impl Handle for Script {
    fn poll(&mut self) -> Status {
        self.0
            .lock()
            .expect("script")
            .clone()
            .unwrap_or(Status::Starting)
    }
}

fn board() -> Board {
    Board {
        rows: vec![BoardRow {
            leg_points: 0,
            total_points: 0,
            place: 1,
            slot: 0,
            name: "Zebediah".into(),
            laps: 1,
            finish_ticks: Some(60),
            best_lap_ticks: Some(60),
            eliminations: 0,
        }],
    }
}

fn today(lab: &Lab) -> Day {
    lab.server.visits().today().expect("a day").clone()
}

fn in_room(lab: &Lab, who: usize) -> bool {
    lab.people[who].room.is_some()
}

#[test]
fn a_lobby_counts_each_days_visits_rooms_and_races_across_midnight_and_a_restart() {
    let dir = oag_testdata::scratch::dir("net-visits-lobby");
    let file = dir.path().join("visits.json");
    let clock = Hand::at(-3600);
    let race = Script::default();
    let mut lab = clock.lab(&file, Box::new(race.clone()));
    let key = PlayerKey::generate().expect("a key");

    // Reaching the lobby without saying hello is no visit.
    let silent = oag_net::wt::connect(&lab.addr(), lab.server.cert_hash()).expect("connects");
    let ada = lab.join_keyed("Zebediah", key.public());
    let bob = lab.join("Quillon");

    // A room left without a race.
    lab.people[ada].create(settings());
    lab.until("the room", |lab| in_room(lab, ada));
    lab.people[ada].leave();
    lab.until("left", |lab| !in_room(lab, ada));

    // A room whose race fails to come up, then one that runs to a board.
    lab.room_starts(ada, bob, ["Feisar", "Qirex"]);
    lab.until("launched", |lab| !lab.server.racing_rooms().is_empty());
    race.says(Status::Over(Ended::without_board("died")));
    lab.until("the failure", |lab| lab.server.racing_rooms().is_empty());
    for who in [bob, ada] {
        lab.people[who].leave();
        lab.until("left", |lab| !in_room(lab, who));
    }
    lab.room_starts(ada, bob, ["Feisar", "Qirex"]);
    lab.until("launched", |lab| !lab.server.racing_rooms().is_empty());
    race.up();
    lab.until("the hand-offs", |lab| lab.people[bob].has_handoff());
    race.says(Status::Over(Ended {
        reason: "every person has finished".into(),
        board: board(),
    }));
    lab.until("the end", |lab| lab.server.racing_rooms().is_empty());
    for who in [bob, ada] {
        lab.people[who].leave();
        lab.until("left", |lab| !in_room(lab, who));
    }

    assert_eq!(
        today(&lab),
        Day {
            day: "2026-10-24".into(),
            connections: 2,
            peak_people: 2,
            rooms_opened: 3,
            rooms_closed_without_race: 2,
            races_started: 1,
            races_finished: 1,
            player_hosted_races: 0,
        }
    );

    // The same token on a new link is the same person. The old link stays up until the new
    // one is welcomed: dropped first, the lobby may let the session go before the token arrives.
    let token = lab.people[bob].token.clone().expect("welcomed");
    let link = oag_net::wt::connect(&lab.addr(), lab.server.cert_hash()).expect("connects");
    lab.people.push(LobbyClient::connect(
        Box::new(link) as Box<dyn Link>,
        "Quillon",
        std::slice::from_ref(&lab.edition),
        &token,
    ));
    lab.until("back in", |lab| lab.people.last().expect("bob").welcomed());
    drop(lab.people.swap_remove(bob));
    assert_eq!(today(&lab).connections, 2);
    drop(silent);

    // Midnight, both still connected.
    clock.set(30);
    lab.pump();
    let expected = Day {
        day: "2026-10-25".into(),
        peak_people: 2,
        ..Day::default()
    };
    assert_eq!(today(&lab), expected);
    let cy = lab.join("Ysolde");

    // A player-hosted race, to its result.
    let mut host = player_host(360);
    let room = hosted_room_starts_keyed(&mut lab, ada, bob, &mut host, &key);
    lab.people[ada].host_over(room, "every person has finished", board());
    lab.until("the hosted end", |lab| lab.server.hosted_races() == 0);
    drop(host);
    // A raced hosted room, once closed, is not one that closed without a race.
    for who in [bob, ada] {
        lab.people[who].leave();
        lab.until("left", |lab| !in_room(lab, who));
    }
    lab.pump();
    let second = Day {
        connections: 1,
        peak_people: 3,
        rooms_opened: 1,
        races_started: 1,
        races_finished: 1,
        player_hosted_races: 1,
        ..expected
    };
    assert_eq!(today(&lab), second);
    let line = second.line();
    let secrets = [
        "zebediah".to_string(),
        "quillon".to_string(),
        "ysolde".to_string(),
        "127.0.0.1".to_string(),
        "::1".to_string(),
        token,
        lab.people[cy].token.clone().expect("welcomed"),
        oag_net::wt::hex(&key.public()),
        lab.server.cert_hash_hex(),
        TITLE.to_lowercase(),
    ];
    // A clean stop writes what the throttle still held back.
    lab.server.finish();

    let text = std::fs::read_to_string(&file).expect("the file");
    for secret in &secrets {
        for said in [&text, &line] {
            assert!(
                !said.to_lowercase().contains(&secret.to_lowercase()),
                "{secret} in {said}"
            );
        }
    }

    // A restart the same day goes on from the file.
    clock.set(7200);
    let mut again = clock.lab(&file, Box::new(Script::default()));
    again.join("Zebediah");
    let after = today(&again);
    assert_eq!(
        after,
        Day {
            connections: 2,
            ..second
        }
    );
    let days = again.server.visits().days();
    assert_eq!(days.len(), 2);
    assert_eq!(days[0].connections, 2);
}
