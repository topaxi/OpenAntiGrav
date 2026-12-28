//! A public lobby against a stranger's client: every message with oversized, empty and
//! out-of-set fields, a banned address, a flood, the race port, and what a race's seed and a
//! failed race's note give away.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use oag_net::client::Phase;
use oag_net::host::{Host, MAX_JOINING_PER_ADDRESS};
use oag_net::link::{Link, Loopback};
use oag_net::online::client::{Handoff, LobbyClient};
use oag_net::online::race_proc::{Handle, Limits, Runner, ThreadRunner, run_race};
use oag_net::online::rooms::{Offered, RACE_FAILED};
use oag_net::online::server::{Config, MESSAGE_BURST, MESSAGE_RATE};
use oag_net::wire::board::{Board, BoardRow};
use oag_net::wire::online::{
    HostOffer, Message, Phase as RoomPhase, RaceJob, Refusal, RoomSettings,
};
use oag_net::wire::{Control, PROTOCOL, RaceParams};
use oag_net::wt::{Identity, LinkLimits, Listener};
use web_time::Duration;

use crate::loopback::{CAPTURED, Captured, headless, params};
use crate::online::{Lab, Racer, config, edition, fly_once, settings, thread_runner};

/// Every job the lobby launched.
type Jobs = Arc<Mutex<Vec<RaceJob>>>;

struct Recording {
    jobs: Jobs,
    inner: Box<ThreadRunner>,
}

impl Runner for Recording {
    fn launch(&mut self, job: &RaceJob, slot: u8) -> Result<Box<dyn Handle>, String> {
        self.jobs.lock().expect("jobs").push(job.clone());
        self.inner.launch(job, slot)
    }
}

fn recording(max_ticks: u32) -> (Box<Recording>, Jobs) {
    let jobs = Jobs::default();
    let runner = Recording {
        jobs: jobs.clone(),
        inner: thread_runner(max_ticks),
    };
    (Box::new(runner), jobs)
}

/// The test title as an image would offer it, two races at once so that a stranger's room
/// could launch beside the other one.
fn offering() -> Config {
    let mut config = config();
    config.rooms.race_slots = 2;
    config.rooms.offered = vec![Offered {
        title: edition().title,
        tracks: vec!["01_Track".into()],
        classes: vec!["VENOM".into()],
        teams: vec!["Feisar".into(), "Qirex".into()],
        absent: Vec::new(),
        modes: vec!["single_race".into()],
        class_rules: &[],
    }];
    config
}

/// A connection that says what it likes.
pub(crate) struct Stranger {
    link: Box<dyn Link>,
    pub(crate) heard: Vec<Message>,
}

impl Stranger {
    pub(crate) fn dial(lab: &Lab) -> Self {
        let link =
            oag_net::wt::connect(&lab.server.local_addr().to_string(), lab.server.cert_hash())
                .expect("connects");
        Self {
            link: Box::new(link),
            heard: Vec::new(),
        }
    }

    /// A reliable message that is no message.
    fn garbage(&mut self) {
        self.link.send_reliable(vec![0xFF, 1, 2]);
    }

    fn say(&mut self, message: &Message) {
        self.link.send_lobby(message);
    }

    pub(crate) fn listen(&mut self) {
        while let Some(message) = self.link.recv_lobby() {
            self.heard.push(message.expect("the lobby speaks well"));
        }
    }

    fn welcomed(&self) -> bool {
        self.heard
            .iter()
            .any(|m| matches!(m, Message::Welcome { .. }))
    }

    fn until(&mut self, lab: &mut Lab, what: &str, done: impl Fn(&Message) -> bool) {
        let started = std::time::Instant::now();
        while !self.heard.iter().any(&done) {
            assert!(started.elapsed() < Duration::from_secs(30), "no {what}");
            lab.pump();
            self.listen();
        }
    }

    pub(crate) fn say_hello(&mut self, name: &str) {
        self.say(&hello(name));
    }

    pub(crate) fn hello(&mut self, lab: &mut Lab, name: &str) {
        self.say_hello(name);
        self.until(lab, "welcome", |m| matches!(m, Message::Welcome { .. }));
    }

    pub(crate) fn join(&mut self, room: u32) {
        self.say(&Message::JoinRoom { room });
    }

    pub(crate) fn joins(&mut self, lab: &mut Lab, name: &str, room: u32) {
        self.hello(lab, name);
        self.join(room);
    }

    pub(crate) fn leaves(&mut self) {
        self.say(&Message::Leave);
    }

    pub(crate) fn ready(&mut self) {
        self.say(&Message::Ready {
            livery: String::new(),
            team: "Feisar".into(),
            ready: true,
            assist: 0,
        });
    }

    pub(crate) fn lists(&mut self, lab: &mut Lab) {
        self.say(&Message::ListRooms);
        self.until(lab, "list", |m| matches!(m, Message::Rooms(_)));
    }

    pub(crate) fn tried(&mut self, ticket: &str, reached: bool) {
        self.say(&Message::PathTried {
            ticket: ticket.into(),
            reached,
        });
    }

    /// How often this client was told to try the way to a host.
    pub(crate) fn trials(&self) -> usize {
        let trial = |m: &&Message| matches!(m, Message::TryPath { .. });
        self.heard.iter().filter(trial).count()
    }

    pub(crate) fn has_trial(&self) -> bool {
        self.trials() > 0
    }

    pub(crate) fn trial_ticket(&mut self, lab: &mut Lab) -> String {
        self.until(lab, "trial", |m| matches!(m, Message::TryPath { .. }));
        let mut heard = self.heard.iter().rev();
        heard
            .find_map(|m| match m {
                Message::TryPath { ticket } => Some(ticket.clone()),
                _ => None,
            })
            .expect("just heard")
    }

    pub(crate) fn until_refused(&mut self, lab: &mut Lab, with: Refusal) {
        self.until(
            lab,
            "refusal",
            |m| matches!(m, Message::Rejected { code, .. } if *code == with),
        );
    }

    pub(crate) fn until_left(&mut self, lab: &mut Lab) {
        self.until(lab, "leave", |m| matches!(m, Message::Left { .. }));
    }
}

fn pump_with(lab: &mut Lab, strangers: &mut [Stranger], passes: u32) {
    for _ in 0..passes {
        lab.pump();
        for stranger in strangers.iter_mut() {
            stranger.listen();
        }
    }
}

/// [`pump_with`] with the honest race flown alongside: its clients load and step as the
/// stranger talks.
fn beats(lab: &mut Lab, strangers: &mut [Stranger], racers: &mut [Racer], passes: u32) {
    for _ in 0..passes {
        fly_once(lab, racers);
        for stranger in strangers.iter_mut() {
            stranger.listen();
        }
    }
}

fn hello(name: &str) -> Message {
    Message::Hello {
        protocol: PROTOCOL,
        name: name.into(),
        titles: vec![edition()],
        token: String::new(),
        key: [0; 32],
        proof: [0; 64],
    }
}

/// Every message a socket can carry, its strings empty, huge, hidden or out of the set, its
/// numbers at their ends.
fn hostile_messages(text: &str) -> Vec<Message> {
    let text = text.to_string();
    let mut all = Vec::new();
    {
        let text = &text;
        let bad = RoomSettings {
            title: text.clone(),
            track: text.clone(),
            class: text.clone(),
            mode: text.clone(),
            max_players: u8::MAX,
            laps: u8::MAX,
            zone_target: u8::MAX,
            eliminator_rules: text.clone(),
            eliminator_score_target: u16::MAX,
            eliminator_kill_target: u8::MAX,
            ..settings()
        };
        let wrong_track = RoomSettings {
            track: text.clone() + "x",
            ..settings()
        };
        let offer = HostOffer {
            port: 0,
            cert_hash: [0; 32],
            key: [0xff; 32],
            signature: [0xff; 64],
        };
        let row = BoardRow {
            leg_points: 0,
            total_points: 0,
            place: u8::MAX,
            slot: u8::MAX,
            name: text.clone(),
            laps: u16::MAX,
            finish_ticks: None,
            best_lap_ticks: None,
            eliminations: u16::MAX,
        };
        all.extend([
            hello(text),
            Message::ListRooms,
            Message::CreateRoom(bad.clone()),
            Message::CreateRoom(wrong_track),
            Message::JoinRoom { room: u32::MAX },
            Message::JoinRoom { room: 0 },
            Message::Edit(bad.clone()),
            Message::Ready {
                livery: String::new(),
                team: text.clone() + "x",
                ready: true,
                assist: u8::MAX,
            },
            Message::Ready {
                livery: String::new(),
                team: text.clone(),
                ready: false,
                assist: u8::MAX,
            },
            Message::Start,
            Message::Rematch,
            Message::Kick { name: text.clone() },
            Message::Leave,
            Message::HostRoom {
                settings: bad,
                offer,
                punch: true,
            },
            Message::HostUp { room: 1 },
            Message::HostOver {
                room: 1,
                reason: text.clone(),
                board: Board { rows: vec![row; 2] },
            },
            Message::Report {
                room: 1,
                part: u16::MAX,
                parts: 0,
                bytes: vec![0xff; 70_000],
            },
            Message::Report {
                room: 1,
                part: 0,
                parts: u16::MAX,
                bytes: Vec::new(),
            },
            Message::InputShown {
                room: 1,
                seat: u8::MAX,
                tick: u32::MAX,
                datagram: vec![0xff; 70_000],
            },
            Message::PathTried {
                ticket: text.clone(),
                reached: true,
            },
            // What only the lobby says.
            Message::OpenPath {
                ticket: text.clone(),
            },
            Message::TryPath {
                ticket: text.clone(),
            },
            Message::Welcome {
                token: text.clone(),
                name: text.clone(),
                titles: vec![text.clone()],
            },
            Message::Rooms(Vec::new()),
            Message::Left {
                reason: text.clone(),
            },
            Message::Launch {
                room: 1,
                job: RaceJob {
                    params: RaceParams::default(),
                    seats: vec![(text.clone(), text.clone())],
                    keys: Vec::new(),
                },
            },
            Message::ShowInput {
                room: 1,
                seat: 0,
                tick: 0,
            },
            Message::Handoff {
                host: text.clone(),
                port: 0,
                cert_hash: [0; 32],
                token: text.clone(),
                name: text.clone(),
                params: [0; 32],
                host_key: [0; 32],
                punched: true,
            },
            Message::Rejected {
                code: Refusal::Full,
                text: text.clone(),
            },
        ]);
    }
    all
}

/// Bytes that are no message: unknown, truncated, over-long counts, trailing.
fn garbage() -> Vec<Vec<u8>> {
    let mut all = vec![
        Vec::new(),
        vec![0],
        vec![0xff; 100_000],
        vec![0x25, 0xff, 0xff],
        vec![0x2a, 1, 0, 0, 0],
        Message::Start.encode().repeat(4),
    ];
    let hello = hello("ann").encode();
    all.push(hello[..hello.len() / 2].to_vec());
    all
}

/// Two strangers make a room of their own out of what is offered, then try every message and
/// ship they should not have, while two others race. Nothing of theirs starts a race, and the
/// race that was running ends with every tick agreeing.
#[test]
fn a_hostile_client_can_start_no_race_and_cannot_disturb_another_rooms() {
    let (runner, jobs) = recording(900);
    let mut lab = Lab::with_config(offering(), runner);
    let (a1, a2) = (lab.join("a1"), lab.join("a2"));
    lab.room_starts(a1, a2, ["Feisar", "Qirex"]);
    lab.until("the hand-off", |lab| {
        lab.people[a1].has_handoff() && lab.people[a2].has_handoff()
    });
    let handoffs: Vec<_> = [a1, a2]
        .iter()
        .map(|&who| lab.people[who].take_handoff().expect("handed off"))
        .collect();
    let mut racers = [
        Racer::dial(a1, &lab, &handoffs[0]),
        Racer::dial(a2, &lab, &handoffs[1]),
    ];

    let mut strangers: Vec<Stranger> = (0..4).map(|_| Stranger::dial(&lab)).collect();
    // The first never says a well-formed hello, the others do.
    for bytes in garbage() {
        strangers[0].link.send_reliable(bytes);
    }
    strangers[1].say(&hello("eve"));
    strangers[2].say(&hello("mallory"));
    strangers[3].say(&hello("a1"));
    beats(&mut lab, &mut strangers, &mut racers, 50);
    assert!(strangers[1].welcomed() && strangers[2].welcomed());
    assert!(!strangers[3].welcomed(), "a taken name");
    strangers[1].say(&Message::CreateRoom(settings()));
    beats(&mut lab, &mut strangers, &mut racers, 50);
    let room = strangers[1]
        .heard
        .iter()
        .find_map(|m| match m {
            Message::Room(room) => Some(room.id),
            _ => None,
        })
        .expect("an offered room is made");
    strangers[2].say(&Message::JoinRoom { room });
    beats(&mut lab, &mut strangers, &mut racers, 50);
    // Both say ready with a ship the title lacks, then the owner presses START.
    for team in ["Triakis", "Feisar\0", ""] {
        for who in [1, 2] {
            strangers[who].say(&Message::Ready {
                livery: String::new(),
                team: team.into(),
                ready: true,
                assist: 0,
            });
        }
        beats(&mut lab, &mut strangers, &mut racers, 20);
        strangers[1].say(&Message::Start);
        beats(&mut lab, &mut strangers, &mut racers, 100);
    }
    let refused = |m: &&Message| matches!(m, Message::Rejected { .. });
    for who in [1, 2] {
        let told = strangers[who].heard.iter().filter(refused).count();
        assert!(told >= 3, "stranger {who} was told no, {told} times");
    }
    for who in [1, 2] {
        for bytes in garbage() {
            strangers[who].link.send_reliable(bytes);
        }
    }
    // Each set is sent, then a question the lobby must still answer: the link is alive and
    // every message before it was read. 40,000 characters keeps the largest under the 256 KiB a
    // message may be.
    let long = "A".repeat(40_000);
    for text in ["", &long, "../..\u{202e}\n\0"] {
        for who in [1, 2] {
            for message in hostile_messages(text) {
                assert!(message.encode().len() < 256 << 10, "a message to be read");
                strangers[who].say(&message);
                beats(&mut lab, &mut strangers, &mut racers, 1);
            }
            strangers[who].heard.clear();
            strangers[who].say(&Message::ListRooms);
            let asked = std::time::Instant::now();
            while !strangers[who]
                .heard
                .iter()
                .any(|m| matches!(m, Message::Rooms(_)))
            {
                assert!(asked.elapsed() < Duration::from_secs(30), "not answered");
                beats(&mut lab, &mut strangers, &mut racers, 1);
                for racer in &mut racers {
                    racer.client.poll();
                }
            }
            assert_eq!(strangers[who].link.closed(), None, "stranger {who}");
        }
    }
    // One message past the limit closes its sender's link and no other.
    let connected = lab.server.connected();
    strangers[1].link.send_reliable(vec![0x21; 300_000]);
    let asked = std::time::Instant::now();
    while lab.server.connected() == connected {
        assert!(asked.elapsed() < Duration::from_secs(30), "still connected");
        beats(&mut lab, &mut strangers, &mut racers, 1);
    }
    assert_eq!(lab.server.connected(), connected - 1);
    let started = std::time::Instant::now();
    while racers
        .iter()
        .any(|r| !matches!(r.client.phase(), Phase::Over(_)))
    {
        assert!(started.elapsed() < Duration::from_secs(60), "never ended");
        fly_once(&mut lab, &mut racers);
        for stranger in &mut strangers {
            stranger.listen();
        }
    }
    for racer in &racers {
        assert_eq!(racer.mismatches, 0);
        assert!(racer.matches >= 500, "{} ticks confirmed", racer.matches);
    }
    lab.until("the room open again", |lab| {
        lab.phase(a1) == Some(RoomPhase::Open)
    });
    let jobs = jobs.lock().expect("jobs");
    assert_eq!(jobs.len(), 1, "only the honest room raced: {jobs:?}");
    assert_eq!(jobs[0].params.teams, ["Feisar", "Qirex"]);
}

#[test]
fn a_flood_of_messages_is_read_at_the_rate_and_no_faster() {
    let mut lab = Lab::new(thread_runner(60));
    let mut strangers = [Stranger::dial(&lab)];
    strangers[0].say(&hello("eve"));
    pump_with(&mut lab, &mut strangers, 50);
    let flood = 5_000;
    for _ in 0..flood {
        strangers[0].say(&Message::ListRooms);
    }
    let started = std::time::Instant::now();
    while started.elapsed() < Duration::from_secs(1) {
        pump_with(&mut lab, &mut strangers, 1);
    }
    let answered = strangers[0]
        .heard
        .iter()
        .filter(|m| matches!(m, Message::Rooms(_)))
        .count();
    let most = MESSAGE_BURST + 2 * MESSAGE_RATE;
    assert!(answered > 0 && answered <= most as usize, "{answered}");
}

/// The lobby's limit on a person's warnings ends with their connection, so a stranger who
/// reconnects had one line a connection, and a log file grows until its server is restarted.
#[test]
fn reconnecting_does_not_buy_a_stranger_more_log_lines() {
    let _ = log::set_logger(&Captured);
    log::set_max_level(log::LevelFilter::Debug);
    let mut lab = Lab::new(thread_runner(60));
    let started = std::time::Instant::now();
    let rounds = 60;
    for n in 0..rounds {
        let mut strangers = [Stranger::dial(&lab)];
        strangers[0].say(&hello(&format!("churn{n}")));
        strangers[0].garbage();
        pump_with(&mut lab, &mut strangers, 5);
    }
    pump_with(&mut lab, &mut [], 20);
    let lines = CAPTURED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let seconds = usize::try_from(started.elapsed().as_secs()).unwrap_or(usize::MAX - 64) + 1;
    let about = |what: &str| lines.iter().filter(|line| line.contains(what)).count();
    let malformed = about("malformed");
    assert!(
        (1..=seconds + 1).contains(&malformed),
        "{malformed} warnings in {seconds} s"
    );
    let comings = about("joined as client") + about("lobby: connection from") + about(" left: ");
    assert!(
        (1..=32 + 4 * seconds).contains(&comings),
        "{comings} lines about comings and goings in {seconds} s"
    );
}

#[test]
fn a_banned_address_is_refused_at_the_connection_and_one_already_in_is_put_out() {
    let dir = oag_testdata::scratch::dir("strangers-ban");
    let file = dir.join("bans.txt");
    let ban = "addr 127.0.0.1 2026-11-18T00:00:00.000Z too much\n";
    let mut config = config();
    config.ban_file = Some(file.clone());
    let mut lab = Lab::with_config(config, thread_runner(60));
    let ann = lab.join("ann");
    let token = lab.people[ann].token.clone().expect("welcomed");
    std::fs::write(&file, ban).expect("writes");
    lab.until("ann to be put out", |lab| {
        lab.server.connected() == 0 && lab.people[ann].refused.is_some()
    });
    let (code, text) = lab.people[ann].refused.take().expect("told");
    assert_eq!(code, Refusal::Banned, "{text}");
    assert!(text.contains("too much"), "{text}");
    // Joining, listing and taking the old session over are all refused.
    for (name, token) in [("bob", String::new()), ("ann", token)] {
        let link =
            oag_net::wt::connect(&lab.server.local_addr().to_string(), lab.server.cert_hash())
                .expect("connects");
        let mut client =
            LobbyClient::connect(Box::new(link) as Box<dyn Link>, name, &[edition()], &token);
        let started = std::time::Instant::now();
        while client.refused.is_none() {
            assert!(started.elapsed() < Duration::from_secs(20), "no refusal");
            lab.pump();
            let _ = client.poll();
        }
        assert_eq!(client.refused.map(|r| r.0), Some(Refusal::Banned), "{name}");
        assert_eq!(lab.server.connected(), 0);
    }
}

#[test]
fn each_races_seed_is_drawn_afresh_and_a_fixed_seed_still_fixes_it() {
    let seed_of_first_race = |fixed: Option<u64>| {
        let (runner, jobs) = recording(30);
        let mut config = config();
        config.rooms.seed = fixed;
        let mut lab = Lab::with_config(config, runner);
        let (a1, a2) = (lab.join("a1"), lab.join("a2"));
        lab.room_starts(a1, a2, ["Feisar", "Qirex"]);
        lab.until("the launch", |_| !jobs.lock().expect("jobs").is_empty());
        jobs.lock().expect("jobs")[0].params.seed
    };
    let drawn = [seed_of_first_race(None), seed_of_first_race(None)];
    // Two equal draws are a chance of one in 2^64.
    assert_ne!(drawn[0], drawn[1], "the same lobby, room and launch count");
    // What a seed derived from the room and launch counters would be.
    assert!(drawn.iter().all(|&seed| seed >> 33 != 0), "{drawn:?}");
    assert_eq!(seed_of_first_race(Some(7)), seed_of_first_race(Some(7)));
}

#[test]
fn a_race_that_will_not_load_tells_its_room_one_fixed_sentence() {
    let mut runner = thread_runner(60);
    runner.load = Arc::new(|_| anyhow::bail!("/srv/images/pulse.chd: no such file"));
    let mut lab = Lab::new(runner);
    let (a1, a2) = (lab.join("a1"), lab.join("a2"));
    lab.room_starts(a1, a2, ["Feisar", "Qirex"]);
    // The whole note: nothing of the loader's error is added to it.
    lab.until("the room open with the one sentence", |lab| {
        lab.phase(a1) == Some(RoomPhase::Open)
            && lab.people[a1]
                .room
                .as_ref()
                .is_some_and(|r| r.note == RACE_FAILED)
    });
}

/// A link from a given address.
struct From {
    link: Loopback,
    ip: std::net::IpAddr,
}

impl Link for From {
    fn send_datagram(&mut self, bytes: Vec<u8>) {
        self.link.send_datagram(bytes);
    }
    fn recv_datagram(&mut self) -> Option<Vec<u8>> {
        self.link.recv_datagram()
    }
    fn send_reliable(&mut self, bytes: Vec<u8>) {
        self.link.send_reliable(bytes);
    }
    fn recv_reliable(&mut self) -> Option<Vec<u8>> {
        self.link.recv_reliable()
    }
    fn closed(&self) -> Option<String> {
        self.link.closed()
    }
    fn max_datagram(&self) -> usize {
        self.link.max_datagram()
    }
    fn peer_ip(&self) -> Option<std::net::IpAddr> {
        Some(self.ip)
    }
}

fn race_host() -> Host {
    let params = RaceParams {
        people: 1,
        mode: "single_race".into(),
        difficulty: "elite".into(),
        scheme: "veteran".into(),
        ..RaceParams::default()
    };
    Host::new(crate::loopback::headless(&params), params)
}

fn joins_from(host: &mut Host, ip: &str) -> Loopback {
    let (mine, theirs) = Loopback::pair();
    host.join(Box::new(From {
        link: theirs,
        ip: ip.parse().expect("an address"),
    }));
    mine
}

#[test]
fn one_address_cannot_fill_the_race_ports_waiting_room() {
    let mut host = race_host();
    let _held: Vec<Loopback> = (0..40)
        .map(|n| joins_from(&mut host, &format!("2001:db8::{n:x}")))
        .collect();
    assert_eq!(host.joining(), MAX_JOINING_PER_ADDRESS, "one /64");
    let _other = joins_from(&mut host, "192.0.2.1");
    assert_eq!(host.joining(), MAX_JOINING_PER_ADDRESS + 1);
}

/// A seat that never stops sending reliable messages must not hold the tick for the others.
#[test]
fn a_seats_reliable_messages_are_read_a_few_a_pass() {
    let mut host = race_host();
    let mut mine = joins_from(&mut host, "192.0.2.1");
    mine.send_control(&Control::Hello {
        flies: Vec::new(),
        chooses: false,
        family: String::new(),
        title: String::new(),
        livery: String::new(),
        protocol: PROTOCOL,
        name: "eve".into(),
        team: String::new(),
        token: String::new(),
    });
    host.poll();
    for _ in 0..100 {
        mine.send_control(&Control::Ready {
            fingerprint: 0,
            follows: false,
        });
    }
    // Every one of these is a mismatched start state, refused: the first pass may reach
    // only a few of them.
    host.poll();
    let mut refusals = 0;
    while let Some(Ok(message)) = mine.recv_control() {
        refusals += usize::from(matches!(message, Control::Reject { .. }));
    }
    assert!((1..=8).contains(&refusals), "{refusals} read in one pass");
}

/// A race port is open to anybody, and every line a race prints goes into the lobby's log.
#[test]
fn dialling_a_loading_race_does_not_buy_a_stranger_a_line_each_time() {
    let params = params(1);
    let mut host = Host::new(headless(&params), params);
    let identity = Identity::self_signed(&[]).expect("certificate");
    let mut listener = Listener::bind(
        "127.0.0.1:0".parse().expect("addr"),
        &identity,
        LinkLimits::RACE,
    )
    .expect("bind");
    let port = listener.local_addr();
    let hash = identity.hash();
    let done = Arc::new(AtomicBool::new(false));
    let over = done.clone();
    let strangers = std::thread::spawn(move || {
        let held: Vec<_> = (0..8)
            .filter_map(|_| oag_net::wt::connect(&port.to_string(), hash).ok())
            .collect();
        // Time for the race to take them all off its listener.
        std::thread::sleep(std::time::Duration::from_millis(200));
        over.store(true, Ordering::Relaxed);
        held.len()
    });
    let started = std::time::Instant::now();
    let mut lines = 0;
    let limits = Limits {
        join_timeout: Duration::from_secs(30),
        max_ticks: 1,
        ..Limits::default()
    };
    let _ = run_race(
        &mut host,
        &mut listener,
        &[("ann".into(), "token".into())],
        limits,
        &|| done.load(Ordering::Relaxed),
        &mut |line| lines += usize::from(line.starts_with("connection from")),
    );
    assert_eq!(strangers.join().expect("strangers"), 8);
    let seconds = usize::try_from(started.elapsed().as_secs()).unwrap_or(usize::MAX - 1);
    assert!(
        (1..=seconds + 1).contains(&lines),
        "{lines} lines in {seconds} s"
    );
}

#[test]
fn an_address_whose_rooms_never_load_is_passed_by_another_address() {
    let mut config = config();
    config.listen = "[::]:0".parse().expect("addr");
    let mut runner = thread_runner(120);
    runner.limits.join_timeout = Duration::from_secs(1);
    let mut lab = Lab::with_config(config, runner);
    let port = lab.server.local_addr().port();
    let at = |ip: &str| format!("{ip}:{port}");
    let join = |lab: &mut Lab, ip: &str, name: &str| lab.join_at(&at(ip), name, [0; 32]);
    let [a1, a2, a3, a4] = ["a1", "a2", "a3", "a4"].map(|n| join(&mut lab, "127.0.0.1", n));
    let [b1, b2] = ["b1", "b2"].map(|n| join(&mut lab, "[::1]", n));

    // Nobody here ever dials a race, so each one ends with nobody loaded.
    lab.room_starts(a1, a2, ["Feisar", "Qirex"]);
    lab.until("a's first race", |lab| lab.people[a1].has_handoff());
    lab.room_starts(a3, a4, ["Feisar", "Qirex"]);
    lab.until("a's second room queued", |lab| {
        lab.phase(a3) == Some(RoomPhase::Queued { position: 1 })
    });
    lab.room_starts(b1, b2, ["Feisar", "Qirex"]);
    lab.until("b's race", |lab| lab.people[b1].has_handoff());
    assert!(!lab.people[a3].has_handoff(), "a's second room went first");
}

/// Two seats handed off, dialled and welcomed, neither loaded: the lab, its owner and the
/// racers' hand-offs.
fn loading_race() -> (Lab, usize, Vec<(usize, Handoff)>, Vec<Racer>) {
    let mut runner = thread_runner(120);
    // Far past every bound below, so it cannot be what ends the load.
    runner.limits.join_timeout = Duration::from_secs(300);
    let mut lab = Lab::new(runner);
    let (a, b) = (lab.join("ann"), lab.join("bob"));
    lab.room_starts(a, b, ["Feisar", "Qirex"]);
    lab.until("the hand-offs", |lab| {
        lab.people[a].has_handoff() && lab.people[b].has_handoff()
    });
    let handoffs: Vec<(usize, Handoff)> = [a, b]
        .into_iter()
        .map(|who| (who, lab.people[who].take_handoff().expect("handed off")))
        .collect();
    let mut racers: Vec<Racer> = handoffs
        .iter()
        .map(|(who, handoff)| Racer::dial(*who, &lab, handoff))
        .collect();
    let started = std::time::Instant::now();
    for racer in &mut racers {
        while racer.client.poll_welcome().expect("welcomed").is_none() {
            assert!(started.elapsed() < Duration::from_secs(10), "no welcome");
            lab.pump();
        }
    }
    (lab, a, handoffs, racers)
}

#[test]
fn a_load_everybody_walked_away_from_is_given_up_after_ten_seconds() {
    let (mut lab, a, _, racers) = loading_race();
    drop(racers);
    let left = std::time::Instant::now();
    lab.until("the room open again", |lab| {
        lab.phase(a) == Some(RoomPhase::Open)
    });
    let gone = left.elapsed();
    assert!(
        gone >= Duration::from_secs(9),
        "{gone:?}: no time to return"
    );
    assert!(gone < Duration::from_secs(20), "{gone:?}");
}

#[test]
fn a_load_everybody_returns_to_within_ten_seconds_still_races() {
    let (mut lab, a, handoffs, racers) = loading_race();
    drop(racers);
    let left = std::time::Instant::now();
    while left.elapsed() < Duration::from_secs(3) {
        lab.pump();
    }
    let mut racers: Vec<Racer> = handoffs
        .iter()
        .map(|(who, handoff)| Racer::dial(*who, &lab, handoff))
        .collect();
    // Past the ten seconds counted from when they left: the race must still be theirs.
    while left.elapsed() < Duration::from_secs(12) {
        fly_once(&mut lab, &mut racers);
    }
    assert!(racers.iter().all(|r| r.matches > 0), "the race never ran");
    assert_ne!(lab.phase(a), None);
}
