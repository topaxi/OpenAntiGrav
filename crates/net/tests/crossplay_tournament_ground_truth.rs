//! A two-leg Tournament of a Wipeout HD/Fury player and a 2048 with both packs, each from its
//! own disc, through a real lobby and through a LAN host: the server and both clients hold the
//! same points after each leg, and the second leg is the family's circuit too
//! (`docs/networking/tournament.md`, `docs/gameplay/cross-play.md`).

use std::sync::{Arc, Mutex};

use oag_net::client::{Client, Phase};
use oag_net::lan::Hosted;
use oag_net::lan::series::seat_token;
use oag_net::link::Link;
use oag_net::online::client::Handoff;
use oag_net::wire::board::Board;
use oag_net::wire::online::{Phase as RoomPhase, Refusal, RoomSettings};
use oag_net::wire::{Pick, RaceParams};
use web_time::Duration;

use crate::crossplay_ground_truth::hosting;
use crate::online::{Lab, Racer, step_racers};
use crate::online_crossplay_ground_truth::{edition, lobby, settings, sources};
use crate::tournament_ground_truth::{fly_lan, points, wait_for};

type Title = &'static oag_title::Title;

/// The two circuits, as the family names them.
const CIRCUITS: [&str; 2] = ["sebenco_climb/track.vex", "vineta_k/track.vex"];
/// The craft of the HD player (0) and of the 2048 (1).
const CRAFT: [&str; 2] = ["Assegai", "Triakis_c1"];

/// `owner`'s own entry for the family's circuit.
fn entry(owner: Title, shared: &str) -> String {
    owner
        .cross_play
        .and_then(|play| play.entry(shared))
        .expect("a shared circuit")
}

/// A two-leg Tournament room of `owner`'s title.
fn tournament(owner: Title) -> RoomSettings {
    RoomSettings {
        mode: "tournament".into(),
        track: entry(owner, CIRCUITS[0]),
        legs: vec![entry(owner, CIRCUITS[1])],
        ..settings(owner)
    }
}

/// What one leg left on each end.
struct Leg {
    params: [RaceParams; 2],
    server: Board,
    clients: [Board; 2],
}

/// Flies the leg the room has handed off to `people` (the HD player, then the 2048).
fn fly_leg(
    lab: &mut Lab,
    sources: &[(Title, String); 2],
    people: &[(usize, usize)],
    watcher: usize,
) -> Leg {
    lab.until("the hand-offs", |lab| {
        people.iter().all(|&(who, _)| lab.people[who].has_handoff())
    });
    let handoffs: Vec<Handoff> = people
        .iter()
        .map(|&(who, _)| lab.people[who].take_handoff().expect("handed off"))
        .collect();
    let seen: Vec<Arc<Mutex<Option<RaceParams>>>> = people.iter().map(|_| Arc::default()).collect();
    let mut racers: Vec<Racer> = people
        .iter()
        .zip(&handoffs)
        .zip(&seen)
        .map(|((&(who, title), handoff), seen)| {
            let mut racer = Racer::dial(who, lab, handoff);
            let (source, seen) = (sources[title].1.clone(), seen.clone());
            racer.load = Arc::new(move |params| {
                *seen.lock().expect("params") = Some(params.clone());
                oag_net::race::load(params, &source)
                    .expect("a client loads")
                    .0
            });
            racer
        })
        .collect();
    let started = std::time::Instant::now();
    while racers
        .iter()
        .any(|r| !matches!(r.client.phase(), Phase::Over(_)))
    {
        assert!(
            started.elapsed() < Duration::from_secs(280),
            "the race never ended"
        );
        lab.pump();
        step_racers(&mut racers);
    }
    lab.until("the room back open", |lab| {
        lab.people[watcher]
            .room
            .as_ref()
            .is_some_and(|r| r.phase == RoomPhase::Open && !r.board.rows.is_empty())
    });
    for racer in &racers {
        assert_eq!(racer.mismatches, 0, "a state was refused");
    }
    let server = lab.people[watcher]
        .room
        .as_ref()
        .expect("room")
        .board
        .clone();
    let params: Vec<RaceParams> = seen
        .iter()
        .map(|p| p.lock().expect("params").clone().expect("loaded"))
        .collect();
    let clients: Vec<Board> = racers
        .iter()
        .map(|r| r.client.final_board().expect("told").clone())
        .collect();
    let second = |v: usize| v.min(params.len() - 1);
    Leg {
        params: [params[0].clone(), params[second(1)].clone()],
        server,
        clients: [clients[0].clone(), clients[second(1)].clone()],
    }
}

/// The points law over two legs, `first` then `second`.
fn assert_agree(legs: [&Leg; 2]) {
    for (n, leg) in legs.into_iter().enumerate() {
        assert_eq!(leg.server.rows.len(), 8, "{:?}", leg.server);
        for client in &leg.clients {
            assert_eq!(points(client), points(&leg.server), "leg {n}");
        }
        for params in &leg.params {
            assert_eq!(params.family, "hd-fury", "leg {n}");
            assert_eq!(params.track, CIRCUITS[n], "leg {n}");
            assert_eq!(params.series.as_ref().expect("a leg").leg, n as u8);
        }
    }
    let after_one = points(&legs[0].server);
    let series = legs[1].params[0].series.clone().expect("a leg");
    for &(slot, leg, total) in &after_one {
        assert_eq!(u16::from(leg), total, "nothing before the first leg");
        assert_eq!(series.totals[usize::from(slot)], total);
    }
    for (before, after) in after_one.iter().zip(points(&legs[1].server)) {
        assert_eq!(after.2, before.2 + u16::from(after.1), "slot {}", after.0);
    }
}

/// `owner` (0 HD, 1 2048) makes the room on a server that holds `server`'s image alone, and the
/// other joins it. With `leaves` the other title's player leaves between the legs.
fn online_tournament(owner: usize, server: usize, leaves: bool) {
    let Some(sources) = sources() else { return };
    let mut lab = lobby(&sources[server]);
    let people: Vec<usize> = [("ada", 0), ("bob", 1)]
        .into_iter()
        .map(|(name, title)| {
            lab.edition = edition(&sources[title].1).0;
            lab.join(name)
        })
        .collect();
    let (host, guest) = (people[owner], people[1 - owner]);
    lab.people[host].create(tournament(sources[owner].0));
    lab.until("the room", |lab| {
        lab.people[host].room.is_some() || lab.people[host].refused.is_some()
    });
    assert!(
        lab.people[host].refused.is_none(),
        "{:?}",
        lab.people[host].refused
    );
    let room = lab.people[host].room.as_ref().expect("room").id;
    lab.people[host].ready(CRAFT[owner], true, oag_physics::pilot_assist::Level::Off);
    lab.until("the pick", |lab| {
        lab.people[host]
            .room
            .as_ref()
            .is_some_and(|r| !r.family.is_empty())
    });
    lab.people[guest].join(room);
    lab.until("the join", |lab| {
        lab.people[guest]
            .room
            .as_ref()
            .is_some_and(|r| r.members.len() == 2)
    });
    lab.people[guest].ready(
        CRAFT[1 - owner],
        true,
        oag_physics::pilot_assist::Level::Off,
    );
    lab.until("both ready", |lab| {
        lab.people[host]
            .room
            .as_ref()
            .is_some_and(|r| r.members.iter().all(|m| m.ready))
    });
    lab.people[host].start();

    let both = [(people[0], 0), (people[1], 1)];
    let first = fly_leg(&mut lab, &sources, &both, host);
    // Between the races the room names the circuit now due, as the family does.
    lab.until("the next race named", |lab| {
        lab.people[host]
            .room
            .as_ref()
            .is_some_and(|r| r.leg == 2 && r.circuit == CIRCUITS[1] && r.family == "hd-fury")
    });
    let second = if leaves {
        lab.people[guest].leave();
        lab.until("the guest gone", |lab| {
            lab.people[host]
                .room
                .as_ref()
                .is_some_and(|r| r.members.len() == 1)
        });
        lab.people[host].rematch();
        fly_leg(&mut lab, &sources, &[(host, owner)], host)
    } else {
        for who in people.clone() {
            lab.people[who].rematch();
        }
        fly_leg(&mut lab, &sources, &both, host)
    };
    assert_agree([&first, &second]);
    if leaves {
        let series = second.params[0].series.as_ref().expect("a leg");
        assert_ne!(series.absent, 0, "the guest's seat is empty");
    }
}

#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn an_hd_owner_and_a_2048_race_a_tournament_on_a_server_with_the_hd_disc() {
    online_tournament(0, 0, false);
}

#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn a_2048_owner_and_hd_race_a_tournament_on_a_server_with_the_2048_disc() {
    online_tournament(1, 1, false);
}

/// The server has no image of the room's title, so both legs load on the family's other one.
#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn a_2048_owners_tournament_is_raced_on_a_server_with_the_hd_disc_alone() {
    online_tournament(1, 0, false);
}

/// A 2048 room's second leg stays the family's when its only HD player has gone.
#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn a_tournament_stays_mixed_when_the_other_title_leaves_between_legs() {
    online_tournament(1, 1, true);
}

/// A 2048's own craft has no Tournament: the room's owner is refused one.
#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn a_2048_tournament_room_takes_no_2048_craft() {
    let Some(sources) = sources() else { return };
    let mut lab = lobby(&sources[1]);
    lab.edition = edition(&sources[1].1).0;
    let owner = lab.join("ada");
    lab.people[owner].create(tournament(sources[1].0));
    lab.until("the room", |lab| lab.people[owner].room.is_some());
    lab.people[owner].ready(r"Feisar2048\1", true, oag_physics::pilot_assist::Level::Off);
    lab.until("the refusal", |lab| lab.people[owner].refused.is_some());
    let (why, _) = lab.people[owner].refused.clone().expect("refused");
    assert_eq!(why, Refusal::FamilyOnly);
}

/// `owner` hosts on a LAN, the other joins, and both fly both legs.
fn lan_tournament(owner: usize, joiner_returns: bool) {
    let Some(sources) = sources() else { return };
    let mut config = hosting(&sources[owner], CIRCUITS[0]);
    config.params.mode = "tournament".into();
    config.params.laps = 1;
    config.params.team = CRAFT[owner].into();
    config.legs = vec![entry(sources[owner].0, CIRCUITS[1])];
    let half = config.half.expect("both packs");
    let (hosted, own_link) = Hosted::spawn(config).expect("hosts");
    let addr = format!("127.0.0.1:{}", hosted.port());
    let other = 1 - owner;
    let pick = |title: usize| Pick {
        team: CRAFT[title],
        title: sources[title].0.name,
        family: half.play().family,
        ..Pick::default()
    };
    let dial = |name: &str, title: usize, token: &str| {
        let link = oag_net::wt::connect(&addr, hosted.hash()).expect("connects");
        Client::connect_seat(Box::new(link) as Box<dyn Link>, name, pick(title), token)
    };
    let mut clients = vec![
        Client::connect_as(Box::new(own_link) as Box<dyn Link>, "Ada", pick(owner)),
        dial("Bob", other, ""),
    ];
    wait_for(|| hosted.status().names.len() == 2);
    hosted.start();
    let both = [sources[owner].1.as_str(), sources[other].1.as_str()];
    let first = fly_lan(&mut clients, &both);
    drop(clients);
    let mut clients = vec![Client::connect_seat(
        Box::new(hosted.next_leg()) as Box<dyn Link>,
        "Ada",
        pick(owner),
        &seat_token(0),
    )];
    if joiner_returns {
        clients.push(dial("Bob", other, &seat_token(1)));
    }
    let second = fly_lan(&mut clients, &both);

    for (n, leg) in [&first, &second].into_iter().enumerate() {
        for end in leg.iter() {
            assert_eq!(points(&end.board), points(&leg[0].board), "leg {n}");
            assert_eq!(end.params.family, "hd-fury", "leg {n}");
            assert_eq!(end.params.track, CIRCUITS[n], "leg {n}");
        }
    }
    let (one, two) = (points(&first[0].board), points(&second[0].board));
    for (before, after) in one.iter().zip(&two) {
        assert_eq!(after.2, before.2 + u16::from(after.1), "slot {}", after.0);
    }
    assert_eq!(second.len(), if joiner_returns { 2 } else { 1 });
}

#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn an_hd_lan_host_runs_a_mixed_tournament() {
    lan_tournament(0, true);
}

#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn a_2048_lan_host_runs_a_mixed_tournament() {
    lan_tournament(1, true);
}

/// The HD player leaves after the first race: the 2048 host's second stays the family's.
#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn a_2048_lan_tournament_stays_mixed_without_the_person_who_left() {
    lan_tournament(1, false);
}
