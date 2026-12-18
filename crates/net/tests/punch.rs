//! A host whose port does not answer, reached through its router by the lobby's introduction
//! (`docs/architecture/adr/0125-a-host-behind-a-router-is-reached-by-udp-hole-punching.md`), over
//! real sockets on localhost: what is listed, who is let in, what a race is dialled with, and
//! what somebody who asks for more than they may is given. That a router is opened by it is
//! shown by `scripts/net-nat-lab.sh`, which has routers.

use std::net::SocketAddr;
use std::thread::JoinHandle;
use std::time::Instant;

use oag_net::client::{Client, Phase};
use oag_net::link::Link;
use oag_net::online::client::{Handoff, LobbyClient};
use oag_net::online::hostkey::PlayerKey;
use oag_net::online::player_host::{Event, PlayerHost};
use oag_net::online::server::{JOIN_BURST, MAX_TRIES, PATH_RESERVE_PER_ADDRESS, SEAT_BURST};
use oag_net::wire::online::{NoWay, PathMessage, Phase as RoomPhase, Refusal};
use oag_net::wt::{Through, Trust, WtLink, connect, connect_through, reach};
use oag_physics::pilot_assist::Level;
use web_time::Duration;

use crate::loopback::headless;
use crate::online::{Lab, Racer, config, fly_once, settings, thread_runner};
use crate::player_host::{alive, player_host};

fn lab() -> Lab {
    let mut lab = Lab::new(thread_runner(60));
    lab.server.close_offered_ports();
    lab
}

fn through(lab: &Lab) -> Through {
    Through {
        addr: lab.addr(),
        trust: Trust::Pinned(lab.server.cert_hash()),
    }
}

/// Offers `host`, asking for a way through the router when the port does not answer.
fn offer(lab: &mut Lab, who: usize, host: &PlayerHost) {
    let token = lab.people[who].token.clone().expect("welcomed");
    let key = PlayerKey::generate().expect("a key");
    let offer = key.offer(&lab.server.cert_hash(), &token, host.port(), host.hash());
    lab.people[who].host_room(settings(), offer, true);
}

fn open_path(lab: &mut Lab, who: usize) -> String {
    let started = Instant::now();
    loop {
        if let Some(ticket) = lab.people[who].take_open_path() {
            return ticket;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "no ticket");
        lab.pump();
    }
}

/// `who` hosts a room on `host`, which the lobby reaches through the router.
fn hosts(lab: &mut Lab, who: usize, host: &mut PlayerHost) -> u32 {
    offer(lab, who, host);
    let ticket = open_path(lab, who);
    host.open_path(through(lab), ticket);
    lab.until("the hosted room", |lab| lab.people[who].room.is_some());
    lab.people[who].room.as_ref().expect("room").id
}

fn joins(lab: &mut Lab, who: usize, room: u32) {
    let way = through(lab);
    lab.people[who].set_through(way);
    lab.people[who].join(room);
    lab.until("the join", |lab| lab.people[who].room.is_some());
}

fn ready(lab: &mut Lab, who: usize) {
    lab.people[who].ready("Feisar", true, Level::Off);
}

fn reads_ready(lab: &Lab, who: usize, name: &str) -> bool {
    lab.people[who]
        .room
        .as_ref()
        .is_some_and(|r| r.members.iter().any(|m| m.name == name && m.ready))
}

/// Pumps the lobby while `work`, which blocks on it, runs on its own thread.
fn while_pumping<T: Send + 'static>(lab: &mut Lab, work: impl FnOnce() -> T + Send + 'static) -> T {
    let thread: JoinHandle<T> = std::thread::spawn(work);
    while !thread.is_finished() {
        lab.pump();
    }
    thread.join().expect("ran")
}

/// What the lobby answers one `ticket` on one link.
fn ask(lab: &mut Lab, link: &mut WtLink, ticket: &str) -> Option<PathMessage> {
    link.send_reliable(
        PathMessage::Open {
            ticket: ticket.into(),
        }
        .encode(),
    );
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(2) {
        lab.pump();
        if let Some(bytes) = link.recv_reliable() {
            return PathMessage::decode(&bytes).ok();
        }
        if link.closed().is_some() {
            break;
        }
    }
    None
}

fn asks_anew(lab: &mut Lab, ticket: &str) -> Option<PathMessage> {
    let mut link = dial_lobby(lab);
    ask(lab, &mut link, ticket)
}

fn dial_lobby(lab: &Lab) -> WtLink {
    connect(&lab.addr(), lab.server.cert_hash()).expect("connects")
}

/// `owner` and `guest` are ready, the race is up on `host`, and both are handed off.
fn race_starts(
    lab: &mut Lab,
    owner: usize,
    guest: usize,
    room: u32,
    host: &mut PlayerHost,
) -> [Handoff; 2] {
    ready(lab, owner);
    ready(lab, guest);
    lab.until("both ready", |lab| {
        let room = lab.people[owner].room.as_ref();
        room.is_some_and(|r| r.members.len() == 2 && r.members.iter().all(|m| m.ready))
    });
    lab.people[owner].start();
    let started = Instant::now();
    let job = loop {
        assert!(started.elapsed() < Duration::from_secs(30), "no launch");
        lab.pump();
        if let Some((_, job)) = lab.people[owner].take_launch() {
            break job;
        }
    };
    host.launch(
        room,
        job,
        std::sync::Arc::new(|params| Ok(headless(params))),
    );
    while !matches!(host.poll(), Some(Event::Up(_))) {
        assert!(started.elapsed() < Duration::from_secs(30), "not up");
        lab.pump();
    }
    lab.people[owner].host_up(room);
    lab.until("the hand-offs", |lab| {
        lab.people[owner].has_handoff() && lab.people[guest].has_handoff()
    });
    [owner, guest].map(|who| lab.people[who].take_handoff().expect("handed off"))
}

fn guest_dials(lab: &mut Lab, handoff: &Handoff) -> anyhow::Result<WtLink> {
    let (way, token, hash) = (through(lab), handoff.token.clone(), handoff.cert_hash);
    while_pumping(lab, move || connect_through(&way, &token, hash))
}

#[test]
fn a_guest_reaches_a_host_behind_its_router_races_it_and_comes_back_from_another_address() {
    let mut lab = lab();
    let (ann, bob) = (lab.join("ann"), lab.join("bob"));
    let mut host = player_host(400);
    let room = hosts(&mut lab, ann, &mut host);
    joins(&mut lab, bob, room);
    let [own, handed] = race_starts(&mut lab, ann, bob, room, &mut host);
    assert!(!own.punched, "the host's player dials their own machine");
    assert!(handed.punched);
    let link = guest_dials(&mut lab, &handed).expect("the way leads to the host");
    let guest = Racer {
        who: bob,
        client: Client::connect_seat(Box::new(link), "bob", "", &handed.token),
        load: std::sync::Arc::new(headless),
        race: None,
        seat: None,
        matches: 0,
        mismatches: 0,
    };
    let mut racers = [Racer::dial(ann, &lab, &own), guest];
    let (mut beat, mut back) = (Instant::now(), false);
    while racers
        .iter()
        .any(|r| !matches!(r.client.phase(), Phase::Over(_)))
    {
        alive(&mut lab, ann, room, &mut beat);
        fly_once(&mut lab, &mut racers);
        if !back && racers[1].client.confirmed_tick() > 60 {
            back = true;
            // A new socket, so a new address, as after the guest's router forgot the old one.
            let link = guest_dials(&mut lab, &handed).expect("the seat's way still leads there");
            assert!(link.closed().is_none());
        }
    }
    assert!(back);
    for racer in &racers {
        assert_eq!(racer.mismatches, 0, "person {}", racer.who);
        assert!(racer.matches >= 200, "{} ticks", racer.matches);
    }
}

#[test]
fn a_host_that_shows_no_way_is_refused_as_before_and_nothing_is_listed() {
    let mut lab = lab();
    let (ann, bob) = (lab.join("ann"), lab.join("bob"));
    let host = player_host(60);
    // Ann says her ticket from a socket on which nobody hosts; Bob never says his.
    for (who, says) in [(ann, true), (bob, false)] {
        offer(&mut lab, who, &host);
        let ticket = open_path(&mut lab, who);
        let mut link = says.then(|| dial_lobby(&lab));
        if let Some(link) = &mut link {
            let answer = ask(&mut lab, link, &ticket);
            assert!(
                matches!(answer, Some(PathMessage::Rehearse { .. })),
                "{answer:?}"
            );
        }
        lab.until("the refusal", |lab| lab.people[who].refused.is_some());
        let (code, text) = lab.people[who].refused.take().expect("refused");
        assert_eq!(code, Refusal::Unreachable);
        assert!(text.contains(&host.port().to_string()), "{text}");
        assert!(lab.people[who].room.is_none());
    }
}

#[test]
fn a_host_that_did_not_ask_for_it_is_refused_at_its_closed_port() {
    let mut lab = lab();
    let ann = lab.join("ann");
    let host = player_host(60);
    crate::player_host::offer_room(&mut lab, ann, &host, &PlayerKey::generate().expect("a key"));
    lab.until("the refusal", |lab| lab.people[ann].refused.is_some());
    assert!(lab.people[ann].take_open_path().is_none());
}

/// Who cannot reach the host is out before the countdown with the reason, the room stays open
/// and the host can race whoever else comes.
#[test]
fn a_guest_who_cannot_reach_the_host_is_told_at_the_join_and_the_room_goes_on() {
    let mut lab = lab();
    let (ann, bob, cy) = (lab.join("ann"), lab.join("bob"), lab.join("cy"));
    let mut host = player_host(60);
    let room = hosts(&mut lab, ann, &mut host);
    // Bob's game has no way to the host at all, which is what a browser's is.
    lab.people[bob].join(room);
    lab.until("the refusal", |lab| lab.people[bob].refused.is_some());
    let (code, _) = lab.people[bob].refused.take().expect("refused");
    assert_eq!(code, Refusal::NoPath);
    assert!(lab.people[bob].room.is_none() && lab.people[bob].left.is_none());
    lab.people[bob].list();
    lab.until("the room is still listed", |lab| {
        lab.people[bob]
            .rooms
            .iter()
            .any(|r| r.id == room && r.joinable)
    });
    joins(&mut lab, cy, room);
    let [_, handed] = race_starts(&mut lab, ann, cy, room, &mut host);
    assert!(handed.punched);
}

/// START waits for a guest whose way is being tried, however ready they say they are.
#[test]
fn no_race_starts_on_a_guest_whose_way_is_not_known() {
    let mut lab = lab();
    let ann = lab.join("ann");
    let mut host = player_host(60);
    let room = hosts(&mut lab, ann, &mut host);
    let mut bob = crate::strangers::Stranger::dial(&lab);
    bob.joins(&mut lab, "bob", room);
    let ticket = bob.trial_ticket(&mut lab);
    bob.ready();
    ready(&mut lab, ann);
    lab.until("ann ready", |lab| reads_ready(lab, ann, "ann"));
    for _ in 0..50 {
        lab.pump();
    }
    assert!(!reads_ready(&lab, ann, "bob"));
    lab.people[ann].start();
    lab.until("the wait", |lab| lab.people[ann].refused.is_some());
    let (code, text) = lab.people[ann].refused.take().expect("refused");
    assert_eq!((code, text.contains("bob")), (Refusal::NotReady, true));
    assert_eq!(lab.phase(ann), Some(RoomPhase::Open));
    // The way is found, and what Bob said before counts.
    let way = through(&lab);
    let said = ticket.clone();
    while_pumping(&mut lab, move || reach(&way, &said)).expect("reached");
    bob.tried(&ticket, true);
    lab.until("bob ready", |lab| reads_ready(lab, ann, "bob"));
}

/// The new messages from a client that says what it likes: none gets it an address, and each is
/// answered or ignored with the room as it was.
#[test]
fn a_stranger_gets_no_address_out_of_turn() {
    let mut lab = lab();
    let ann = lab.join("ann");
    let mut host = player_host(60);
    let room = hosts(&mut lab, ann, &mut host);
    let no = Some(PathMessage::No(NoWay::Ticket));
    for ticket in ["", "host", "0000000000000000", &"x".repeat(60_000)] {
        assert_eq!(asks_anew(&mut lab, ticket), no, "{} long", ticket.len());
    }
    let mut eve = crate::strangers::Stranger::dial(&lab);
    eve.hello(&mut lab, "eve");
    // Before any join, and again with a ticket nobody gave.
    eve.tried("", true);
    eve.tried("x", false);
    eve.lists(&mut lab);
    assert!(
        !format!("{:?}", eve.heard).contains(&host.port().to_string()),
        "the list names no address: {:?}",
        eve.heard
    );
    // A claim to have reached the host without having asked the way.
    eve.join(room);
    let ticket = eve.trial_ticket(&mut lab);
    eve.tried("another", true);
    eve.tried(&ticket, true);
    eve.until_refused(&mut lab, Refusal::NoPath);
    assert_eq!(asks_anew(&mut lab, &ticket), no, "the trial is over");
    // A ticket is answered so many times and no more.
    eve.heard.clear();
    eve.join(room);
    let ticket = eve.trial_ticket(&mut lab);
    for _ in 0..MAX_TRIES {
        assert!(matches!(
            asks_anew(&mut lab, &ticket),
            Some(PathMessage::To { .. })
        ));
    }
    assert_eq!(asks_anew(&mut lab, &ticket), no);
    // Nor after leaving.
    eve.leaves();
    eve.heard.clear();
    eve.join(room);
    let ticket = eve.trial_ticket(&mut lab);
    eve.leaves();
    for _ in 0..20 {
        lab.pump();
    }
    assert_eq!(asks_anew(&mut lab, &ticket), no);
    assert_eq!(
        lab.people[ann].room.as_ref().map(|r| r.members.len()),
        Some(1)
    );
}

#[test]
fn a_removed_guest_is_given_no_address_again() {
    let mut lab = lab();
    let ann = lab.join("ann");
    let mut host = player_host(60);
    let room = hosts(&mut lab, ann, &mut host);
    let mut eve = crate::strangers::Stranger::dial(&lab);
    eve.joins(&mut lab, "eve", room);
    let ticket = eve.trial_ticket(&mut lab);
    lab.people[ann].kick("eve");
    eve.until_left(&mut lab);
    assert_eq!(
        asks_anew(&mut lab, &ticket),
        Some(PathMessage::No(NoWay::Ticket))
    );
    eve.heard.clear();
    eve.join(room);
    eve.until_refused(&mut lab, Refusal::Kicked);
    assert!(!eve.has_trial());
}

/// One address joining over and over, over two connections, is answered only so often.
#[test]
fn joining_over_and_over_is_answered_only_so_often() {
    let mut lab = lab();
    let ann = lab.join("ann");
    let mut host = player_host(60);
    let room = hosts(&mut lab, ann, &mut host);
    let mut eves: Vec<_> = ["eve", "eva"]
        .iter()
        .map(|name| {
            let mut eve = crate::strangers::Stranger::dial(&lab);
            eve.hello(&mut lab, name);
            eve
        })
        .collect();
    let started = Instant::now();
    for _ in 0..JOIN_BURST * 2 {
        for eve in &mut eves {
            eve.join(room);
            eve.leaves();
        }
    }
    for eve in &mut eves {
        eve.until_refused(&mut lab, Refusal::Full);
    }
    for _ in 0..50 {
        lab.pump();
        for eve in &mut eves {
            eve.listen();
        }
    }
    let most = JOIN_BURST as usize + 1 + started.elapsed().as_secs() as usize;
    let trials: usize = eves.iter().map(crate::strangers::Stranger::trials).sum();
    assert!(trials <= most, "{trials} trials from one address");
}

/// A seat token is good for its own race, so often, and not for who left it.
#[test]
fn a_seats_way_is_counted_and_ends_with_the_seat() {
    let mut lab = lab();
    let (ann, bob) = (lab.join("ann"), lab.join("bob"));
    let mut host = player_host(100_000);
    let room = hosts(&mut lab, ann, &mut host);
    joins(&mut lab, bob, room);
    let [own, handed] = race_starts(&mut lab, ann, bob, room, &mut host);
    let mut beat = Instant::now();
    let no = Some(PathMessage::No(NoWay::Ticket));
    assert_eq!(asks_anew(&mut lab, &own.token), no, "the host's own seat");
    let started = Instant::now();
    let mut told = 0;
    for _ in 0..SEAT_BURST * 3 {
        alive(&mut lab, ann, room, &mut beat);
        match asks_anew(&mut lab, &handed.token) {
            Some(PathMessage::To { .. }) => told += 1,
            other => assert_eq!(other, no),
        }
    }
    let most = SEAT_BURST + 1 + started.elapsed().as_secs() as u32;
    assert!((SEAT_BURST..=most).contains(&told), "{told} of {most}");
    // Bob leaves and hangs up at once, so the lobby reads both in one pass: his token must not
    // read as a crashed game's.
    lab.people[bob].leave();
    drop(lab.people.pop());
    let gone = Instant::now();
    // The session must be over, and the seat's budget full again.
    while lab.server.connected() > 1 || gone.elapsed() < Duration::from_millis(1_500) {
        assert!(
            gone.elapsed() < Duration::from_secs(40),
            "bob is still held"
        );
        alive(&mut lab, ann, room, &mut beat);
        lab.pump();
    }
    assert_eq!(asks_anew(&mut lab, &handed.token), no);
}

/// A racer the moderation file puts out mid-race has no way back to the host with their seat.
#[test]
fn a_racer_banned_mid_race_is_given_no_address_again() {
    let bans = oag_testdata::scratch::dir("punch-ban");
    let file = bans.join("bans.txt");
    std::fs::write(&file, "").expect("a ban file");
    let mut config = config();
    config.listen = "[::]:0".parse().expect("addr");
    config.ban_file = Some(file.clone());
    let mut lab = Lab::with_config(config, thread_runner(100_000));
    lab.server.close_offered_ports();
    let ann = lab.join("ann");
    // Bob comes over IPv6 and Ann over IPv4, so a ban on his address leaves her.
    let port = lab.server.local_addr().port();
    let link = connect(&format!("[::1]:{port}"), lab.server.cert_hash()).expect("connects");
    lab.people.push(LobbyClient::connect(
        Box::new(link) as Box<dyn Link>,
        "bob",
        std::slice::from_ref(&lab.edition),
        "",
    ));
    let bob = lab.people.len() - 1;
    lab.until("bob's welcome", |lab| lab.people[bob].welcomed());
    let mut host = player_host(100_000);
    let room = hosts(&mut lab, ann, &mut host);
    joins(&mut lab, bob, room);
    let [_, handed] = race_starts(&mut lab, ann, bob, room, &mut host);
    let mut beat = Instant::now();
    alive(&mut lab, ann, room, &mut beat);
    assert!(
        matches!(
            asks_anew(&mut lab, &handed.token),
            Some(PathMessage::To { .. })
        ),
        "bob's seat has its way while he races"
    );
    std::fs::write(&file, "addr ::1 2026-11-18T12:34:56.789Z\n").expect("a ban");
    let banned = Instant::now();
    while lab.server.connected() > 1 {
        assert!(
            banned.elapsed() < Duration::from_secs(30),
            "bob is still in"
        );
        alive(&mut lab, ann, room, &mut beat);
        lab.pump();
    }
    assert_eq!(
        asks_anew(&mut lab, &handed.token),
        Some(PathMessage::No(NoWay::Ticket))
    );
}

/// A full lobby still tells a seat its way, to a bounded number of connections from one
/// address.
#[test]
fn a_full_lobby_answers_a_ticket_and_nothing_else() {
    let mut config = config();
    config.max_per_address = 3;
    let mut lab = Lab::with_config(config, thread_runner(60));
    lab.server.close_offered_ports();
    let ann = lab.join("ann");
    let mut host = player_host(60);
    let room = hosts(&mut lab, ann, &mut host);
    // Ann, her path and Eve are the three.
    let mut eve = crate::strangers::Stranger::dial(&lab);
    eve.joins(&mut lab, "eve", room);
    let ticket = eve.trial_ticket(&mut lab);
    let mut waiting: Vec<WtLink> = Vec::new();
    for _ in 0..PATH_RESERVE_PER_ADDRESS - 1 {
        waiting.push(dial_lobby(&lab));
        lab.pump();
    }
    let way = asks_anew(&mut lab, &ticket);
    assert!(matches!(way, Some(PathMessage::To { .. })), "{way:?}");
    let mut late = crate::strangers::Stranger::dial(&lab);
    late.say_hello("late");
    late.until_refused(&mut lab, Refusal::Full);
    for _ in 0..PATH_RESERVE_PER_ADDRESS {
        waiting.push(dial_lobby(&lab));
        lab.pump();
    }
    let answered = asks_anew(&mut lab, &ticket);
    assert_eq!(answered, None, "past the reserve nobody is heard");
}

#[test]
fn the_port_is_free_once_a_host_with_a_path_is_gone() {
    let mut lab = lab();
    let ann = lab.join("ann");
    let mut host = player_host(60);
    hosts(&mut lab, ann, &mut host);
    let port = host.port();
    drop(host);
    // The punches of the lobby's own dial would go on for five seconds.
    let gone = Instant::now();
    while let Err(e) = std::net::UdpSocket::bind(SocketAddr::from(([127, 0, 0, 1], port))) {
        assert!(gone.elapsed() < Duration::from_secs(2), "still taken: {e}");
        std::thread::sleep(Duration::from_millis(20));
    }
}
