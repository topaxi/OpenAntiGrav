//! A Wipeout HD/Fury player and a 2048 with both packs in one online room, through a real
//! lobby over real sockets, on a server that holds the disc of **one** of the two titles
//! (`docs/gameplay/cross-play.md`, "Online rooms"). Both directions: the server's image and
//! the room's title are each the other one.
//!
//! The guest also drops out mid-race and comes back on its seat token, which a mixed room has
//! to do by state, not by re-running inputs.

use std::sync::Arc;

use oag_net::client::Phase;
use oag_net::online::client::Handoff;
use oag_net::online::race_proc::{Limits, ThreadRunner};
use oag_net::online::rooms::Config as RoomsConfig;
use oag_net::wire::board::Board;
use oag_net::wire::online::{Edition, Phase as RoomPhase, RoomSettings};
use web_time::Duration;

use crate::online::{Lab, Racer, config, step_racers};

type Title = &'static oag_title::Title;

/// HD and 2048, or `None` without the data.
pub(crate) fn sources() -> Option<[(Title, String); 2]> {
    let hd = oag_testdata::image("hdfury-ps3-eu-dec.iso")?;
    let vita = oag_testdata::exact("data/extracted/vita/PCSF00007")?;
    Some([hd, vita].map(|path| {
        let source = path.display().to_string();
        let title = oag_source::title::identify(&source).expect("a title");
        (title, source)
    }))
}

/// The edition a machine says of `source`, as the lobby and the menus build it.
pub(crate) fn edition(source: &str) -> (Edition, oag_net::online::rooms::Offered) {
    let mut opened = oag_source::title::open_server_source(source, Vec::new(), Vec::new())
        .expect("a title's source");
    let family = oag_title::cross_play::Half::of(
        opened.title,
        opened.archives.add_ons.iter().map(|add_on| add_on.archive),
    )
    .map_or_else(String::new, |half| half.play().family.to_string());
    let edition = Edition {
        title: opened.title.name.to_string(),
        platform: opened.archives.layout.platform.to_string(),
        build: oag_net::BUILD_VERSION.to_string(),
        family,
        ..Edition::default()
    };
    let offered = oag_net::extract::offer_of(&mut opened).into_offered();
    (edition, offered)
}

/// A lobby with the image of `server` alone.
pub(crate) fn lobby(server: &(Title, String)) -> Lab {
    let (edition, offered) = edition(&server.1);
    let (source, held) = (server.1.clone(), server.0.name);
    let mut config = config();
    config.rooms = RoomsConfig {
        titles: vec![edition],
        offered: vec![offered],
        kin: oag_source::title::ALL.to_vec(),
        countdown_ms: 100,
        seed: Some(0x5EED),
        ..RoomsConfig::default()
    };
    Lab::with_config(
        config,
        Box::new(ThreadRunner {
            // The real runner picks its disc image by the title the lobby names.
            load: Arc::new(move |params| {
                assert_eq!(params.title, held, "a title this server has no disc of");
                Ok(oag_net::race::load(params, &source)?.0)
            }),
            listen: "127.0.0.1:0".parse().expect("addr"),
            limits: Limits {
                join_timeout: Duration::from_secs(90),
                max_ticks: 60 * 60 * 5,
                ..Limits::default()
            },
        }),
    )
}

/// The room's settings, on the circuit of `owner`'s own name for it.
pub(crate) fn settings(owner: Title) -> RoomSettings {
    let track = owner
        .cross_play
        .and_then(|play| play.entry("sebenco_climb/track.vex"))
        .expect("a shared circuit");
    RoomSettings {
        legs: Vec::new(),
        title: owner.name.into(),
        track,
        class: "RAPIER".into(),
        mode: "single_race".into(),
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
    }
}

/// The racer of `who`, on their own title's copy of the game.
fn racer(who: usize, lab: &Lab, handoff: &Handoff, source: &str) -> Racer {
    let mut racer = Racer::dial(who, lab, handoff);
    let source = source.to_string();
    racer.load = Arc::new(move |params| {
        oag_net::race::load(params, &source)
            .expect("a client loads")
            .0
    });
    racer
}

fn ticks(racer: &Racer) -> u32 {
    racer.client.confirmed_tick()
}

/// The HD player (0) and the 2048 (1) race a room of `owner`'s title on a server that holds
/// the other one. The guest drops mid-race and takes its seat back.
fn one_room_on_one_image(owner: usize, server: usize) {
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
    let craft = ["Assegai", "Triakis_c1"];
    lab.people[host].create(settings(sources[owner].0));
    lab.until("the room", |lab| lab.people[host].room.is_some());
    let room = lab.people[host].room.as_ref().expect("room").id;
    lab.people[host].ready(craft[owner], true, oag_physics::pilot_assist::Level::Off);
    lab.until("the pick", |lab| {
        lab.people[host]
            .room
            .as_ref()
            .is_some_and(|r| !r.family.is_empty())
    });
    // The other title's list carries it, with the circuit's family name.
    lab.people[guest].list();
    lab.until("the list", |lab| {
        lab.people[guest].rooms.iter().any(|r| r.id == room)
    });
    let row = lab.people[guest]
        .rooms
        .iter()
        .find(|r| r.id == room)
        .expect("listed");
    assert!(row.joinable, "{row:?}");
    assert_eq!(row.circuit, "sebenco_climb/track.vex");
    lab.people[guest].join(room);
    lab.until("the join", |lab| {
        lab.people[guest]
            .room
            .as_ref()
            .is_some_and(|r| r.members.len() == 2)
    });
    lab.people[guest].ready(
        craft[1 - owner],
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
    lab.until("the hand-offs", |lab| {
        people.iter().all(|&who| lab.people[who].has_handoff())
    });
    let handoffs: Vec<Handoff> = people
        .iter()
        .map(|&who| lab.people[who].take_handoff().expect("handed off"))
        .collect();
    let mut racers: Vec<Racer> = (0..2)
        .map(|title| racer(people[title], &lab, &handoffs[title], &sources[title].1))
        .collect();

    let started = std::time::Instant::now();
    let mut dropped = false;
    while racers
        .iter()
        .any(|r| !matches!(r.client.phase(), Phase::Over(_)))
    {
        assert!(
            started.elapsed() < Duration::from_secs(240),
            "the race never ended"
        );
        lab.pump();
        step_racers(&mut racers);
        if !dropped && ticks(&racers[1 - owner]) > 600 {
            dropped = true;
            let guest_title = 1 - owner;
            racers[guest_title] = racer(
                people[guest_title],
                &lab,
                &handoffs[guest_title],
                &sources[guest_title].1,
            );
        }
    }
    assert!(dropped, "the guest never dropped");

    let server_board = {
        lab.until("the room back open", |lab| {
            lab.people[host]
                .room
                .as_ref()
                .is_some_and(|r| r.phase == RoomPhase::Open && !r.board.rows.is_empty())
        });
        lab.people[host].room.as_ref().expect("room").board.clone()
    };
    assert_eq!(server_board.rows.len(), 8, "{server_board:?}");
    for (title, racer) in racers.iter().enumerate() {
        assert_eq!(racer.mismatches, 0, "title {title} refused a state");
        assert!(
            racer.matches == 0,
            "a mixed room compares states, not hashes"
        );
        let board: &Board = racer.client.final_board().expect("told the board");
        assert!(
            board.same_race_as(&server_board),
            "title {title}: {board:?}"
        );
        let own = racer.race.as_ref().expect("loaded");
        let shown =
            oag_net::race::final_board(own, &[Some("ada".to_string()), Some("bob".to_string())]);
        let places = |board: &Board| -> Vec<(u8, u8)> {
            board.rows.iter().map(|row| (row.place, row.slot)).collect()
        };
        assert_eq!(places(&shown), places(&server_board), "title {title}");
    }
}

#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn a_2048s_room_is_raced_on_a_server_with_the_hd_disc_alone() {
    one_room_on_one_image(1, 0);
}

#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn an_hd_room_is_raced_on_a_server_with_the_2048_disc_alone() {
    one_room_on_one_image(0, 1);
}
