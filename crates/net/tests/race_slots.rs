//! A lobby with two race slots: two rooms race at once on two ports, the third waits, and a
//! slot that frees (a finished, crashed or hung race) goes to it.
//!
//! The port and process claims use a fake race process that says it listens where it was told
//! to (`--listen`), so a port shared between slots shows without binding one. The racing claim
//! flies two synthetic races side by side under a [`ThreadRunner`](oag_net::online::race_proc).

use std::net::SocketAddr;
use std::time::Duration;

use oag_net::link::Link;
use oag_net::online::client::{Handoff, LobbyClient};
use oag_net::online::race_proc::{ChildRunner, Runner, check_race_ports, slot_addr};
use oag_net::online::rooms::Config as RoomsConfig;
use oag_net::online::server::Config;
use oag_net::wire::online::Phase as RoomPhase;

use crate::online::{
    Lab, Racer, child_runner, config, edition, fake_race, fly_once, thread_runner,
};

/// Where the fake races are told to listen; nothing binds it.
const BASE: u16 = 47_100;

fn two_slots(runner: Box<dyn Runner>) -> Lab {
    let base = config();
    Lab::with_config(
        Config {
            rooms: RoomsConfig {
                race_slots: 2,
                ..base.rooms.clone()
            },
            ..base
        },
        runner,
    )
}

/// Three rooms of two, each pressing START in turn: rooms `a`, `b` and `c` by their owners.
fn three_rooms(lab: &mut Lab) -> [(usize, usize); 3] {
    let people: Vec<usize> = ["a1", "a2", "b1", "b2", "c1", "c2"]
        .iter()
        .map(|name| lab.join(name))
        .collect();
    let rooms = [
        (people[0], people[1]),
        (people[2], people[3]),
        (people[4], people[5]),
    ];
    for (owner, guest) in rooms {
        lab.room_starts(owner, guest, ["Feisar", "Qirex"]);
        // START is on the wire: the next room presses once this one has its place.
        lab.until("the start heard", |lab| {
            lab.phase(owner) != Some(RoomPhase::Open)
        });
    }
    rooms
}

fn handoff(lab: &mut Lab, who: usize) -> Handoff {
    lab.until(&format!("the hand-off of person {who}"), |lab| {
        lab.people[who].has_handoff()
    });
    lab.people[who].take_handoff().expect("handed off")
}

/// A fake race that says it listens on its `--listen`, prints health lines until the gate
/// named after its port opens, then shuts the gate and exits with status 3. A port listed in `silent` prints
/// nothing after coming up.
fn echoing_race(dir: &std::path::Path, silent: u16) -> Box<ChildRunner> {
    let gates = dir.join("port");
    let script = fake_race(
        dir,
        "echo_port",
        &format!(
            "while [ \"$1\" != --listen ]; do shift; done\n\
             port=${{2##*:}}\n\
             echo \"listening on $2\"\n\
             echo 'cert-hash 0606060606060606060606060606060606060606060606060606060606060606'\n\
             if [ $port = {silent} ]; then exec sleep 60; fi\n\
             while [ ! -e '{gates}'$port ]; do echo 'health: waiting'; sleep 0.05; done\n\
             rm '{gates}'$port\n\
             exit 3",
            gates = gates.display(),
        ),
    );
    Box::new(ChildRunner {
        listen: SocketAddr::from(([127, 0, 0, 1], BASE)),
        quiet_timeout: Duration::from_secs(2),
        ..*child_runner(script)
    })
}

fn open_gate(dir: &std::path::Path, port: u16) {
    std::fs::write(dir.join(format!("port{port}")), b"").expect("opens the gate");
}

#[test]
fn two_slots_hand_out_two_ports_and_the_third_room_takes_the_one_that_frees() {
    let dir = oag_testdata::scratch::dir("lobby-slots");
    let mut lab = two_slots(echoing_race(&dir, 0));
    let [(a, _), (b, _), (c, c2)] = three_rooms(&mut lab);
    assert_eq!(handoff(&mut lab, a).port, BASE, "the first slot's port");
    let second = handoff(&mut lab, b);
    assert_eq!(second.port, BASE + 1, "the second slot's own port");
    lab.until("room c told it is next", |lab| {
        lab.phase(c) == Some(RoomPhase::Queued { position: 1 })
    });
    assert_eq!(lab.server.racing_rooms().len(), 2);
    assert!(lab.people[c].take_handoff().is_none());

    // b's owner loses its link while both race, and takes the session over: its own race again.
    let token = lab.people[b].token.clone().expect("a session token");
    let link = oag_net::wt::connect(&lab.server.local_addr().to_string(), lab.server.cert_hash())
        .expect("connects to the lobby");
    lab.people[b] =
        LobbyClient::connect(Box::new(link) as Box<dyn Link>, "b1", &[edition()], &token);
    assert_eq!(handoff(&mut lab, b), second);

    // The second slot's race dies: c gets that slot and its port, a races on.
    let a_room = lab.people[a].room.as_ref().expect("room").id;
    let c_room = lab.people[c].room.as_ref().expect("room").id;
    open_gate(&dir, BASE + 1);
    assert_eq!(handoff(&mut lab, c).port, BASE + 1);
    assert_eq!(handoff(&mut lab, c2).port, BASE + 1);
    lab.until("room b back open", |lab| {
        lab.phase(b) == Some(RoomPhase::Open)
    });
    assert_eq!(lab.server.racing_rooms(), [a_room, c_room]);
    open_gate(&dir, BASE);
}

#[test]
fn a_hung_race_in_the_second_slot_is_stopped_and_its_slot_handed_on() {
    let dir = oag_testdata::scratch::dir("lobby-slots-hung");
    let mut lab = two_slots(echoing_race(&dir, BASE + 1));
    let [(a, _), (b, _), (c, _)] = three_rooms(&mut lab);
    handoff(&mut lab, a);
    handoff(&mut lab, b);
    lab.until("room b told its race went quiet", |lab| {
        lab.phase(b) == Some(RoomPhase::Open)
            && lab.people[b]
                .room
                .as_ref()
                .is_some_and(|r| r.note.contains("went quiet"))
    });
    // c comes up on the silent port in turn, so only its hand-off is claimed here.
    assert_eq!(handoff(&mut lab, c).port, BASE + 1);
    assert_eq!(lab.phase(a), Some(RoomPhase::Racing), "a is untouched");
    open_gate(&dir, BASE);
}

#[test]
fn two_rooms_race_side_by_side_with_no_bad_hash_while_the_third_waits() {
    let mut lab = two_slots(thread_runner(180));
    let [(a, a2), (b, b2), (c, c2)] = three_rooms(&mut lab);
    let mut racers = Vec::new();
    for who in [a, a2, b, b2] {
        let handoff = handoff(&mut lab, who);
        racers.push((who, handoff));
    }
    assert_eq!(racers[0].1.port, racers[1].1.port);
    assert_ne!(racers[0].1.port, racers[2].1.port, "two races, two ports");
    let mut racers: Vec<Racer> = racers
        .iter()
        .map(|(who, handoff)| Racer::dial(*who, &lab, handoff))
        .collect();
    assert_eq!(lab.phase(c), Some(RoomPhase::Queued { position: 1 }));
    let mut both_at_once = false;
    let started = std::time::Instant::now();
    while lab.phase(a) != Some(RoomPhase::Open) || lab.phase(b) != Some(RoomPhase::Open) {
        assert!(started.elapsed().as_secs() < 90, "the races never ended");
        fly_once(&mut lab, &mut racers);
        both_at_once |= racers.iter().all(|r| r.matches > 20);
    }
    assert!(
        both_at_once,
        "both races confirmed ticks before either ended"
    );
    for racer in &racers {
        assert_eq!(racer.mismatches, 0, "person {}", racer.who);
        assert!(racer.matches > 50, "{} ticks agreed", racer.matches);
    }
    handoff(&mut lab, c);
    handoff(&mut lab, c2);
}

#[test]
fn a_port_range_past_65535_or_over_the_lobbys_port_is_refused_with_a_sentence() {
    let at = |s: &str| s.parse::<SocketAddr>().expect("an address");
    let check = |listen: &str, race: &str, slots| check_race_ports(at(listen), at(race), slots);
    assert!(check("[::]:60000", "[::]:60001", 8).is_ok());
    assert!(check("[::]:60000", "[::]:0", 8).is_ok(), "any port each");
    assert!(check("[::]:60000", "[::]:65535", 1).is_ok());
    assert!(
        check("127.0.0.1:60001", "127.0.0.2:60001", 1).is_ok(),
        "two addresses"
    );
    let past = check("[::]:60000", "[::]:65535", 2).expect_err("past 65535");
    assert!(past.contains("65535"), "{past}");
    let taken = check("[::]:60002", "[::]:60001", 2).expect_err("the lobby's port");
    assert!(taken.contains("60002"), "{taken}");
    assert!(
        check("127.0.0.1:60001", "[::]:60001", 1).is_err(),
        "any covers one"
    );
    assert!(check("[::]:60000", "[::]:60001", 0).is_err(), "no slot");
    assert_eq!(
        slot_addr(at("[::]:60001"), 2).expect("fits"),
        at("[::]:60003")
    );
    assert_eq!(slot_addr(at("[::]:0"), 2).expect("any"), at("[::]:0"));
}

/// A race that fails to come up `failures` times, then says it listens.
fn late_race(dir: &std::path::Path, failures: usize) -> Box<ChildRunner> {
    let tries = dir.join("tries");
    let script = fake_race(
        dir,
        "late",
        &format!(
            "echo x >> '{tries}'\n\
             if [ $(wc -l < '{tries}') -le {failures} ]; then echo 'error: port in use' >&2; exit 1; fi\n\
             echo 'listening on 127.0.0.1:45690'\n\
             echo 'cert-hash 0707070707070707070707070707070707070707070707070707070707070707'\n\
             while true; do echo 'health: waiting'; sleep 0.05; done",
            tries = tries.display(),
        ),
    );
    child_runner(script)
}

fn tries(dir: &std::path::Path) -> usize {
    std::fs::read_to_string(dir.join("tries"))
        .unwrap_or_default()
        .lines()
        .count()
}

#[test]
fn a_race_that_could_not_come_up_is_tried_again_and_the_room_keeps_its_place() {
    let dir = oag_testdata::scratch::dir("lobby-late");
    let mut lab = two_slots(late_race(&dir, 2));
    let (a, b) = (lab.join("a1"), lab.join("a2"));
    lab.room_starts(a, b, ["Feisar", "Qirex"]);
    handoff(&mut lab, a);
    assert_eq!(tries(&dir), 3);
    assert_eq!(lab.phase(a), Some(RoomPhase::Racing));
}

#[test]
fn a_race_that_never_comes_up_is_tried_three_times_and_then_given_up() {
    let dir = oag_testdata::scratch::dir("lobby-never");
    let mut lab = two_slots(late_race(&dir, usize::MAX >> 1));
    let (a, b) = (lab.join("a1"), lab.join("a2"));
    lab.room_starts(a, b, ["Feisar", "Qirex"]);
    lab.until("the room told why", |lab| {
        lab.phase(a) == Some(RoomPhase::Open)
            && lab.people[a]
                .room
                .as_ref()
                .is_some_and(|r| r.note == oag_net::online::rooms::RACE_FAILED)
    });
    assert_eq!(tries(&dir), 3);
    assert!(lab.server.racing_rooms().is_empty());
}
