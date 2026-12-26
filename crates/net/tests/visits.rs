//! What a lobby counts each UTC day (`docs/networking/self-hosting.md`, "Visitors per day"),
//! through a real lobby over WebTransport on localhost: who counts, rooms and races, the day
//! turning, a restart, and that the file and the line name nobody. No disc, and the lobby's
//! own clock.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use oag_net::link::Link;
use oag_net::online::client::LobbyClient;
use oag_net::online::hostkey::PlayerKey;
use oag_net::online::race_proc::{Ended, Handle, Runner, Status};
use oag_net::online::visits::{Day, Visits};
use oag_net::wire::PROTOCOL;
use oag_net::wire::board::{Board, BoardRow};
use oag_net::wire::online::RaceJob;
use oag_net::wire::online::{Message, Phase as RoomPhase};

use crate::online::{
    Lab, TITLE, child_runner, config, edition, fake_race, gate, settings, wait_at,
};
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

/// Every launch of the race under way fails before it comes up, until the lobby gives up.
fn dies_at_launch(lab: &mut Lab, race: &Script, owner: usize) {
    let started = std::time::Instant::now();
    while lab.phase(owner) != Some(RoomPhase::Open) || !lab.server.racing_rooms().is_empty() {
        assert!(started.elapsed() < Duration::from_secs(60), "never gave up");
        if !lab.server.racing_rooms().is_empty() {
            race.says(Status::Over(Ended::without_board("died")));
        }
        lab.pump();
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

fn one(key: &str) -> BTreeMap<String, u64> {
    [(key.to_string(), 1)].into()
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
    dies_at_launch(&mut lab, &race, ada);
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
        lost: false,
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
            races_failed_to_start: 1,
            races_started: 1,
            races_finished: 1,
            peak_races: 1,
            racers: 2,
            races_by_title: one("other"),
            races_by_mode: one("single_race"),
            ..Day::default()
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
        peak_races: 1,
        racers: 2,
        races_by_title: one("other"),
        races_by_mode: one("single_race"),
        ..expected.clone()
    };
    assert_eq!(today(&lab), second);
    let line = second.lines().join("\n");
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

/// How each race that came up ended, the line for a slot, and what is left running at a stop.
#[test]
fn every_started_race_ends_in_one_count_and_the_line_for_a_slot_is_measured() {
    let dir = oag_testdata::scratch::dir("net-visits-ends");
    let file = dir.path().join("visits.json");
    let clock = Hand::at(3600);
    let race = Script::default();
    let mut lab = clock.lab(&file, Box::new(race.clone()));
    let (ada, bob) = (lab.join("Zebediah"), lab.join("Quillon"));
    let (cy, dee) = (lab.join("Ysolde"), lab.join("Wendel"));

    // Aborted: the race came up and ended with no board, its process saying why.
    lab.room_starts(ada, bob, ["Feisar", "Qirex"]);
    lab.until("launched", |lab| !lab.server.racing_rooms().is_empty());
    race.up();
    lab.until("the hand-offs", |lab| lab.people[bob].has_handoff());
    // A second room stands in line for the one slot.
    lab.room_starts(cy, dee, ["Auricom", "Assegai"]);
    lab.until("told it is next", |lab| {
        lab.phase(cy) == Some(RoomPhase::Queued { position: 1 })
    });
    clock.set(3690);
    lab.pump();
    race.says(Status::Over(Ended::without_board("everybody left")));
    lab.until("the second room's turn", |lab| {
        lab.phase(cy) == Some(RoomPhase::Racing)
    });

    // Crashed: the process was lost.
    race.up();
    lab.until("the hand-offs", |lab| lab.people[dee].has_handoff());
    race.says(Status::Over(Ended::lost("gone")));
    lab.until("the end", |lab| lab.server.racing_rooms().is_empty());

    // Cut by the lobby's stop.
    for who in [bob, ada] {
        lab.people[who].leave();
        lab.until("left", |lab| !in_room(lab, who));
    }
    let _ = lab.people[bob].take_handoff();
    lab.room_starts(ada, bob, ["Feisar", "Qirex"]);
    lab.until("launched", |lab| !lab.server.racing_rooms().is_empty());
    race.up();
    lab.until("the hand-offs", |lab| lab.people[bob].has_handoff());
    let day = today(&lab);
    lab.server.finish();
    assert_eq!(
        (day.peak_queue, day.longest_wait_s, day.peak_races),
        (1, 90, 1)
    );

    let stopped = Visits::open(file);
    let [day] = stopped.days() else {
        panic!("one day: {:?}", stopped.days());
    };
    assert_eq!(
        (
            day.races_started,
            day.races_finished,
            day.races_aborted,
            day.races_crashed,
            day.races_cut_by_stop,
            day.racers,
        ),
        (3, 0, 1, 1, 1, 6)
    );
}

/// A race process that dies is a crash, a host that leaves its race closed it, and a host
/// whose link is lost is a crash.
#[test]
fn a_dead_process_and_a_lost_host_are_crashes_and_a_host_that_leaves_is_not() {
    let dir = oag_testdata::scratch::dir("net-visits-crash");
    let file = dir.path().join("visits.json");
    let go = gate(&dir, "crash");
    let script = fake_race(
        &dir,
        "crash",
        &format!(
            "echo 'listening on [::]:45690'\n\
             echo 'cert-hash 0101010101010101010101010101010101010101010101010101010101010101'\n\
             {}\n\
             exit 3",
            wait_at(&go)
        ),
    );
    let clock = Hand::at(3600);
    let mut lab = clock.lab(&file, child_runner(script));
    let (ada, bob) = (lab.join("Zebediah"), lab.join("Quillon"));
    lab.room_starts(ada, bob, ["Feisar", "Qirex"]);
    lab.until("the hand-off", |lab| lab.people[ada].has_handoff());
    std::fs::write(&go, b"").expect("lets the child die");
    lab.until("back open", |lab| lab.phase(ada) == Some(RoomPhase::Open));
    assert_eq!(today(&lab).races_crashed, 1);
    for who in [bob, ada] {
        lab.people[who].leave();
        lab.until("left", |lab| !in_room(lab, who));
    }

    let key = PlayerKey::generate().expect("a key");
    let cy = lab.join_keyed("Ysolde", key.public());
    let mut host = player_host(360);
    hosted_room_starts_keyed(&mut lab, cy, bob, &mut host, &key);
    lab.people[cy].leave();
    lab.until("closed", |lab| {
        lab.server.hosted_races() == 0 && !in_room(lab, bob)
    });
    drop(host);
    assert_eq!(
        (today(&lab).races_aborted, today(&lab).races_crashed),
        (1, 1)
    );

    // Another person hosts: one person's requests are spaced apart.
    let dee = lab.join_keyed("Wendel", key.public());
    let mut host = player_host(360);
    hosted_room_starts_keyed(&mut lab, dee, bob, &mut host, &key);
    // Gone without a word: the link is dropped, not quit.
    let (gone, _) = oag_net::link::Loopback::pair();
    lab.people[dee] = LobbyClient::connect(
        Box::new(gone) as Box<dyn Link>,
        "nobody",
        std::slice::from_ref(&edition()),
        "",
    );
    lab.until("closed", |lab| lab.server.hosted_races() == 0);
    drop(host);
    let day = today(&lab);
    assert_eq!(
        (day.races_started, day.races_aborted, day.races_crashed),
        (3, 1, 2)
    );
}

#[test]
fn the_lobby_counts_whom_it_turns_away_by_reason() {
    let dir = oag_testdata::scratch::dir("net-visits-refused");
    let clock = Hand::at(3600);
    let mut lab = clock.lab(&dir.path().join("visits.json"), Box::new(Script::default()));
    let hello = |protocol: u16, name: &str, build: &str| {
        let mut theirs = edition();
        theirs.build = build.into();
        Message::Hello {
            protocol,
            name: name.into(),
            titles: vec![theirs],
            token: String::new(),
            key: [0; 32],
            proof: [0; 64],
        }
    };
    let build = edition().build;
    lab.join("Zebediah");
    let mut dialled = Vec::new();
    let mut send = |lab: &mut Lab, message: &Message| {
        let mut link = oag_net::wt::connect(&lab.addr(), lab.server.cert_hash()).expect("connects");
        link.send_lobby(message);
        dialled.push(link);
    };
    send(&mut lab, &hello(PROTOCOL + 1, "Quillon", &build));
    send(&mut lab, &hello(PROTOCOL, "Quillon", "0.0 (other)"));
    send(&mut lab, &hello(PROTOCOL, "Zebediah", &build));
    send(&mut lab, &Message::ListRooms);
    // A hello no build of ours can read.
    let mut garbled = oag_net::wt::connect(&lab.addr(), lab.server.cert_hash()).expect("connects");
    garbled.send_reliable(vec![0xFF, 1, 2]);
    lab.until("all five refused", |lab| {
        let day = today(lab);
        day.refused_wrong_build + day.refused_other == 5
    });
    let day = today(&lab);
    assert_eq!(
        (day.refused_wrong_build, day.refused_other, day.connections),
        (3, 2, 1)
    );

    // A lobby that holds nobody, and one that bans this address.
    let bans = dir.path().join("bans.txt");
    std::fs::write(&bans, "addr 127.0.0.1 2026-01-01T00:00:00.000Z banned\n").expect("writes");
    for full in [true, false] {
        let mut limits = config();
        if full {
            limits.max_connections = 0;
        } else {
            limits.ban_file = Some(bans.clone());
        }
        let mut lab = Lab::with_config(limits, Box::new(Script::default()));
        let mut link = oag_net::wt::connect(&lab.addr(), lab.server.cert_hash()).expect("connects");
        link.send_lobby(&hello(PROTOCOL, "Quillon", &build));
        lab.until("refused", |lab| {
            lab.server
                .visits()
                .today()
                .is_some_and(|d| d.refused_full + d.refused_banned == 1)
        });
        let day = today(&lab);
        assert_eq!(
            (day.refused_full, day.refused_banned, day.connections),
            (u64::from(full), u64::from(!full), 0)
        );
    }
}

#[test]
fn a_race_that_cannot_be_launched_failed_to_start_once_its_retries_are_spent() {
    let dir = oag_testdata::scratch::dir("net-visits-nolaunch");
    let clock = Hand::at(3600);
    let file = dir.path().join("visits.json");
    let mut lab = clock.lab(&file, child_runner(dir.path().join("no-such-program")));
    let (ada, bob) = (lab.join("Zebediah"), lab.join("Quillon"));
    lab.room_starts(ada, bob, ["Feisar", "Qirex"]);
    lab.until("given up", |lab| {
        lab.phase(ada) == Some(RoomPhase::Open) && today(lab).races_failed_to_start > 0
    });
    let day = today(&lab);
    assert_eq!((day.races_failed_to_start, day.races_started), (1, 0));
}
