//! A mixed room's replays played back, each on its own title's copy
//! (`docs/architecture/adr/0131-a-mixed-races-replay-carries-the-servers-states.md`). Called by
//! `crossplay_ground_truth`'s walk, so no second race is raced for it.

use std::collections::BTreeMap;
use std::time::Instant;

use oag_net::wire::RaceParams;
use oag_raceplay::timeline::{Pass, Timeline};
use oag_raceplay::{Race, RaceSim};
use oag_replay::{Header, Replay, StateTrack, Verifier};

/// The header the menus arm a mixed room's client with, with a hash for every tick.
pub fn header(title: &'static oag_title::Title, params: &RaceParams) -> Header {
    let mut header = Header::new(
        title.name,
        &params.track,
        &params.mode,
        &params.class,
        &params.team,
        params.seed,
    );
    header.options = oag_net::race::replay_options(params).expect("the room's options");
    header.hash_interval = 1;
    header
}

/// One client's finished race, and what the server had.
pub struct Recorded<'a> {
    pub replay: Replay,
    pub source: &'a str,
    pub live: &'a Race,
    pub server: &'a Race,
    /// The server's state by world tick.
    pub states: &'a BTreeMap<u64, Vec<u8>>,
    /// This client runs the host's title, so its copy is the server's.
    pub hosts_title: bool,
}

/// Every recorded tick run from the file on this client's own copy, adopting what it holds:
/// each must come to the hash the live client stored after it.
fn run(replay: &Replay, source: &str) -> (Box<Race>, Result<u64, oag_replay::Desync>) {
    let mut race = Box::new(
        oag_raceplay::replay::rebuild(&replay.header, source).expect("the file rebuilds its race"),
    );
    let mut at = 0;
    let found = Verifier::run(replay, race.core.sim.state_hash(), |events, inputs| {
        for event in events {
            race.core.sim.apply_event(event).expect("a known event");
        }
        let was_finished = race.core.sim.finished();
        race.tick(inputs);
        race.adopt_recorded(replay, at, was_finished)
            .expect("a state this race takes");
        at += 1;
        race.core.sim.state_hash()
    });
    (race, found)
}

/// Each craft's lap and finishing tick.
fn places(sim: &RaceSim) -> Vec<(u32, Option<u64>)> {
    sim.world
        .ships
        .iter()
        .take(usize::from(sim.ship_count()))
        .map(|ship| (ship.standing.lap, ship.standing.finish_tick))
        .collect()
}

pub fn plays_back(recorded: &Recorded<'_>) {
    let Recorded {
        replay,
        source,
        live,
        server,
        states,
        hosts_title,
    } = recorded;
    let ticks = replay.ticks();
    assert_eq!(replay.hashes.len() as u64, ticks, "a hash for every tick");
    assert_eq!(
        Some(ticks),
        states.keys().next_back().copied(),
        "the whole race is in the file"
    );

    let mut file = replay.clone();
    file.header.hash_interval = 1;
    let bytes = file.to_bytes();
    let read = Replay::from_bytes(&bytes).expect("the file reads");
    assert_eq!(&read, replay);
    let mut bare = replay.clone();
    bare.states = StateTrack::default();
    println!(
        "{} client: {ticks} ticks, file {} bytes, {} of them the states of {} ticks ({} inflated)",
        if *hosts_title {
            "host-title"
        } else {
            "other-title"
        },
        bytes.len(),
        bytes.len() - bare.to_bytes().len(),
        read.states.len(),
        read.states.held_bytes()
    );

    let (played, found) = run(&read, source);
    assert_eq!(
        found,
        Ok(ticks),
        "every tick comes to the live client's hash"
    );
    assert_eq!(
        places(&played.core.sim),
        places(&live.core.sim),
        "the finishing order and times"
    );
    assert_eq!(
        oag_net::race::final_board(&played, &[]).rows,
        oag_net::race::final_board(live, &[]).rows,
    );

    if *hosts_title {
        // The server's own copy: an ordinary recording, inputs alone, ends where the server
        // does.
        assert!(read.states.is_empty(), "the host's copy stores no state");
        assert_eq!(
            read.hashes.last(),
            Some(&server.core.sim.state_hash()),
            "the inputs alone end in the server's state"
        );
    } else {
        assert!(
            read.states.len() as u64 > ticks * 9 / 10,
            "the other copy takes the server's state on nearly every tick"
        );
        assert!(
            run(&bare, source).1.is_err(),
            "without the states the inputs play another race"
        );
        let apart = states
            .iter()
            .filter(|&(&tick, _)| read.states.get(tick - 1).is_some())
            .count();
        assert_eq!(
            apart,
            read.states.len(),
            "every state is a tick the server ran"
        );
    }

    let loaded = oag_raceplay::replay::load_recorded(&read.header, source).expect("the file loads");
    let mut timeline = Timeline::open(loaded.setup, loaded.view, loaded.modules, read.clone())
        .expect("the viewer opens it");
    let began = Instant::now();
    assert_eq!(timeline.wait(), Pass::Complete);
    let opened = began.elapsed();
    let mut slowest = std::time::Duration::ZERO;
    for tick in [ticks / 2 + 59, ticks / 4, ticks - 1] {
        let began = Instant::now();
        assert_eq!(timeline.seek(tick), Ok(tick));
        slowest = slowest.max(began.elapsed());
        let sim = &timeline.probe().core.sim;
        assert_eq!(
            sim.state_hash(),
            read.hashes[usize::try_from(tick - 1).expect("fits")],
            "a seek to {tick}"
        );
        if read.states.get(tick - 1).is_some() {
            // Told in this copy's own words: a pad still cooling is sent by where the teller's file
            // has it, and the two titles' files round that differently.
            let mut servers = sim.clone();
            servers
                .adopt_server_state(&states[&tick])
                .expect("a state this race takes");
            assert_eq!(
                sim.server_state(),
                servers.server_state(),
                "the server's state at {tick}"
            );
        }
    }
    println!(
        "opening pass {opened:.2?}, {} keyframes, slowest seek {slowest:.2?}",
        timeline.keyframes()
    );
}
