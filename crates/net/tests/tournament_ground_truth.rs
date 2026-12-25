//! A two-leg Tournament of two people and six of our AI on Wipeout HD/Fury, through a real
//! lobby over real sockets, flown to its end: the server and both clients hold the same points
//! after each leg and at the end, the second leg fields the first's teams on the grid the
//! totals give (`docs/networking/tournament.md`).

use std::sync::Arc;

use oag_net::client::Phase;
use oag_net::online::client::Handoff;
use oag_net::online::race_proc::{Limits, ThreadRunner};
use oag_net::online::rooms::Config as RoomsConfig;
use oag_net::wire::RaceParams;
use oag_net::wire::board::Board;
use oag_net::wire::online::{Phase as RoomPhase, RoomSettings};
use web_time::Duration;

use crate::online::{Lab, Racer, config, step_racers};
use crate::online_crossplay_ground_truth::edition;

/// What one leg left on each end.
struct Leg {
    params: RaceParams,
    server: Board,
    clients: [Board; 2],
    teams: Vec<String>,
}

/// `(slot, points this leg, total)`, by slot.
pub(crate) fn points(board: &Board) -> Vec<(u8, u8, u16)> {
    let mut rows: Vec<_> = board
        .rows
        .iter()
        .map(|row| (row.slot, row.leg_points, row.total_points))
        .collect();
    rows.sort_unstable();
    rows
}

/// Flies the leg the room has handed off. With `rejoin`, the second person's game is lost
/// past that tick and dials again on the same hand-off.
fn fly_leg(lab: &mut Lab, people: [usize; 2], source: &str, mut rejoin: Option<u32>) -> Leg {
    lab.until("the hand-offs", |lab| {
        people.iter().all(|&who| lab.people[who].has_handoff())
    });
    let handoffs: Vec<Handoff> = people
        .iter()
        .map(|&who| lab.people[who].take_handoff().expect("handed off"))
        .collect();
    let params: Arc<std::sync::Mutex<Option<RaceParams>>> = Arc::default();
    let dial = |lab: &Lab, n: usize| {
        let mut racer = Racer::dial(people[n], lab, &handoffs[n]);
        let (source, seen) = (source.to_string(), params.clone());
        racer.load = Arc::new(move |params| {
            *seen.lock().expect("params") = Some(params.clone());
            oag_net::race::load(params, &source)
                .expect("a client loads")
                .0
        });
        racer
    };
    let mut racers: Vec<Racer> = (0..2).map(|n| dial(lab, n)).collect();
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
        if rejoin.is_some_and(|tick| racers[1].client.confirmed_tick() > tick) {
            rejoin = None;
            let seat = racers[1].seat;
            racers[1] = dial(lab, 1);
            while racers[1].seat.is_none() {
                lab.pump();
                step_racers(&mut racers);
            }
            assert_eq!(racers[1].seat, seat, "the same seat again");
        }
    }
    assert!(rejoin.is_none(), "the person never dropped");
    lab.until("the room back open", |lab| {
        lab.people[people[0]]
            .room
            .as_ref()
            .is_some_and(|r| r.phase == RoomPhase::Open && !r.board.rows.is_empty())
    });
    for racer in &racers {
        assert_eq!(racer.mismatches, 0);
        assert!(racer.matches > 500, "{}", racer.matches);
        assert!(racer.seat.is_some());
    }
    let server = lab.people[people[0]]
        .room
        .as_ref()
        .expect("room")
        .board
        .clone();
    let clients = [0, 1].map(|n: usize| racers[n].client.final_board().expect("told").clone());
    let teams = racers[0]
        .race
        .as_ref()
        .expect("loaded")
        .core
        .slot_teams()
        .to_vec();
    let params = params.lock().expect("params").clone().expect("loaded");
    Leg {
        params,
        server,
        clients,
        teams,
    }
}

#[test]
#[ignore = "needs HD Fury data"]
fn two_people_race_a_two_leg_tournament_and_agree_on_the_standings() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let source = image.display().to_string();
    let (edition, offered) = edition(&source);
    let (load_from, title) = (source.clone(), edition.title.clone());
    let tracks: Vec<String> = offered.tracks.iter().take(2).cloned().collect();
    let mut config = config();
    config.rooms = RoomsConfig {
        titles: vec![edition.clone()],
        offered: vec![offered],
        kin: oag_source::title::ALL.to_vec(),
        countdown_ms: 100,
        seed: Some(0x5EED),
        ..RoomsConfig::default()
    };
    let mut lab = Lab::with_config(
        config,
        Box::new(ThreadRunner {
            load: Arc::new(move |params| Ok(oag_net::race::load(params, &load_from)?.0)),
            listen: "127.0.0.1:0".parse().expect("addr"),
            limits: Limits {
                join_timeout: Duration::from_secs(120),
                max_ticks: 60 * 60 * 5,
                ..Limits::default()
            },
        }),
    );
    lab.edition = edition;
    let people = [lab.join("ada"), lab.join("bob")];
    lab.people[people[0]].create(RoomSettings {
        title,
        track: tracks[0].clone(),
        legs: vec![tracks[1].clone()],
        class: "PHANTOM".into(),
        mode: "tournament".into(),
        max_players: 8,
        opponents: true,
        laps: 1,
        no_barrel_rolls: false,
        pilot_assist: false,
        weapons: true,
        zone_target: 0,
        eliminator_rules: String::new(),
        eliminator_score_target: 0,
        eliminator_kill_target: 0,
    });
    lab.until("the room", |lab| lab.people[people[0]].room.is_some());
    let room = lab.people[people[0]].room.as_ref().expect("room").id;
    lab.people[people[1]].join(room);
    lab.until("the join", |lab| lab.people[people[1]].room.is_some());
    for (who, team) in people.into_iter().zip(["Assegai", "Feisar"]) {
        lab.people[who].ready(team, true, oag_physics::pilot_assist::Level::Off);
    }
    lab.until("both ready", |lab| {
        lab.people[people[0]]
            .room
            .as_ref()
            .is_some_and(|r| r.members.len() == 2 && r.members.iter().all(|m| m.ready))
    });
    lab.people[people[0]].start();

    let first = fly_leg(&mut lab, people, &source, None);
    // NEXT RACE from both; nobody presses START.
    for who in people {
        lab.people[who].rematch();
    }
    let second = fly_leg(&mut lab, people, &source, Some(900));

    for (leg, n) in [(&first, 0), (&second, 1)] {
        assert_eq!(leg.server.rows.len(), 8, "{:?}", leg.server);
        for client in &leg.clients {
            assert_eq!(points(client), points(&leg.server), "leg {n}");
        }
        assert_eq!(leg.params.series.as_ref().expect("a leg").leg, n as u8);
        assert_eq!(leg.params.track, tracks[n]);
    }
    let after_one = points(&first.server);
    let series = second.params.series.clone().expect("a leg");
    for &(slot, leg, total) in &after_one {
        assert_eq!(u16::from(leg), total, "nothing before the first leg");
        assert_eq!(series.totals[usize::from(slot)], total);
    }
    assert_eq!(
        after_one.iter().map(|row| u32::from(row.1)).sum::<u32>(),
        29,
        "8 6 5 4 3 2 1 0, every craft having raced"
    );
    for (before, after) in after_one.iter().zip(points(&second.server)) {
        assert_eq!(after.2, before.2 + u16::from(after.1), "slot {}", after.0);
    }
    assert_eq!(second.teams, first.teams, "the first leg's field");
    let grid: Vec<u16> = series
        .grid
        .iter()
        .map(|&slot| series.totals[usize::from(slot)])
        .collect();
    assert!(grid.windows(2).all(|w| w[0] >= w[1]), "{grid:?}");
    // The grid the server dealt is the one the race is laid out on.
    let mut plain = second.params.clone();
    if let Some(series) = &mut plain.series {
        series.grid.clear();
    }
    let dealt = oag_net::race::load(&second.params, &source)
        .expect("loads")
        .0;
    let other = oag_net::race::load(&plain, &source).expect("loads").0;
    assert_ne!(
        oag_net::race::fingerprint(&dealt, &second.params),
        oag_net::race::fingerprint(&other, &plain)
    );
}

/// The LAN half: the host and one joiner over real sockets, each dialling again for the second
/// leg, on the same standings.
#[test]
#[ignore = "needs HD Fury data"]
fn a_lan_host_runs_the_second_leg_for_the_people_who_dial_again() {
    lan_tournament(true);
}

/// The joiner leaves after the first race: the second starts without them once the host has
/// waited, our AI flies their craft, and their points stay as they were.
#[test]
#[ignore = "needs HD Fury data"]
fn a_lan_tournament_goes_on_without_a_person_who_left_between_races() {
    lan_tournament(false);
}

fn lan_tournament(joiner_returns: bool) {
    use oag_net::client::Client;
    use oag_net::lan::series::seat_token;
    use oag_net::lan::{Config, Hosted};
    use oag_net::link::Link;

    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let source = image.display().to_string();
    let (edition, offered) = edition(&source);
    let params = RaceParams {
        title: edition.title.clone(),
        track: offered.tracks[0].clone(),
        mode: "tournament".into(),
        class: "PHANTOM".into(),
        laps: 1,
        people: 1,
        seed: 0x5EED,
        teams: Vec::new(),
        opponents: true,
        ..crate::net_ground_truth::params()
    };
    let (hosted, own_link) = Hosted::spawn(Config {
        half: None,
        mount: None,
        source: source.clone(),
        params,
        name: "Ada".into(),
        track_label: String::new(),
        port: 0,
        platform: edition.platform.clone(),
        build: "test".into(),
        content: 0,
        discovery_port: 0,
        legs: vec![offered.tracks[1].clone()],
        share: None,
    })
    .expect("hosts");
    let addr = format!("127.0.0.1:{}", hosted.port());
    let dial = |token: &str| {
        let link = oag_net::wt::connect(&addr, hosted.hash()).expect("connects");
        Client::connect_seat(Box::new(link) as Box<dyn Link>, "Bob", "", token)
    };
    let mut clients = vec![
        Client::connect(Box::new(own_link) as Box<dyn Link>, "Ada"),
        dial(""),
    ];
    wait_for(|| hosted.status().names.len() == 2);
    hosted.start();

    let first = fly_lan(&mut clients, &[&source]);
    for (seat, leg) in first.iter().enumerate() {
        assert_eq!(leg.seat, seat);
    }
    drop(clients);
    let mut clients = vec![Client::connect_seat(
        Box::new(hosted.next_leg()) as Box<dyn Link>,
        "Ada",
        "",
        &seat_token(0),
    )];
    if joiner_returns {
        clients.push(dial(&seat_token(1)));
    }
    let second = fly_lan(&mut clients, &[&source]);

    let board = |leg: &[LanEnd]| {
        for end in leg {
            assert_eq!(points(&end.board), points(&leg[0].board));
        }
        points(&leg[0].board)
    };
    let (one, two) = (board(&first), board(&second));
    assert_eq!(one.iter().map(|row| u32::from(row.1)).sum::<u32>(), 29);
    for (before, after) in one.iter().zip(&two) {
        assert_eq!(after.2, before.2 + u16::from(after.1), "slot {}", after.0);
    }
    assert_eq!(second.len(), if joiner_returns { 2 } else { 1 });
    for (seat, leg) in second.iter().enumerate() {
        assert_eq!(leg.seat, seat);
        let series = leg.params.series.as_ref().expect("a leg");
        let gone = if joiner_returns { 0 } else { 0b10 };
        assert_eq!((series.leg, series.absent), (1, gone));
        assert_eq!(leg.params.track, offered.tracks[1]);
    }
    if !joiner_returns {
        assert_eq!(two[1].1, 0, "an empty seat scores nothing");
        assert_eq!(two[1].2, one[1].2, "and keeps what it had");
        assert!(second[0].moved[1], "our AI flies the empty seat");
    }
}

/// What one client saw of a leg.
pub(crate) struct LanEnd {
    pub(crate) seat: usize,
    pub(crate) params: RaceParams,
    pub(crate) board: Board,
    /// Which craft ended away from where they started.
    pub(crate) moved: Vec<bool>,
}

pub(crate) fn wait_for(mut done: impl FnMut() -> bool) {
    let started = std::time::Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(240), "stalled");
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub(crate) fn fly_lan(clients: &mut [oag_net::client::Client], sources: &[&str]) -> Vec<LanEnd> {
    let mut welcomes = Vec::new();
    for client in clients.iter_mut() {
        let mut welcome = None;
        wait_for(|| {
            welcome = client.poll_welcome().expect("welcomed");
            welcome.is_some()
        });
        welcomes.push(welcome.expect("welcome"));
    }
    let mut races: Vec<_> = welcomes
        .iter()
        .zip(sources.iter().cycle())
        .map(|(w, source)| oag_net::race::load(&w.params, source).expect("loads").0)
        .collect();
    for (client, race) in clients.iter_mut().zip(&mut races) {
        client.ready(race).expect("the same start state");
    }
    let places = |race: &oag_raceplay::Race| -> Vec<[f32; 3]> {
        let world = &race.core.sim.world;
        world.ships[..usize::from(world.ship_count)]
            .iter()
            .map(|ship| ship.physics.body.position.to_array())
            .collect()
    };
    let grid = places(&races[0]);
    wait_for(|| {
        for (client, race) in clients.iter_mut().zip(&mut races) {
            client.poll();
            if client.phase() == &Phase::Racing {
                let own = client.bot_input(race);
                client.step(race, &own);
            }
        }
        std::thread::sleep(Duration::from_micros(14_000));
        clients.iter().all(|c| matches!(c.phase(), Phase::Over(_)))
    });
    clients
        .iter_mut()
        .zip(welcomes)
        .zip(&races)
        .map(|((client, welcome), race)| {
            assert_eq!(client.take_stats().hash_mismatches, 0);
            LanEnd {
                seat: welcome.seat,
                params: welcome.params,
                board: client
                    .final_board()
                    .unwrap_or_else(|| panic!("no final board: {:?}", client.phase()))
                    .clone(),
                moved: grid
                    .iter()
                    .zip(places(race))
                    .map(|(from, to)| from.iter().zip(to).any(|(a, b)| (a - b).abs() > 50.0))
                    .collect(),
            }
        })
        .collect()
}
