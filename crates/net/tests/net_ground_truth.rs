//! A networked race on a real circuit, in one process: a server and two clients
//! over [`Loopback`] behind a 100 ms round trip ([`Shim`]), the clients flown by
//! the player's own driver (`Client::bot_input`), and the rest of the grid
//! the AI. The claims: every confirmed tick's state hash agrees on both clients,
//! the prediction is wrong often enough that corrections happen, and the
//! corrections land where the server is.
//!
//! The round trip is paced on the wall clock (the shim delays by real time), so
//! this takes the race's length in seconds.

use crate::pki::{Authority, localhost};
use oag_net::client::Client;
use oag_net::host::Host;
use oag_net::link::{Conditions, Link, Loopback, Shim};
use oag_net::wire::RaceParams;

use crate::loopback::{Pace, Pilot, drive, drop_and_return, tokened};

pub(crate) const IMAGE: &str = "pulse-psp-eu.chd";

pub(crate) fn params() -> RaceParams {
    RaceParams {
        series: None,
        family: String::new(),
        liveries: Vec::new(),
        mods: Vec::new(),
        title: String::new(),
        track: "Data\\Environments\\01_Track\\track.vex".into(),
        team: String::new(),
        teams: Vec::new(),
        class: "VENOM".into(),
        mode: "single_race".into(),
        difficulty: "elite".into(),
        scheme: "veteran".into(),
        seed: 0x5EED,
        people: 2,
        opponents: true,
        weapons: false,
        laps: 0,
        no_barrel_rolls: false,
        assists: Vec::new(),
        zone_target: 0,
        eliminator_rules: String::new(),
        eliminator_score_target: 0,
        eliminator_kill_target: 0,
    }
}

/// The header a recording of this room's race opens with.
fn recording_header(params: &RaceParams) -> oag_replay::Header {
    let mut header = oag_replay::Header::new(
        &params.title,
        &params.track,
        &params.mode,
        &params.class,
        &params.team,
        params.seed,
    );
    header.options = oag_net::race::replay_options(params).expect("the room's options");
    header
}

#[test]
#[ignore = "needs a disc image"]
fn two_bot_clients_race_a_real_circuit_at_100_ms_and_agree_with_the_server() {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let source = image.display().to_string();
    let mut params = params();
    let (race, title) = oag_net::race::load(&params, &source).expect("loads");
    params.title = title.to_string();
    let mut host = Host::new(race, params.clone());
    let clock = oag_net::link::Clock::default();
    // Every race is loaded before any link joins (the host's hello timeout is wall-clock).
    let races: Vec<_> = (0..2)
        .map(|_| oag_net::race::load(&params, &source).expect("loads").0)
        .collect();
    let mut clients: Vec<_> = races
        .into_iter()
        .zip(0..2)
        .map(|(race, n)| {
            let (server_end, client_end) = Loopback::pair();
            host.join(Box::new(server_end));
            let link: Box<dyn Link> = Box::new(Shim::with_clock(
                client_end,
                Conditions {
                    one_way: web_time::Duration::from_millis(50),
                    loss: 0.0,
                    ..Conditions::default()
                },
                clock.clone(),
            ));
            let client = Client::connect(link, &format!("bot {n}"));
            let pilot: Pilot = Box::new(|client, race| client.bot_input(race));
            (client, race, pilot)
        })
        .collect();
    let ticks = 900;
    let totals = drive(
        &mut host,
        &mut clients,
        ticks,
        &Pace::Virtual(clock, std::time::Duration::from_micros(16_667)),
    );
    println!("server, per seat: {:?}", host.take_counts());
    for (n, total) in totals.iter().enumerate() {
        println!("client {n}: {total:?}");
        assert_eq!(total.hash_mismatches, 0, "client {n}");
        assert_eq!(total.hash_matches, ticks, "client {n}");
        assert!(
            total.corrections > 0,
            "client {n}: nothing was ever mispredicted"
        );
    }
    // Both people really raced: their craft left the grid.
    let race = host.race();
    for slot in 0..2 {
        let speed = race.core.sim.world.ships[slot]
            .physics
            .body
            .linear_velocity
            .length();
        assert!(
            speed > 10.0,
            "slot {slot} at {speed} units/s after {ticks} ticks"
        );
    }
}

/// A recording armed on a predicting client describes the run the server confirmed: the
/// predicted ticks (rewound by every correction, and jumped over when the server is ahead) are not
/// written, the confirmed ones are, in order, so the recorder's tick invariant holds under debug
/// assertions and the file re-drives to the server's own hashes.
#[test]
#[ignore = "needs a disc image"]
fn a_predicting_clients_recording_is_the_confirmed_run_and_re_drives() {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let source = image.display().to_string();
    let mut params = params();
    let (race, title) = oag_net::race::load(&params, &source).expect("loads");
    params.title = title.to_string();
    let mut host = Host::new(race, params.clone());
    let clock = oag_net::link::Clock::default();
    // Every race is loaded before any link joins (the host's hello timeout is wall-clock).
    let races: Vec<_> = (0..2)
        .map(|_| oag_net::race::load(&params, &source).expect("loads").0)
        .collect();
    let mut clients: Vec<_> = races
        .into_iter()
        .zip(0..2)
        .map(|(mut race, n)| {
            let (server_end, client_end) = Loopback::pair();
            host.join(Box::new(server_end));
            let link: Box<dyn Link> = Box::new(Shim::with_clock(
                client_end,
                Conditions {
                    one_way: web_time::Duration::from_millis(50),
                    loss: 0.0,
                    ..Conditions::default()
                },
                clock.clone(),
            ));
            let client = Client::connect(link, &format!("bot {n}"));
            race.start_recording(recording_header(&params));
            let pilot: Pilot = Box::new(|client, race| client.bot_input(race));
            (client, race, pilot)
        })
        .collect();
    let ticks = 900;
    let totals = drive(
        &mut host,
        &mut clients,
        ticks,
        &Pace::Virtual(clock, std::time::Duration::from_micros(16_667)),
    );
    for (n, total) in totals.iter().enumerate() {
        assert!(total.corrections > 0, "client {n}: nothing was corrected");
        assert_eq!(total.hash_mismatches, 0, "client {n}");
        let replay = clients[n].1.recorded().expect("the client records");
        assert_eq!(
            replay.ticks(),
            u64::from(total.hash_matches),
            "client {n}: the recording holds the confirmed ticks, no more and no fewer"
        );
        let (mut again, _) = oag_net::race::load(&params, &source).expect("loads");
        let found = oag_replay::Verifier::run(&replay, again.core.sim.state_hash(), |_, inputs| {
            again.tick_sim_only(inputs);
            again.core.sim.state_hash()
        })
        .unwrap_or_else(|why| panic!("client {n}: the recording does not reproduce: {why:?}"));
        assert_eq!(found, replay.ticks(), "client {n}");
        // The viewer's own rebuild (WATCH REPLAY) reaches the tick-zero state the recording
        // opened with: the file carries the room, not only the launch.
        let rebuilt = oag_raceplay::replay::rebuild(&replay.header, &source)
            .unwrap_or_else(|why| panic!("client {n}: the viewer cannot rebuild it: {why:#}"));
        assert_eq!(
            rebuilt.core.sim.state_hash(),
            replay.initial_hash,
            "client {n}: the rebuilt race is not the recorded one"
        );
        // The pose track the client kept is the picture of the confirmed run: re-driving the
        // confirmed inputs through full ticks draws the same craft in the same places, so a
        // hit the prediction missed is where the server had it.
        let mut shown = rebuilt;
        shown.start_recording(replay.header.clone());
        oag_replay::Verifier::run(&replay, shown.core.sim.state_hash(), |_, inputs| {
            shown.tick(inputs);
            shown.core.sim.state_hash()
        })
        .unwrap_or_else(|why| panic!("client {n}: the viewer's re-drive diverges: {why:?}"));
        let again = shown
            .recorded()
            .and_then(|r| r.pose_track)
            .expect("pose track");
        let kept = replay
            .pose_track
            .as_ref()
            .expect("the client kept a pose track");
        assert_eq!(kept.crafts(), again.crafts(), "client {n}");
        assert_eq!(kept.last_tick(), again.last_tick(), "client {n}");
        for slot in 0..kept.crafts() {
            for tick in 0..=kept.last_tick() {
                let (a, b) = (kept.pose(slot, tick as f64), again.pose(slot, tick as f64));
                assert_eq!(a, b, "client {n}: craft {slot} at tick {tick}");
            }
        }
    }
    // The two clients hold the same run over the stretch both confirmed, whatever their
    // predictions did on the way.
    let theirs: Vec<_> = clients
        .iter()
        .map(|(_, race, _)| race.recorded().expect("the client records"))
        .collect();
    let common = theirs.iter().map(|r| r.ticks()).min().unwrap();
    assert!(common > 600, "only {common} ticks in common");
    assert_eq!(
        theirs[0].fingerprint_through(common),
        theirs[1].fingerprint_through(common),
        "the two clients of one race hold different runs"
    );
}

/// A LAN race the way the menus run it, in one process and over real sockets: a hosting game
/// ([`oag_net::lan::Hosted`], its own player on the in-process link), a browser that finds it
/// by discovery, a second player that connects with the hash the answer carries, START, and the
/// race the two of them run: seats in arrival order, the host seat 0, the head count fixed at
/// START, and every confirmed tick's hash agreeing.
#[test]
#[ignore = "needs a disc image"]
fn a_lan_host_is_found_joined_started_and_raced_by_two_over_real_sockets() {
    use oag_net::client::Phase;
    use oag_net::discovery::Browser;
    use oag_net::lan::{Config, Hosted};
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let source = image.display().to_string();
    let mut params = params();
    params.title = "Wipeout Pulse".into();
    params.people = 1;
    // A UDP port of this test's own.
    let discovery_port = {
        let probe = std::net::UdpSocket::bind("127.0.0.1:0").expect("a free port");
        probe.local_addr().expect("bound").port()
    };
    let (hosted, own_link) = Hosted::spawn(Config {
        half: None,
        mount: None,
        source: source.clone(),
        params,
        name: "Ada".into(),
        track_label: "Talon".into(),
        port: 0,
        platform: "PSP".into(),
        build: "test".into(),
        content: 0,
        discovery_port,
        legs: Vec::new(),
        share: None,
    })
    .expect("hosts");
    let mut ada = Client::connect(Box::new(own_link) as Box<dyn Link>, "Ada");

    let mut browser = Browser::on(discovery_port).expect("browser");
    let mut found = None;
    wait("the host to be found", || {
        found = browser.poll().into_iter().next();
        found.is_some()
    });
    let found = found.expect("found");
    assert_eq!(found.advert.name, "Ada");
    assert_eq!(found.advert.title, "Wipeout Pulse");
    assert_eq!(found.advert.track, "Talon");
    assert_eq!(
        found.advert.hash,
        hosted.hash(),
        "the answer carries the pin"
    );
    assert_eq!(found.addr.port(), hosted.port());

    let link = oag_net::wt::connect(&found.addr.to_string(), found.advert.hash).expect("connects");
    let mut bob = Client::connect(Box::new(link) as Box<dyn Link>, "Bob");
    wait("both players in the lobby", || {
        hosted.status().names == ["Ada", "Bob"]
    });
    assert!(
        ada.poll_welcome().expect("no refusal").is_none(),
        "a welcome came before START"
    );
    // Idle past QUIC's 30 s idle timeout: only the keep-alive keeps the joiner connected.
    std::thread::sleep(std::time::Duration::from_secs(35));
    // (A joiner that dropped makes the welcome below fail with the link's close reason.)
    // START while Bob is choosing is not taken, and the room says who it waits for.
    bob.pick(
        oag_net::wire::Pick {
            team: "Assegai",
            ..oag_net::wire::Pick::default()
        },
        false,
    );
    wait("Bob choosing", || {
        assert!(ada.poll_welcome().expect("no refusal").is_none(), "started");
        ada.room()
            .is_some_and(|room| room.members.iter().any(|m| !m.ready))
    });
    hosted.start();
    wait("the refusal", || {
        assert!(ada.poll_welcome().expect("no refusal").is_none(), "started");
        ada.room()
            .is_some_and(|room| room.note == "waiting for: Bob")
    });
    bob.pick(
        oag_net::wire::Pick {
            team: "Assegai",
            ..oag_net::wire::Pick::default()
        },
        true,
    );
    wait("Bob ready", || {
        ada.poll_welcome().expect("no refusal").is_none()
            && ada
                .room()
                .is_some_and(|room| room.members.iter().all(|m| m.ready))
    });
    hosted.start();

    let mut welcomes = Vec::new();
    for client in [&mut ada, &mut bob] {
        let mut welcome = None;
        wait("the welcome", || {
            welcome = client.poll_welcome().expect("welcomed");
            welcome.is_some()
        });
        welcomes.push(welcome.expect("welcome"));
    }
    assert_eq!(welcomes[0].seat, 0, "the host is seat 0");
    assert_eq!(welcomes[1].seat, 1);
    assert_eq!(
        welcomes[0].params.people, 2,
        "the head count was fixed at START"
    );

    let mut races: Vec<_> = (0..2)
        .map(|_| {
            oag_net::race::load(&welcomes[0].params, &source)
                .expect("loads")
                .0
        })
        .collect();
    ada.ready(&mut races[0]).expect("same start state");
    bob.ready(&mut races[1]).expect("same start state");
    wait("the start", || {
        ada.poll();
        bob.poll();
        ada.phase() == &Phase::Racing && bob.phase() == &Phase::Racing
    });
    let (mut matches, mut mismatches) = (0, 0);
    for _ in 0..180 {
        for (client, race) in [&mut ada, &mut bob].into_iter().zip(&mut races) {
            let own = client.bot_input(race);
            client.step(race, &own);
            let stats = client.take_stats();
            matches += stats.hash_matches;
            mismatches += stats.hash_mismatches;
        }
        std::thread::sleep(std::time::Duration::from_micros(16_667));
    }
    assert_eq!(mismatches, 0);
    assert!(matches > 200, "{matches} confirmed ticks agreed");
}

/// Ada's LAN room for a race of `source`, and her own link into it, not yet used.
fn lan_room(source: &str) -> (oag_net::lan::Hosted, impl Link + 'static) {
    use oag_net::lan::{Config, Hosted};
    let mut params = params();
    params.title = "Wipeout Pulse".into();
    params.people = 1;
    let (hosted, own_link) = Hosted::spawn(Config {
        half: None,
        mount: None,
        source: source.into(),
        params,
        name: "Ada".into(),
        track_label: "Talon".into(),
        port: 0,
        platform: "PSP".into(),
        build: "test".into(),
        content: 0,
        discovery_port: 0,
        legs: Vec::new(),
        share: None,
    })
    .expect("hosts");
    (hosted, own_link)
}

/// Ada hosts a LAN race of `source` and Bob joins it from another machine; START is pressed.
fn lan_race_loading(source: &str) -> (oag_net::lan::Hosted, Client, Client) {
    let (hosted, own_link) = lan_room(source);
    let ada = Client::connect(Box::new(own_link) as Box<dyn Link>, "Ada");
    let to = format!("127.0.0.1:{}", hosted.port());
    let link = oag_net::wt::connect(&to, hosted.hash()).expect("connects");
    let bob = Client::connect(Box::new(link) as Box<dyn Link>, "Bob");
    wait("both players in the lobby", || {
        hosted.status().names == ["Ada", "Bob"]
    });
    hosted.start();
    (hosted, ada, bob)
}

#[test]
fn a_joiner_is_told_that_the_lan_host_could_not_load_the_race() {
    let (_hosted, _ada, mut bob) = lan_race_loading("no such image");
    let mut said = String::new();
    wait("a word", || match bob.poll_welcome() {
        Ok(_) => false,
        Err(e) => {
            said = e.to_string();
            true
        }
    });
    assert!(said.contains("the host could not load the race"), "{said}");
}

/// Everyone is told that START was taken, so no screen offers a change the race will not have.
#[test]
fn a_started_lan_room_says_it_is_no_longer_open() {
    use oag_net::wire::online::Phase;
    let (_hosted, _ada, mut bob) = lan_race_loading("no such image");
    wait("the end", || bob.poll_welcome().is_err());
    assert_eq!(bob.room().map(|room| room.phase), Some(Phase::Racing));
}

/// A pick sent while the host loads changes nothing: the race has the picks the room showed at
/// START, and the start still happens.
#[test]
#[ignore = "needs a disc image"]
fn a_pick_sent_while_a_lan_race_starts_changes_no_race() {
    use oag_net::wire::Pick;
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let source = image.display().to_string();
    let (hosted, own_link) = lan_room(&source);
    let mut ada = Client::connect(Box::new(own_link) as Box<dyn Link>, "Ada");
    let to = format!("127.0.0.1:{}", hosted.port());
    let link = oag_net::wt::connect(&to, hosted.hash()).expect("connects");
    let mut bob = Client::connect(Box::new(link) as Box<dyn Link>, "Bob");
    let pick = |client: &mut Client, team| {
        let pick = Pick {
            team,
            ..Pick::default()
        };
        client.pick(pick, true);
    };
    wait("both players in the lobby", || {
        hosted.status().names == ["Ada", "Bob"]
    });
    pick(&mut ada, "Assegai");
    pick(&mut bob, "Qirex");
    let teams = |client: &Client| {
        client.room().map_or_else(Vec::new, |room| {
            room.members.iter().map(|m| m.team.clone()).collect()
        })
    };
    wait("both picks shown to both", || {
        ada.poll_welcome().expect("no refusal").is_none()
            && bob.poll_welcome().expect("no refusal").is_none()
            && teams(&ada) == ["Assegai", "Qirex"]
            && teams(&bob) == ["Assegai", "Qirex"]
    });
    hosted.start();
    wait("the load", || {
        hosted.status().phase != oag_net::lan::Phase::Lobby
    });
    pick(&mut ada, "Feisar");
    pick(&mut bob, "Feisar");
    let mut races = Vec::new();
    for client in [&mut ada, &mut bob] {
        let mut welcome = None;
        wait("the welcome", || {
            welcome = client.poll_welcome().expect("welcomed");
            welcome.is_some()
        });
        let params = welcome.expect("welcome").params;
        assert_eq!(params.teams, ["Assegai", "Qirex"]);
        assert_eq!(teams(client), ["Assegai", "Qirex"]);
        races.push(oag_net::race::load(&params, &source).expect("loads").0);
    }
    ada.ready(&mut races[0]).expect("same start state");
    bob.ready(&mut races[1]).expect("same start state");
    wait("the start", || {
        ada.poll();
        bob.poll();
        [&ada, &bob]
            .iter()
            .all(|c| c.phase() == &oag_net::client::Phase::Racing)
    });
}

/// START pressed before the host's own hello has arrived waits for it: the race is loaded with
/// the host in it, who is not turned away as a latecomer.
#[test]
fn a_start_in_an_empty_lan_room_waits_for_the_host() {
    let (hosted, own_link) = lan_room("no such image");
    hosted.start();
    std::thread::sleep(std::time::Duration::from_millis(200));
    let mut ada = Client::connect(Box::new(own_link) as Box<dyn Link>, "Ada");
    let mut said = String::new();
    wait("a word", || match ada.poll_welcome() {
        Ok(_) => false,
        Err(e) => {
            said = e.to_string();
            true
        }
    });
    assert!(said.contains("the host could not load the race"), "{said}");
}

#[test]
#[ignore = "needs a disc image"]
fn a_joiner_is_told_that_the_lan_host_left_while_the_race_loaded() {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let (hosted, _ada, mut bob) = lan_race_loading(&image.display().to_string());
    wait("the welcome", || {
        bob.poll_welcome().expect("welcomed").is_some()
    });
    drop(hosted);
    wait("a word", || {
        bob.poll();
        !matches!(bob.phase(), oag_net::client::Phase::Loading)
    });
    assert_eq!(
        bob.phase(),
        &oag_net::client::Phase::Over(oag_net::ended::HOST_STOPPED.into())
    );
}

/// A private copy of `oag-server` for the test `tag`: the lobby execs its own `current_exe()`
/// again for each race, so the shared `target/<profile>/oag-server` must not be the file run
/// (`oag_testdata::exec`).
pub(crate) fn server_copy(tag: &str) -> oag_testdata::scratch::TempDir {
    let dest = oag_testdata::scratch::dir(&format!("net-ground-truth-{tag}"));
    let binary = std::path::Path::new(env!("CARGO_BIN_EXE_oag-server"));
    oag_testdata::exec::private_copy(
        &oag_testdata::scratch::cache("binary-copies"),
        binary,
        &dest,
        || {},
    );
    dest.child(binary.file_name().expect("a binary has a name"))
}

/// The first of two free UDP ports in a row on this host's loopback.
fn two_free_ports() -> u16 {
    loop {
        let first = std::net::UdpSocket::bind((localhost(), 0)).expect("a free port");
        let port = first.local_addr().expect("bound").port();
        if port < u16::MAX && std::net::UdpSocket::bind((localhost(), port + 1)).is_ok() {
            return port;
        }
    }
}

/// Connects the two seats of `handoffs` (in the wrong order: the token decides the seat),
/// loads the race and flies it, to the finish line or, without `to_the_end`, until both
/// have confirmed a few hundred ticks. No confirmed tick may disagree. The finished race's
/// board, which both clients got from the server and agree on.
pub(crate) fn race_room(
    handoffs: &[oag_net::online::client::Handoff],
    names: [&str; 2],
    source: &str,
    lobby_hash: [u8; 32],
    to_the_end: bool,
) -> Option<oag_net::wire::board::Board> {
    use oag_net::client::Phase;

    let mut racers: Vec<(Client, Option<Box<oag_raceplay::Race>>, usize)> = [1usize, 0]
        .iter()
        .map(|&who| {
            let h = &handoffs[who];
            assert_ne!(h.cert_hash, lobby_hash, "the race child's own certificate");
            let link = oag_net::wt::connect(&format!("localhost:{}", h.port), h.cert_hash)
                .expect("connects to the race child");
            (
                Client::connect_seat(Box::new(link), &h.name, "", &h.token),
                None,
                who,
            )
        })
        .collect();
    let (mut matches, mut mismatches) = (0, 0);
    let started = std::time::Instant::now();
    loop {
        let done = if to_the_end {
            racers
                .iter()
                .all(|(c, _, _)| matches!(c.phase(), Phase::Over(_)))
        } else {
            matches > 400
        };
        if done {
            break;
        }
        assert!(started.elapsed().as_secs() < 240, "the race stalled");
        for (client, race, who) in &mut racers {
            if race.is_none() {
                if let Some(welcome) = client.poll_welcome().expect("welcomed") {
                    assert_eq!(welcome.seat, *who, "the token seats the person");
                    let mut loaded = oag_net::race::load(&welcome.params, source)
                        .expect("loads")
                        .0;
                    client.ready(&mut loaded).expect("the same start state");
                    *race = Some(loaded);
                }
                continue;
            }
            let race = race.as_mut().expect("loaded");
            client.poll();
            if client.phase() == &Phase::Racing {
                let own = client.bot_input(race);
                client.step(race, &own);
                let stats = client.take_stats();
                matches += stats.hash_matches;
                mismatches += stats.hash_mismatches;
                std::thread::sleep(std::time::Duration::from_micros(8_000));
            }
        }
    }
    assert_eq!(mismatches, 0, "{names:?}");
    if !to_the_end {
        return None;
    }
    assert!(matches > 2_000, "{matches} confirmed ticks agreed");
    // The game steps a client every frame, over or not: the end state settles then.
    for (client, race, _) in &mut racers {
        let race = race.as_mut().expect("loaded");
        for _ in 0..3 {
            client.step(race, &oag_gameplay::InputSnapshot::EMPTY);
        }
    }
    for (client, race, who) in &racers {
        let race = race.as_ref().expect("loaded");
        assert_eq!(
            client.phase(),
            &Phase::Over("every person has finished".into()),
            "person {who} was told the race ran to the finish line, not to a limit"
        );
        assert!(
            race.core.sim.finished(),
            "person {who}'s own state has every person finished"
        );
        let board = race.core.results().expect("a finished race has a board");
        assert_eq!(board.laps_target, Some(1));
        assert!(
            board
                .rows
                .iter()
                .filter(|row| row.player)
                .all(|row| row.finished()),
            "both people are on the board as finishers"
        );
    }
    // The server's own board came in `End`: it is the same race as each client's own
    // (names are the server's alone), names both people, and is what the room holds.
    let mut boards = Vec::new();
    for (client, race, who) in &racers {
        let race = race.as_ref().expect("loaded");
        let theirs = client
            .final_board()
            .unwrap_or_else(|| panic!("person {who}: End carried no board"));
        assert!(
            oag_net::race::final_board(race, &[]).same_race_as(theirs),
            "person {who}: the server's board is this client's board"
        );
        let mut named: Vec<(u8, String)> = theirs
            .rows
            .iter()
            .filter(|row| !row.name.is_empty())
            .map(|row| (row.slot, row.name.clone()))
            .collect();
        named.sort();
        assert_eq!(
            named,
            [(0, names[0].to_string()), (1, names[1].to_string())]
        );
        boards.push(theirs.clone());
    }
    assert_eq!(boards[0], boards[1], "every person got the one board");
    boards.pop()
}

/// The online lobby the way the maintainer runs it: the real `oag-server lobby` process on
/// localhost with two race slots, and three rooms of two that press START. Two race at once,
/// each on its own `oag-server race` child and port, a real circuit with the hashes agreeing;
/// the third is told it is next and races once a slot frees. Seats are by token, the children
/// exit when everyone finished, and the people are back in their room with the reason. The
/// lobby presents an authority's certificate from files and all join it by name; the files are
/// replaced during a rematch, and the running process serves the new one. A race child keeps its
/// own certificate, pinned by the hash the lobby's link carries.
#[test]
#[ignore = "needs a disc image"]
fn the_lobby_forks_real_races_and_the_clients_reconnect_to_them_and_come_back() {
    use std::io::BufRead;
    use std::process::{Command, Stdio};

    use oag_net::online::client::LobbyClient;
    use oag_net::wire::online::{Phase as RoomPhase, RoomSettings};
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let source = image.display().to_string();
    let server = server_copy("lobby");
    let authority = Authority::new();
    let pki = oag_testdata::scratch::dir("net-ground-truth-pki");
    let files = authority.issue(pki.path(), "localhost");
    // A key every user can read, which the lobby is to warn about and never quote.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&files.key, std::fs::Permissions::from_mode(0o644))
            .expect("chmod");
    }
    let mut keys = vec![std::fs::read_to_string(&files.key).expect("the key")];
    let trust = oag_net::wt::Trust::with_roots_from(&authority.root_file(pki.path()))
        .expect("the root reads");
    let local = std::net::SocketAddr::new(localhost(), 0).to_string();
    let base = two_free_ports();
    let race_listen = std::net::SocketAddr::new(localhost(), base).to_string();
    let mut lobby = oag_testdata::exec::spawn(
        Command::new(&server)
            .args(["lobby", "--image", &source, "--race-slots", "2"])
            .args(["--listen", &local, "--race-listen", &race_listen])
            .arg("--cert-chain")
            .arg(&files.chain)
            .arg("--cert-key")
            .arg(&files.key)
            .args([
                "--countdown-ms",
                "200",
                "--max-ticks",
                "9000",
                "--seed",
                "1",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )
    .expect("the lobby starts");
    let mut lines = std::io::BufReader::new(lobby.stdout.take().expect("piped")).lines();
    let said = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let log = std::io::BufReader::new(lobby.stderr.take().expect("piped"));
    let hear = said.clone();
    let listening = std::thread::spawn(move || {
        for line in log.lines().map_while(Result::ok) {
            hear.lock().expect("log").push(line);
        }
    });
    let (mut addr, mut hash) = (None, None);
    while addr.is_none() || hash.is_none() {
        let line = lines.next().expect("the lobby is up").expect("a line");
        said.lock().expect("log").push(line.clone());
        if let Some(a) = line.strip_prefix("lobby listening on ") {
            addr = Some(a.to_string());
        } else if let Some(h) = line.strip_prefix("lobby cert-hash ") {
            hash = Some(oag_net::wt::parse_hash(h).expect("hash"));
        }
    }
    let (addr, hash): (std::net::SocketAddr, _) = (
        addr.expect("addr").parse().expect("an address"),
        hash.expect("hash"),
    );
    let by_name = format!("localhost:{}", addr.port());
    let join = || oag_net::wt::connect_trusting(&by_name, &trust);
    // Keep draining the lobby's output so its pipe never fills.
    let hear = said.clone();
    let printing = std::thread::spawn(move || {
        for line in lines.map_while(Result::ok) {
            hear.lock().expect("log").push(line);
        }
    });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let opened = oag_source::title::open_source(&source, Vec::new(), Vec::new())
            .expect("the image opens");
        let titles = [oag_net::wire::online::Edition {
            flies: Vec::new(),
            family: String::new(),
            mods: Vec::new(),
            installed: Vec::new(),
            runs_code: Vec::new(),
            title: opened.title.name.to_string(),
            platform: opened.archives.layout.platform.to_string(),
            content: oag_net::discovery::NO_MODS,
            build: oag_net::BUILD_VERSION.to_string(),
        }];
        let mut people: Vec<LobbyClient> = ["Ada", "Bob", "Cy", "Dee", "Eve", "Fay"]
            .iter()
            .map(|name| {
                let link = join().expect("connects to the lobby");
                assert_eq!(link.peer_cert_hash(), Some(hash), "the files' certificate");
                LobbyClient::connect(Box::new(link) as Box<dyn Link>, name, &titles, "")
            })
            .collect();
        let pump = |people: &mut Vec<LobbyClient>, done: &dyn Fn(&[LobbyClient]) -> bool| {
            let started = std::time::Instant::now();
            while !done(people) {
                assert!(started.elapsed().as_secs() < 240, "the lobby stalled");
                for person in people.iter_mut() {
                    let _ = person.poll();
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        };
        pump(&mut people, &|p| p.iter().all(LobbyClient::welcomed));
        // Three rooms, each owned by its first person, start one after the other.
        for owner in [0, 2, 4] {
            people[owner].create(RoomSettings {
                legs: Vec::new(),
                title: "Wipeout Pulse".into(),
                track: params().track,
                class: "VENOM".into(),
                mode: "single_race".into(),
                max_players: 2,
                opponents: true,
                laps: 1,
                no_barrel_rolls: false,
                pilot_assist: false,
                weapons: false,
                zone_target: 0,
                eliminator_rules: String::new(),
                eliminator_score_target: 0,
                eliminator_kill_target: 0,
            });
            pump(&mut people, &|p| p[owner].room.is_some());
            let room = people[owner].room.as_ref().expect("room").id;
            people[owner + 1].join(room);
            pump(&mut people, &|p| p[owner + 1].room.is_some());
            people[owner].ready("Feisar", true, oag_physics::pilot_assist::Level::Off);
            people[owner + 1].ready("Qirex", true, oag_physics::pilot_assist::Level::Off);
            pump(&mut people, &|p| {
                p[owner]
                    .room
                    .as_ref()
                    .is_some_and(|r| r.members.iter().all(|m| m.ready))
            });
            people[owner].start();
            pump(&mut people, &|p| {
                p[owner]
                    .room
                    .as_ref()
                    .is_some_and(|r| r.phase != RoomPhase::Open)
            });
        }
        pump(&mut people, &|p| {
            p[..4].iter().all(LobbyClient::has_handoff)
        });
        assert_eq!(
            people[4].room.as_ref().expect("room").phase,
            RoomPhase::Queued { position: 1 },
            "both slots are taken"
        );
        let handoffs: Vec<_> = people[..4]
            .iter_mut()
            .map(|p| p.take_handoff().expect("handoff"))
            .collect();
        assert_eq!(handoffs[0].port, handoffs[1].port);
        assert_eq!(handoffs[2].port, handoffs[3].port);
        let mut ports = [handoffs[0].port, handoffs[2].port];
        ports.sort_unstable();
        assert_eq!(
            ports,
            [base, base + 1],
            "a port a slot, counted from the base"
        );
        // Both races fly at the same time, one thread a room.
        let mut boards = std::thread::scope(|scope| {
            let rooms: Vec<_> = [
                (&handoffs[..2], ["Ada", "Bob"]),
                (&handoffs[2..], ["Cy", "Dee"]),
            ]
            .into_iter()
            .map(|(seats, names)| {
                let source = &source;
                scope.spawn(move || race_room(seats, names, source, hash, true))
            })
            .collect();
            while !rooms.iter().all(std::thread::ScopedJoinHandle::is_finished) {
                for person in &mut people {
                    let _ = person.poll();
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            rooms
                .into_iter()
                .map(|room| {
                    room.join()
                        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
                        .expect("a finished race has a board")
                })
                .collect::<Vec<_>>()
        });
        // The first two rooms are open again with the reason and their board.
        pump(&mut people, &|p| {
            p[..4].iter().all(|c| {
                c.room.as_ref().is_some_and(|r| {
                    r.phase == RoomPhase::Open && r.note.contains("every person has finished")
                })
            })
        });
        let cy = boards.pop().expect("two boards");
        let ada = boards.pop().expect("two boards");
        for (person, board) in people[..4].iter().zip([&ada, &ada, &cy, &cy]) {
            let room = person.room.as_ref().expect("room");
            assert_eq!(
                &room.board, board,
                "the room screen shows its own race's board"
            );
        }
        // The room that waited has a slot now, and races.
        pump(&mut people, &|p| {
            p[4..].iter().all(LobbyClient::has_handoff)
        });
        let waited: Vec<_> = people[4..]
            .iter_mut()
            .map(|p| p.take_handoff().expect("handoff"))
            .collect();
        assert!(ports.contains(&waited[0].port), "a freed slot's port");
        race_room(&waited, ["Eve", "Fay"], &source, hash, false);
        // A rematch from both: a second race starts under the same settings, without leaving.
        let settings = people[0].room.as_ref().expect("room").settings.clone();
        people[0].rematch();
        people[1].rematch();
        pump(&mut people, &|p| {
            p[..2].iter().all(LobbyClient::has_handoff)
        });
        for person in &people[..2] {
            assert_eq!(person.room.as_ref().expect("room").settings, settings);
        }
        // A renewal while that race runs: the same process serves the new certificate, and the
        // two people's links stay up.
        authority.issue(pki.path(), "localhost");
        keys.push(std::fs::read_to_string(&files.key).expect("the new key"));
        let started = std::time::Instant::now();
        while join().expect("still served").peer_cert_hash() == Some(hash) {
            assert!(
                started.elapsed().as_secs() < 30,
                "the old certificate stayed"
            );
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        for person in &mut people {
            person.poll().expect("the link outlives the renewal");
        }
    }));
    let _ = lobby.kill();
    let _ = lobby.wait();
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
    listening.join().expect("the log is read");
    printing.join().expect("the output is read");
    let said = said.lock().expect("log").join("\n");
    assert!(said.contains("is readable by every user"), "{said}");
    for body in keys
        .iter()
        .flat_map(|key| key.lines())
        .filter(|line| !line.starts_with("-----"))
    {
        assert!(!said.contains(body), "the lobby printed its key");
    }
}

/// A race child whose lobby is gone stops: the lobby holds the child's standard input open, so
/// when the lobby dies (SIGKILL included) the pipe closes and the child exits instead of holding
/// the race port for its whole join timeout.
#[test]
#[ignore = "needs a disc image"]
fn a_race_child_stops_when_its_lobby_is_gone() {
    use std::io::{BufRead, Write};
    use std::process::{Command, Stdio};

    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let job = oag_net::wire::online::RaceJob {
        params: RaceParams {
            title: "Wipeout Pulse".into(),
            ..params()
        },
        seats: vec![("Ada".into(), "tok".into())],
        keys: Vec::new(),
    };
    let server = server_copy("race-child");
    let mut child = oag_testdata::exec::spawn(
        Command::new(&server)
            .args(["race", "--image", &image.display().to_string()])
            .args(["--listen", "127.0.0.1:0", "--join-timeout", "600"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped()),
    )
    .expect("the child starts");
    let mut stdin = child.stdin.take().expect("piped");
    writeln!(stdin, "{}", job.to_line()).expect("the job is sent");
    let mut lines = std::io::BufReader::new(child.stdout.take().expect("piped")).lines();
    while !lines
        .next()
        .expect("the child is up")
        .expect("a line")
        .starts_with("cert-hash ")
    {}
    assert!(
        child.try_wait().expect("polls").is_none(),
        "the child waits for its people while the lobby is there"
    );
    drop(stdin);
    wait("the child to notice the lobby is gone", || {
        child.try_wait().expect("polls").is_some()
    });
    let status = child.wait().expect("exited");
    assert_eq!(
        status.code(),
        Some(2),
        "it stops with a reason, not a crash"
    );
}

/// A retired person's craft is flown by the AI driver, not left to coast: a person who sends no
/// input never launches (speed 0), and the same craft retired 300 ticks in drives off round the
/// circuit.
#[test]
#[ignore = "needs a disc image"]
fn a_retired_person_s_craft_is_flown_by_the_ai() {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let source = image.display().to_string();
    let none = oag_gameplay::PlayerInputs::none();
    let flown = |retire: bool| {
        let (mut race, _) = oag_net::race::load(&params(), &source).expect("loads");
        for tick in 0..900 {
            if retire && tick == 300 {
                oag_net::race::retire(&mut race, 0b10);
            }
            race.tick_sim_only(&none);
        }
        let ship = &race.core.sim.world.ships[1].physics.body;
        (ship.linear_velocity.length(), ship.position)
    };
    let (idle_speed, idle_at) = flown(false);
    let (speed, at) = flown(true);
    eprintln!(
        "idle {idle_speed:.1}, retired {speed:.1}, apart {:.0}",
        (at - idle_at).length()
    );
    assert!(
        idle_speed < 1.0,
        "a person who sends nothing does not launch: {idle_speed}"
    );
    assert!(speed > 50.0, "the retired craft is flying at {speed}");
    assert!(
        (at - idle_at).length() > 300.0,
        "and has left the grid behind"
    );
}

/// A race of this room's, with a Turbo in each person's pickup slot.
fn holding_turbo(params: &RaceParams, source: &str) -> Box<oag_raceplay::Race> {
    let (mut race, _) = oag_net::race::load(params, source).expect("loads");
    for ship in race
        .core
        .sim
        .world
        .ships
        .iter_mut()
        .take(usize::from(params.people))
    {
        ship.pickup.weapon = Some(oag_tables::weapons::Weapon::Turbo);
    }
    race
}

/// A person whose link closes at tick 600 and returns at tick 900 flies their craft again on a
/// real circuit: the seat is away on both ends in between with the pickup it held still held, the
/// hand-back shows as an Autopilot countdown over that pickup, then the pickup is usable again,
/// both ends agree on every hash, and the returning client's recording of the confirmed run
/// (the drop and the return in it as events) re-drives to the server's hashes.
#[test]
#[ignore = "needs a disc image"]
fn a_dropped_link_returns_to_its_craft_and_its_pickup() {
    use oag_gameplay::Controller;
    use oag_tables::weapons::Weapon;
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let source = image.display().to_string();
    let mut params = params();
    params.weapons = true;
    let mut host = Host::new(holding_turbo(&params, &source), params.clone());
    let (mut clients, tokens) = tokened(&mut host, 2, &mut || holding_turbo(&params, &source));
    clients[1].1.start_recording(recording_header(&params));
    for client in &mut clients {
        // The bot's flying without its trigger: it fires what it holds, and this test holds it.
        client.2 = Box::new(|client, race| {
            use oag_gameplay::input::Button;
            let mut own = client.bot_input(race);
            let mut buttons = oag_gameplay::input::Input::new();
            buttons.begin_frame(if own.buttons.is_held(Button::Cross) {
                Button::Cross.bit()
            } else {
                0
            });
            own.buttons = buttons;
            own
        });
    }
    let mut handed_back_at = None;
    let mut countdown_seen = false;
    let mut away_speed = 0.0_f32;
    let (mismatches, matches) =
        drop_and_return(&mut host, &mut clients, &tokens, (600, 900, 1500), |host| {
            let at = host.tick_number();
            let race = host.race();
            let ship = &race.core.sim.world.ships[1];
            if (700..900).contains(&at) {
                assert_eq!(
                    race.core.sim.world.controllers[1],
                    Controller::Away,
                    "tick {at}"
                );
                assert_eq!(ship.pickup.weapon, Some(Weapon::Turbo), "tick {at}");
                away_speed = away_speed.max(ship.physics.body.linear_velocity.length());
            }
            if at % 100 == 0 && at >= 500 {
                eprintln!(
                    "tick {at} seat 1 speed {:.1} {:?}",
                    ship.physics.body.linear_velocity.length(),
                    race.core.sim.world.controllers[1]
                );
            }
            if handed_back_at.is_none() && at > 900 && ship.handback {
                handed_back_at = Some(at);
            }
            if let Some(from) = handed_back_at {
                let shown = race.readout_for(1);
                if at < from + 140 {
                    countdown_seen |= shown.pickup == Some(Weapon::Autopilot)
                        && format!("{:?}", shown.sub_weapon).starts_with("Some(Autopilot(");
                    assert_eq!(ship.pickup.weapon, Some(Weapon::Turbo), "tick {at}");
                } else if at > from + 160 {
                    assert_eq!(shown.pickup, Some(Weapon::Turbo), "tick {at}");
                    assert_eq!(shown.sub_weapon, None, "tick {at}");
                    assert!(!ship.handback && ship.autopilot_timer == 0.0, "tick {at}");
                    assert_eq!(race.core.sim.world.controllers[1], Controller::Remote);
                }
            }
        });
    assert_eq!(mismatches, [0, 0]);
    assert!(matches[0] > 1400 && matches[1] > 1000, "{matches:?}");
    assert!(handed_back_at.is_some(), "the seat was never handed back");
    assert!(countdown_seen, "the HUD never showed the countdown");
    eprintln!("away top speed {away_speed:.1}, handed back at {handed_back_at:?}");

    // The pickup is usable again: the returned person fires it.
    let (_, race, _) = &mut clients[1];
    let mut square = oag_gameplay::input::Input::new();
    square.begin_frame(oag_gameplay::input::Button::Square.bit());
    let mut inputs = oag_gameplay::PlayerInputs::none();
    inputs.set(
        1,
        oag_gameplay::InputSnapshot {
            buttons: square,
            ..oag_gameplay::InputSnapshot::default()
        },
    );
    race.tick_sim_only(&inputs);
    assert_eq!(
        race.core.sim.world.ships[1].pickup.weapon, None,
        "the Turbo was fired"
    );
    assert!(race.core.sim.world.ships[1].physics.turbo_timer > 0.0);

    // The recording re-drives, drop and return included.
    let replay = clients[1].1.recorded().expect("the client records");
    let events: Vec<_> = replay
        .events
        .iter()
        .filter(|event| event.kind == oag_replay::Kind::Presence.code())
        .map(|event| (event.tick, event.value))
        .collect();
    assert_eq!(events.len(), 2, "{events:?}");
    assert_eq!(events[0], (600, 0));
    assert_eq!(events[1].1, 1);
    let mut again = holding_turbo(&params, &source);
    let found = oag_replay::Verifier::run(&replay, again.core.sim.state_hash(), |due, inputs| {
        for event in due {
            again.core.sim.apply_event(event).expect("applies");
        }
        again.tick_sim_only(inputs);
        again.core.sim.state_hash()
    })
    .unwrap_or_else(|why| panic!("the recording across a drop does not reproduce: {why:?}"));
    assert_eq!(found, replay.ticks());
}

/// A dropped person's craft must lose time to the opponent driver that flies the seat, never
/// gain: the same craft handed to the plain opponent driver at tick 300 covers more of the
/// racing line in the next 1,500 ticks, and what it held is still held at the end.
#[test]
#[ignore = "needs a disc image"]
fn an_away_craft_loses_time_against_the_opponent_driver() {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let source = image.display().to_string();
    let params = params();
    let none = oag_gameplay::PlayerInputs::none();
    let flown = |away: bool| {
        let mut race = holding_turbo(&params, &source);
        for tick in 0..1800 {
            if tick == 300 {
                race.set_away(1);
                if !away {
                    race.core.sim.world.controllers[1] = oag_gameplay::Controller::Ai;
                }
            }
            race.tick_sim_only(&none);
        }
        let ship = &race.core.sim.world.ships[1];
        (ship.driver.index, ship.pickup.weapon)
    };
    let (opponent, _) = flown(false);
    let (away, held) = flown(true);
    eprintln!("racing-line index after 1,500 ticks: opponent driver {opponent}, away {away}");
    assert!(
        away < opponent,
        "the away craft is no faster than an opponent: {away} against {opponent}"
    );
    assert!(away > 0, "and it is flying: {away}");
    assert_eq!(
        held,
        Some(oag_tables::weapons::Weapon::Turbo),
        "the away craft kept its pickup"
    );
}

/// Polls `done` until it holds, failing after three minutes (a load on a busy machine).
fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let started = std::time::Instant::now();
    while !done() {
        assert!(
            started.elapsed() < std::time::Duration::from_secs(180),
            "timed out waiting for {what}"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// The lobby's cost to judge a five-minute player-hosted race (18,000 ticks of two people on
/// Pulse's circuit 01): the load, the re-simulation, the proof's bytes and the memory, printed
/// for `docs/networking/server-roadmap.md` ("Anti-cheat: what it costs"). A sweep: it asserts
/// only that an honest race is dismissed.
#[test]
#[ignore = "a sweep: OAG_SWEEP=1, needs a disc image"]
fn sweep_what_judging_a_five_minute_hosted_race_costs_the_lobby() {
    use oag_net::fair::{Chain, Checkpoint, Claim, Proof, Verdict, judge, params_hash};
    use oag_net::wire::{Held, TickRecord};
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let source = image.display().to_string();
    let params = params();
    let rss = || -> u64 {
        std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|s| {
                s.lines()
                    .find(|l| l.starts_with("VmRSS:"))?
                    .split_whitespace()
                    .nth(1)?
                    .parse()
                    .ok()
            })
            .unwrap_or(0)
    };
    const TICKS: u32 = 18_000;
    let (mut race, _) = oag_net::race::load(&params, &source).expect("loads");
    let fingerprint = oag_net::race::fingerprint(&race, &params);
    let mut edges = [oag_gameplay::input::Input::new(); 2];
    let cross = oag_gameplay::input::Button::Cross.bit();
    let records: Vec<TickRecord> = (0..TICKS)
        .map(|tick| {
            let inputs: Vec<Held> = (0..2u32)
                .map(|seat| Held {
                    buttons: cross,
                    stick_x: ((tick / 30 + seat) % 9) as f32 / 8.0 - 0.5,
                    ..Held::default()
                })
                .collect();
            let mut snapshots = oag_gameplay::PlayerInputs::none();
            for (slot, held) in inputs.iter().enumerate() {
                snapshots.set(slot, held.snapshot(&mut edges[slot]));
            }
            oag_net::race::presence(&mut race, 0);
            race.tick_sim_only(&snapshots);
            TickRecord {
                hash: race.core.sim.state_hash(),
                inputs,
                retired: 0,
            }
        })
        .collect();
    drop(race);
    let key = oag_net::online::hostkey::PlayerKey::generate().expect("a key");
    let hash = params_hash(&params);
    let circuit = oag_net::race::load(&params, &source)
        .expect("loads")
        .0
        .core
        .sim
        .circuit_hash();
    let mut chain = Chain::new(&hash, fingerprint, circuit);
    for record in &records {
        chain.push(record);
    }
    let proof = Proof {
        claim: Claim::Desync,
        fingerprint,
        circuit,
        checkpoint: Checkpoint::sign(&key, &hash, &chain),
        records,
    };
    let bytes = proof.encode();
    let before = rss();
    let started = std::time::Instant::now();
    let decoded = Proof::decode(&bytes, 2, TICKS).expect("decodes");
    decoded.check_signed(&hash, &key.public()).expect("signed");
    let checked = started.elapsed();
    let started = std::time::Instant::now();
    let (mut race, _) = oag_net::race::load(&params, &source).expect("loads");
    let loaded = started.elapsed();
    let after_load = rss();
    let started = std::time::Instant::now();
    let verdict = judge(
        &mut race,
        &params,
        &decoded,
        std::time::Instant::now() + std::time::Duration::from_secs(600),
    );
    let judged = started.elapsed();
    println!(
        "judge: {TICKS} ticks, proof {} bytes; decode and chain check {checked:?}; race load \
         {loaded:?}; re-simulation {judged:?}; RSS {} KiB before the load, {} KiB after it, {} \
         KiB after the re-simulation",
        bytes.len(),
        before,
        after_load,
        rss()
    );
    assert!(matches!(verdict, Verdict::Dismissed(_)), "{verdict:?}");
    // What a host pays per input datagram it takes: one Ed25519 verification.
    let inputs = decoded.records[..8]
        .iter()
        .map(|r| r.inputs[1])
        .collect::<Vec<_>>();
    let statement = oag_net::fair::input_statement(&hash, 1, 0, &inputs);
    let datagram = oag_net::wire::Datagram::Inputs {
        seat: 1,
        first: 0,
        inputs,
        signature: Some(key.sign(&statement)),
    };
    let started = std::time::Instant::now();
    for _ in 0..10_000 {
        assert!(oag_net::fair::inputs_signed(
            &datagram,
            &hash,
            1,
            &key.public()
        ));
    }
    println!(
        "verify: {:?} per signed input datagram of {} bytes",
        started.elapsed() / 10_000,
        datagram.encode().len()
    );
}

/// `oag-server` started by hand races its own seed each time, and `--seed` fixes it: the seed
/// is read off the start line the process prints.
#[test]
#[ignore = "needs a disc image"]
fn a_hand_started_server_draws_its_seed_unless_given_one() {
    use std::io::BufRead;
    use std::process::{Command, Stdio};

    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let server = server_copy("seed");
    let seed_of = |extra: &[&str]| -> u64 {
        let mut child = oag_testdata::exec::spawn(
            Command::new(&*server)
                .args(["--image", &image.display().to_string(), "--listen"])
                .arg(std::net::SocketAddr::new(localhost(), 0).to_string())
                .args(extra)
                .stdout(Stdio::piped()),
        )
        .expect("the server starts");
        let mut lines = std::io::BufReader::new(child.stdout.take().expect("piped")).lines();
        let start = lines
            .by_ref()
            .map(|line| line.expect("a line"))
            .find(|line| line.starts_with("racing "))
            .expect("a start line");
        child.kill().expect("the server stops");
        child.wait().expect("the server is reaped");
        let (_, seed) = start
            .rsplit_once("seed ")
            .expect("a seed on the start line");
        seed.parse().expect("a number")
    };
    assert_ne!(seed_of(&[]), seed_of(&[]), "each run draws its own");
    assert_eq!(seed_of(&["--seed", "7"]), 7);
}
