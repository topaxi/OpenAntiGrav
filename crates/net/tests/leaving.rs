//! People who leave, or never arrive, while a lobby race loads.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use oag_gameplay::input::InputSnapshot;
use oag_net::client::{Client, Phase};
use oag_net::online::player_host::{Event, PlayerHost};
use oag_net::online::race_proc::{Handle, Limits, Runner, Status, ThreadRunner};
use oag_net::wire::online::{Phase as RoomPhase, RaceJob};
use web_time::Duration;

use crate::loopback::{headless, params};
use crate::online::{Lab, Racer, fly_once, settings};

/// A race that comes up only when the test says so.
struct Gated(Arc<AtomicBool>);

struct GatedHandle(Arc<AtomicBool>);

/// A race that never comes up, and says when the lobby gave it up.
struct Watched(Arc<AtomicBool>);

struct WatchedHandle(Arc<AtomicBool>);

impl Handle for WatchedHandle {
    fn poll(&mut self) -> Status {
        Status::Starting
    }
}

impl Drop for WatchedHandle {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl Runner for Watched {
    fn launch(&mut self, _job: &RaceJob, _slot: u8) -> Result<Box<dyn Handle>, String> {
        Ok(Box::new(WatchedHandle(self.0.clone())))
    }
}

impl Handle for GatedHandle {
    fn poll(&mut self) -> Status {
        if self.0.load(Ordering::Relaxed) {
            Status::Up {
                port: 47_200,
                cert_hash: [6; 32],
            }
        } else {
            Status::Starting
        }
    }
}

impl Runner for Gated {
    fn launch(&mut self, _job: &RaceJob, _slot: u8) -> Result<Box<dyn Handle>, String> {
        Ok(Box::new(GatedHandle(self.0.clone())))
    }
}

/// Ann, Bob and Cy in one room, all ready, ann having pressed START.
fn three_start(lab: &mut Lab) -> [usize; 3] {
    let people = [lab.join("ann"), lab.join("bob"), lab.join("cy")];
    lab.people[people[0]].create(settings());
    lab.until("the room", |lab| lab.people[people[0]].room.is_some());
    let room = lab.people[people[0]].room.as_ref().expect("room").id;
    for who in &people[1..] {
        lab.people[*who].join(room);
    }
    lab.until("the joins", |lab| {
        people.iter().all(|&who| {
            lab.people[who]
                .room
                .as_ref()
                .is_some_and(|r| r.members.len() == 3)
        })
    });
    for (who, team) in people.iter().zip(["Feisar", "Qirex", "Assegai"]) {
        lab.people[*who].ready(team, true, oag_physics::pilot_assist::Level::Off);
    }
    lab.until("all ready", |lab| {
        lab.people[people[0]]
            .room
            .as_ref()
            .is_some_and(|r| r.members.iter().all(|m| m.ready))
    });
    lab.people[people[0]].start();
    lab.until("racing", |lab| {
        lab.phase(people[0]) == Some(RoomPhase::Racing)
    });
    people
}

#[test]
fn a_person_who_left_while_the_race_loaded_is_not_handed_it() {
    let up = Arc::new(AtomicBool::new(false));
    let mut lab = Lab::new(Box::new(Gated(up.clone())));
    let [ann, bob, cy] = three_start(&mut lab);
    lab.people[cy].leave();
    lab.until("cy out", |lab| lab.people[cy].room.is_none());
    up.store(true, Ordering::Relaxed);
    lab.until("the others handed off", |lab| {
        lab.people[ann].has_handoff() && lab.people[bob].has_handoff()
    });
    for _ in 0..100 {
        lab.pump();
    }
    assert!(!lab.people[cy].has_handoff(), "cy left the room");
}

#[test]
fn a_player_hosted_race_does_not_start_without_its_host() {
    let mut host = PlayerHost::bind(
        "127.0.0.1:0".parse().expect("addr"),
        Limits {
            join_timeout: Duration::from_secs(3),
            max_ticks: 120,
            ..Limits::default()
        },
    )
    .expect("binds");
    let seats = vec![
        ("ann".to_string(), "host-token".to_string()),
        ("bob".to_string(), "guest-token".to_string()),
    ];
    host.launch(
        1,
        RaceJob {
            params: params(2),
            seats,
            keys: vec![[0; 32]; 2],
        },
        Arc::new(|params| Ok(headless(params))),
    );
    let link = oag_net::wt::connect(&format!("127.0.0.1:{}", host.port()), host.hash())
        .expect("connects to the host");
    let mut guest = Client::connect_seat(Box::new(link), "bob", "", "guest-token");
    let mut race = None;
    let started = std::time::Instant::now();
    let ended = loop {
        assert!(started.elapsed() < Duration::from_secs(30), "never over");
        if race.is_none() {
            if let Ok(Some(welcome)) = guest.poll_welcome() {
                let mut loaded = headless(&welcome.params);
                guest.ready(&mut loaded).expect("the same start state");
                race = Some(loaded);
            }
        } else {
            guest.poll();
        }
        if let Some(Event::Over(_, ended)) = host.poll() {
            break ended;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(ended.reason.contains("ann"), "{}", ended.reason);
}

#[test]
fn a_race_starts_without_a_person_who_never_arrives() {
    let mut lab = Lab::new(Box::new(ThreadRunner {
        load: Arc::new(|params| Ok(headless(params))),
        listen: "127.0.0.1:0".parse().expect("addr"),
        limits: Limits {
            join_timeout: Duration::from_secs(3),
            max_ticks: 120,
            ..Limits::default()
        },
    }));
    let [ann, bob, cy] = three_start(&mut lab);
    lab.people[cy].leave();
    lab.until("the hand-offs", |lab| {
        lab.people[ann].has_handoff() && lab.people[bob].has_handoff()
    });
    let mut racers: Vec<Racer> = [ann, bob]
        .iter()
        .map(|&who| {
            let handoff = lab.people[who].take_handoff().expect("handed off");
            Racer::dial(who, &lab, &handoff)
        })
        .collect();
    let started = std::time::Instant::now();
    while !racers
        .iter()
        .all(|r| matches!(r.client.phase(), Phase::Over(_)))
    {
        assert!(started.elapsed() < Duration::from_secs(40), "never ended");
        fly_once(&mut lab, &mut racers);
    }
    for racer in &racers {
        assert!(
            racer.matches > 50,
            "raced: {} ticks agreed, {:?}",
            racer.matches,
            racer.client.phase()
        );
        assert_eq!(racer.mismatches, 0);
    }
}

#[test]
fn a_race_everybody_left_while_it_loaded_frees_its_slot() {
    let dropped = Arc::new(AtomicBool::new(false));
    let mut lab = Lab::new(Box::new(Watched(dropped.clone())));
    let [ann, bob, cy] = three_start(&mut lab);
    lab.people[ann].leave();
    lab.people[bob].leave();
    lab.until("two out", |lab| {
        lab.people[ann].room.is_none() && lab.people[bob].room.is_none()
    });
    assert!(!dropped.load(Ordering::Relaxed), "cy is still coming");
    lab.people[cy].leave();
    lab.until("the slot freed", |_| dropped.load(Ordering::Relaxed));
}

/// A player host and ann's and bob's games, ann the host's own, run until the host says the
/// race is over or both games have heard something. Only the named ones load the race; what
/// each game heard after its welcome.
fn hosted_load(loads: [bool; 2]) -> [Option<Phase>; 2] {
    let mut host = PlayerHost::bind(
        "127.0.0.1:0".parse().expect("addr"),
        Limits {
            join_timeout: Duration::from_secs(3),
            max_ticks: 120,
            ..Limits::default()
        },
    )
    .expect("binds");
    let seats = vec![
        ("ann".to_string(), "host-token".to_string()),
        ("bob".to_string(), "guest-token".to_string()),
    ];
    host.launch(
        1,
        RaceJob {
            params: params(2),
            seats,
            keys: vec![[0; 32]; 2],
        },
        Arc::new(|params| Ok(headless(params))),
    );
    // The lobby hands nobody over before the host is up, and it turns an earlier dial away.
    let launched = std::time::Instant::now();
    while !matches!(host.poll(), Some(Event::Up(_))) {
        assert!(launched.elapsed() < Duration::from_secs(20), "never up");
        std::thread::sleep(Duration::from_millis(5));
    }
    let mut games: Vec<(Client, bool)> = [("ann", "host-token"), ("bob", "guest-token")]
        .into_iter()
        .map(|(name, token)| {
            let link = oag_net::wt::connect(&format!("127.0.0.1:{}", host.port()), host.hash())
                .expect("connects to the host");
            (Client::connect_seat(Box::new(link), name, "", token), false)
        })
        .collect();
    let started = std::time::Instant::now();
    let mut over = None;
    loop {
        for ((client, welcomed), loads) in games.iter_mut().zip(loads) {
            if !*welcomed {
                if let Ok(Some(welcome)) = client.poll_welcome() {
                    *welcomed = true;
                    if loads {
                        client
                            .ready(&mut headless(&welcome.params))
                            .expect("the same start state");
                    }
                }
            } else {
                client.poll();
            }
        }
        if matches!(host.poll(), Some(Event::Over(..))) {
            over.get_or_insert_with(std::time::Instant::now);
        }
        let told = games
            .iter()
            .zip(loads)
            .filter(|(_, loads)| !loads)
            .all(|((client, _), _)| matches!(client.phase(), Phase::Over(_)));
        // A second more for the last words to arrive.
        let waited = over.is_some_and(|at| at.elapsed() > std::time::Duration::from_secs(2));
        if (told && over.is_some()) || waited || (told && loads[0]) {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(30), "never told");
        std::thread::sleep(Duration::from_millis(5));
    }
    let mut heard = games.iter().map(|(client, _)| Some(client.phase().clone()));
    [heard.next().flatten(), heard.next().flatten()]
}

#[test]
fn a_game_still_loading_when_the_race_starts_without_it_is_told() {
    let [_, bob] = hosted_load([true, false]);
    assert_eq!(bob, Some(Phase::Over("the race has started".into())));
}

#[test]
fn the_games_are_told_why_a_race_nobody_loaded_failed() {
    for heard in hosted_load([false, false]) {
        let Some(Phase::Over(why)) = heard else {
            panic!("not told: {heard:?}");
        };
        assert!(why.contains("not everyone loaded"), "{why}");
    }
}

/// Neither game touches anything: the server's race is ended and its slot freed, and both are
/// told. A player-hosted race takes no slot and runs on (the test below).
#[test]
fn a_server_race_nobody_plays_is_ended_early() {
    let mut lab = Lab::new(Box::new(ThreadRunner {
        load: Arc::new(|params| Ok(headless(params))),
        listen: "127.0.0.1:0".parse().expect("addr"),
        limits: Limits {
            join_timeout: Duration::from_secs(3),
            idle_timeout: Some(Duration::from_secs(2)),
            ..Limits::default()
        },
    }));
    let [ann, bob, cy] = three_start(&mut lab);
    lab.people[cy].leave();
    lab.until("the hand-offs", |lab| {
        lab.people[ann].has_handoff() && lab.people[bob].has_handoff()
    });
    let mut games: Vec<Racer> = [ann, bob]
        .iter()
        .map(|&who| {
            let handoff = lab.people[who].take_handoff().expect("handed off");
            Racer::dial(who, &lab, &handoff)
        })
        .collect();
    let started = std::time::Instant::now();
    let told = loop {
        assert!(started.elapsed() < Duration::from_secs(20), "never ended");
        for game in &mut games {
            let Some(race) = game.race.as_mut() else {
                if let Ok(Some(welcome)) = game.client.poll_welcome() {
                    let mut race = headless(&welcome.params);
                    game.client.ready(&mut race).expect("the same start state");
                    game.race = Some(race);
                }
                continue;
            };
            game.client.poll();
            if matches!(game.client.phase(), Phase::Racing) {
                game.client.step(race, &InputSnapshot::new());
            }
        }
        lab.pump();
        let told: Vec<&Phase> = games.iter().map(|game| game.client.phase()).collect();
        if told.iter().all(|phase| matches!(phase, Phase::Over(_))) {
            break format!("{told:?}");
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(told.matches(oag_net::ended::IDLE).count(), 2, "{told}");
}

#[test]
fn a_player_hosted_race_nobody_plays_is_not_ended_for_that() {
    let mut host = PlayerHost::bind(
        "127.0.0.1:0".parse().expect("addr"),
        Limits {
            join_timeout: Duration::from_secs(3),
            max_ticks: 180,
            idle_timeout: Some(Duration::from_secs(1)),
        },
    )
    .expect("binds");
    let seats = vec![("ann".to_string(), "host-token".to_string())];
    host.launch(
        1,
        RaceJob {
            params: params(1),
            seats,
            keys: vec![[0; 32]],
        },
        Arc::new(|params| Ok(headless(params))),
    );
    let launched = std::time::Instant::now();
    while !matches!(host.poll(), Some(Event::Up(_))) {
        assert!(launched.elapsed() < Duration::from_secs(20), "never up");
        std::thread::sleep(Duration::from_millis(5));
    }
    let link = oag_net::wt::connect(&format!("127.0.0.1:{}", host.port()), host.hash())
        .expect("connects to the host");
    let mut own = Client::connect_seat(Box::new(link), "ann", "", "host-token");
    let mut loaded = false;
    let ended = loop {
        assert!(launched.elapsed() < Duration::from_secs(40), "never over");
        if loaded {
            own.poll();
        } else if let Ok(Some(welcome)) = own.poll_welcome() {
            own.ready(&mut headless(&welcome.params))
                .expect("the same start state");
            loaded = true;
        }
        if let Some(Event::Over(_, ended)) = host.poll() {
            break ended;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(ended.reason, "--max-ticks reached");
}
