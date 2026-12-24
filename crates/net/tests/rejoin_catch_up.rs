//! A person who takes their seat back is behind the race until they have resimulated it: the
//! ways that left them unable to see it end (`docs/networking/server-roadmap.md`, "A seat taken back").

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::{Duration, Instant};

use oag_net::client::{Client, Phase};
use oag_net::host::{Host, Phase as HostPhase, RESEND_CHUNK};
use oag_net::link::{Clock, Conditions, Link, Loopback, Shim};
use oag_net::serve::Pace as Serving;
use oag_net::wt::{Identity, LinkLimits, Listener};
use oag_raceplay::Race;

use crate::loopback::{Pace, Pilot, Seated, headless, params, pilot, ready_all, tokened};

/// A link whose arriving datagrams are thrown away while `deaf` is set: a burst of loss.
struct Deaf<L = Loopback> {
    inner: L,
    deaf: Arc<AtomicBool>,
}

impl<L: Link> Link for Deaf<L> {
    fn send_datagram(&mut self, bytes: Vec<u8>) {
        self.inner.send_datagram(bytes);
    }
    fn recv_datagram(&mut self) -> Option<Vec<u8>> {
        while let Some(bytes) = self.inner.recv_datagram() {
            if !self.deaf.load(Ordering::Relaxed) {
                return Some(bytes);
            }
        }
        None
    }
    fn send_reliable(&mut self, bytes: Vec<u8>) {
        self.inner.send_reliable(bytes);
    }
    fn recv_reliable(&mut self) -> Option<Vec<u8>> {
        self.inner.recv_reliable()
    }
    fn closed(&self) -> Option<String> {
        self.inner.closed()
    }
    fn max_datagram(&self) -> usize {
        self.inner.max_datagram()
    }
}

/// A race of one over a [`Deaf`] link, started.
fn one_deaf_client() -> (Host, Client, Box<Race>, Pilot, Arc<AtomicBool>) {
    let params = params(1);
    let mut host = Host::new(headless(&params), params.clone());
    let (server_end, client_end) = Loopback::pair();
    host.join(Box::new(server_end));
    let deaf = Arc::new(AtomicBool::new(false));
    let client = Client::connect(
        Box::new(Deaf {
            inner: client_end,
            deaf: deaf.clone(),
        }),
        "client 0",
    );
    let mut clients: Vec<Seated> = vec![(client, headless(&params), pilot(0))];
    ready_all(&mut host, &mut clients, &Pace::Wall(Duration::ZERO));
    host.start(0);
    let (client, race, pilot) = clients.remove(0);
    (host, client, race, pilot, deaf)
}

/// Runs both ends for `ticks` host ticks.
fn run(host: &mut Host, client: &mut Client, race: &mut Race, pilot: &mut Pilot, ticks: u32) {
    for _ in 0..ticks {
        host.poll();
        if host.phase() == HostPhase::Racing {
            host.tick();
        }
        let own = pilot(client, race);
        client.step(race, &own);
    }
}

/// A burst of loss long enough that the datagrams' redundancy cannot cover it.
fn lose_a_burst(
    host: &mut Host,
    client: &mut Client,
    race: &mut Race,
    pilot: &mut Pilot,
    deaf: &AtomicBool,
) {
    deaf.store(true, Ordering::Relaxed);
    run(host, client, race, pilot, 40);
    deaf.store(false, Ordering::Relaxed);
}

/// Stepping both ends at a paced rate until the client has confirmed what the host has run, or
/// `limit` has passed.
fn catches_up(
    host: &mut Host,
    client: &mut Client,
    race: &mut Race,
    pilot: &mut Pilot,
    limit: Duration,
) -> bool {
    let began = Instant::now();
    while began.elapsed() < limit {
        run(host, client, race, pilot, 1);
        if client.confirmed_tick() + 4 >= host.tick_number() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

/// A second gap within [`oag_net::host::RESEND_INTERVAL`] of the first is asked for again: the
/// host ignores the request it gets too soon, and a client that asks once never confirms
/// another tick, stalls, sends nothing and is dropped from the race.
#[test]
fn a_resend_the_host_would_not_answer_is_asked_again() {
    let (mut host, mut client, mut race, mut pilot, deaf) = one_deaf_client();
    run(&mut host, &mut client, &mut race, &mut pilot, 60);
    for _ in 0..2 {
        lose_a_burst(&mut host, &mut client, &mut race, &mut pilot, &deaf);
        run(&mut host, &mut client, &mut race, &mut pilot, 5);
    }
    assert!(
        catches_up(
            &mut host,
            &mut client,
            &mut race,
            &mut pilot,
            Duration::from_secs(10)
        ),
        "stuck at tick {} of {}",
        client.confirmed_tick(),
        host.tick_number()
    );
}

/// The race ends while the client is missing more ticks than a datagram repeats, and the host
/// answers no resend (it is gone a second later): the end carries the ticks, and the client's
/// race stands where the host's finished.
#[test]
fn an_end_reaches_a_client_that_is_behind_without_a_resend() {
    let (mut host, mut client, mut race, mut pilot, deaf) = one_deaf_client();
    run(&mut host, &mut client, &mut race, &mut pilot, 60);
    deaf.store(true, Ordering::Relaxed);
    run(&mut host, &mut client, &mut race, &mut pilot, 100);
    host.end("the test is over");
    deaf.store(false, Ordering::Relaxed);
    // The host is not polled again: a resend request gets no answer.
    let own = pilot(&mut client, &mut race);
    client.step(&mut race, &own);
    assert_eq!(client.confirmed_tick(), host.tick_number());
    assert_eq!(
        race.core.sim.state_hash(),
        host.race().core.sim.state_hash()
    );
}

/// The same, further behind than one resend message carries (`RESEND_CHUNK`): the end still
/// brings every tick the client lacks, and it needs nothing more from the host.
#[test]
fn an_end_reaches_a_client_that_is_far_behind_without_a_resend() {
    let (mut host, mut client, mut race, mut pilot, deaf) = one_deaf_client();
    run(&mut host, &mut client, &mut race, &mut pilot, 60);
    deaf.store(true, Ordering::Relaxed);
    run(&mut host, &mut client, &mut race, &mut pilot, 600);
    assert!(
        client.confirmed_tick() + 2 * RESEND_CHUNK as u32 <= host.tick_number(),
        "not far enough behind to test anything: {} of {}",
        client.confirmed_tick(),
        host.tick_number()
    );
    host.end("the test is over");
    deaf.store(false, Ordering::Relaxed);
    let own = pilot(&mut client, &mut race);
    client.step(&mut race, &own);
    assert_eq!(client.confirmed_tick(), host.tick_number());
    assert_eq!(
        race.core.sim.state_hash(),
        host.race().core.sim.state_hash()
    );
}

/// The way a hosted race ends for real: [`oag_net::serve::run`] over a WebTransport link, the
/// host dropped with its linger over, and a client far behind that reads nothing until then.
#[test]
fn a_client_that_reads_late_gets_the_whole_race_from_a_host_that_has_gone() {
    const TICKS: u32 = 420;
    let params = params(1);
    let identity = Identity::self_signed(&[]).expect("an identity");
    let hash = identity.hash();
    let mut listener = Listener::bind(
        "127.0.0.1:0".parse().expect("addr"),
        &identity,
        LinkLimits::RACE,
    )
    .expect("binds");
    let addr = listener.local_addr().to_string();
    let host_params = params.clone();
    let server = std::thread::spawn(move || {
        let mut host = Host::new(headless(&host_params), host_params.clone());
        let began = Instant::now();
        while !host.all_ready() {
            assert!(began.elapsed() < Duration::from_secs(60), "never ready");
            if let Some(link) = listener.accept() {
                host.join(Box::new(link));
            }
            host.poll();
            std::thread::sleep(Duration::from_millis(2));
        }
        let pace = Serving {
            max_ticks: Some(TICKS),
            ..Serving::default()
        };
        oag_net::serve::run(&mut host, pace, &mut || None, &|| false, &mut |_| {});
        (host.tick_number(), host.race().core.sim.state_hash())
    });

    let deaf = Arc::new(AtomicBool::new(false));
    let link = Deaf {
        inner: oag_net::wt::connect(&addr, hash).expect("connects"),
        deaf: deaf.clone(),
    };
    let mut client = Client::connect(Box::new(link), "client 0");
    let mut race = headless(&params);
    let began = Instant::now();
    while client.poll_welcome().expect("welcomed").is_none() {
        assert!(began.elapsed() < Duration::from_secs(60), "never welcomed");
        std::thread::sleep(Duration::from_millis(2));
    }
    client.ready(&mut race).expect("the same start state");
    let mut pilot = pilot(0);
    while client.confirmed_tick() < 60 {
        assert!(began.elapsed() < Duration::from_secs(90), "never raced");
        let own = pilot(&mut client, &mut race);
        client.step(&mut race, &own);
        std::thread::sleep(Duration::from_millis(16));
    }
    // From here on every datagram is lost, and nothing at all is read until the host is gone.
    deaf.store(true, Ordering::Relaxed);
    let (ticks, hash_at_end) = server.join().expect("the host ran");
    std::thread::sleep(Duration::from_secs(3));
    assert!(
        client.confirmed_tick() + (RESEND_CHUNK as u32) < ticks,
        "not far enough behind to test anything"
    );
    let began = Instant::now();
    while client.confirmed_tick() < ticks && began.elapsed() < Duration::from_secs(5) {
        let own = pilot(&mut client, &mut race);
        client.step(&mut race, &own);
        std::thread::sleep(Duration::from_millis(16));
    }
    assert_eq!(client.confirmed_tick(), ticks, "{:?}", client.phase());
    assert_eq!(race.core.sim.state_hash(), hash_at_end);
    assert!(
        matches!(client.phase(), Phase::Over(_)),
        "{:?}",
        client.phase()
    );
}

/// A returning client resimulates the race in one step and sends nothing while it does. The
/// inputs it sent before that were for ticks long run, and they must not take away the grace
/// it has to catch up.
#[test]
fn a_returning_seat_keeps_its_grace_until_an_input_is_in_time() {
    let params = params(2);
    let mut host = Host::new(headless(&params), params.clone());
    let (mut clients, tokens) = tokened(&mut host, 2, &mut || headless(&params));
    ready_all(&mut host, &mut clients, &Pace::Wall(Duration::ZERO));
    host.start(0);
    let (mut gone, _, _) = clients.pop().expect("two seats");
    let (mut stays, mut stays_race, mut stays_pilot) = clients.pop().expect("two seats");
    gone.leave("process killed");
    run(
        &mut host,
        &mut stays,
        &mut stays_race,
        &mut stays_pilot,
        600,
    );

    let (server_end, client_end) = Loopback::pair();
    host.join(Box::new(server_end));
    let mut fresh = Client::connect_seat(Box::new(client_end), "client 1", "", &tokens[1]);
    let mut fresh_race = headless(&params);
    host.poll();
    assert!(fresh.poll_welcome().expect("welcomed").is_some());
    fresh.ready(&mut fresh_race).expect("the same start state");
    host.poll();
    // The first step: an input for a tick the host ran six hundred ticks ago.
    let mut fresh_pilot = pilot(3);
    let own = fresh_pilot(&mut fresh, &mut fresh_race);
    fresh.step(&mut fresh_race, &own);
    host.poll();
    assert!(
        host.take_counts()[1].is_some_and(|counts| counts.late > 0),
        "the input was stale"
    );

    let silence = Duration::from_millis(200);
    host.set_reload_grace(Duration::from_secs(60));
    std::thread::sleep(2 * silence);
    let own = stays_pilot(&mut stays, &mut stays_race);
    stays.step(&mut stays_race, &own);
    host.poll();
    assert_eq!(
        host.drop_silent(silence),
        0,
        "the returning seat was dropped"
    );

    // Caught up, its inputs are in time, and it is held to the ordinary silence again.
    let began = Instant::now();
    loop {
        run(&mut host, &mut stays, &mut stays_race, &mut stays_pilot, 1);
        let own = fresh_pilot(&mut fresh, &mut fresh_race);
        fresh.step(&mut fresh_race, &own);
        host.poll();
        if host.take_counts()[1].is_some_and(|counts| counts.fresh > 0) {
            break;
        }
        assert!(began.elapsed() < Duration::from_secs(30), "never in time");
    }
    std::thread::sleep(2 * silence);
    let own = stays_pilot(&mut stays, &mut stays_race);
    stays.step(&mut stays_race, &own);
    host.poll();
    assert_eq!(host.drop_silent(silence), 1, "silent, and held to it");
}

/// A link that loses every datagram one way or the other while told to.
struct Patchy {
    inner: Shim<Loopback>,
    /// [`DEAF`], [`MUTE`] or neither.
    dark: Arc<AtomicU8>,
}

impl Link for Patchy {
    fn send_datagram(&mut self, bytes: Vec<u8>) {
        if self.dark.load(Ordering::Relaxed) != MUTE {
            self.inner.send_datagram(bytes);
        }
    }
    fn recv_datagram(&mut self) -> Option<Vec<u8>> {
        while let Some(bytes) = self.inner.recv_datagram() {
            if self.dark.load(Ordering::Relaxed) != DEAF {
                return Some(bytes);
            }
        }
        None
    }
    fn send_reliable(&mut self, bytes: Vec<u8>) {
        self.inner.send_reliable(bytes);
    }
    fn recv_reliable(&mut self) -> Option<Vec<u8>> {
        self.inner.recv_reliable()
    }
    fn closed(&self) -> Option<String> {
        self.inner.closed()
    }
    fn max_datagram(&self) -> usize {
        self.inner.max_datagram()
    }
}

/// Nothing arrives.
const DEAF: u8 = 1;
/// Nothing gets out.
const MUTE: u8 = 2;
/// The client does not step at all, as while a loaded machine stalls.
const ASLEEP: u8 = 3;

/// A race over a 150 ms round trip in which something `goes_wrong` for the 30 ticks from
/// `from`: for how many of the 300 ticks after it the server had no input in time, and the
/// greatest lead it saw in them.
fn after(goes_wrong: u8, from: u32) -> (u32, i32) {
    let params = params(1);
    let mut host = Host::new(headless(&params), params.clone());
    let clock = Clock::default();
    let dark = Arc::new(AtomicU8::new(0));
    let (server_end, client_end) = Loopback::pair();
    host.join(Box::new(server_end));
    let slow = Conditions {
        one_way: Duration::from_millis(75),
        ..Conditions::default()
    };
    let link = Patchy {
        inner: Shim::with_clock(client_end, slow, clock.clone()),
        dark: dark.clone(),
    };
    let tick = Duration::from_micros(16_667);
    let mut clients: Vec<Seated> = vec![(
        Client::connect(Box::new(link), "client 0"),
        headless(&params),
        pilot(0),
    )];
    ready_all(&mut host, &mut clients, &Pace::Virtual(clock.clone(), tick));
    host.start(0);
    let (mut client, mut race, mut pilot) = clients.remove(0);
    let (mut missed, mut most) = (0, 0);
    let until = from + 30;
    for n in 0..until + 300 {
        let wrong = if (from..until).contains(&n) {
            goes_wrong
        } else {
            0
        };
        dark.store(wrong, Ordering::Relaxed);
        host.poll();
        host.tick();
        if wrong != ASLEEP {
            let own = pilot(&mut client, &mut race);
            client.step(&mut race, &own);
        }
        clock.advance(tick);
        let counts = host.take_counts()[0].expect("seated");
        if n >= until {
            missed += counts.repeated;
            most = most.max(counts.lead);
        }
    }
    assert_eq!(client.take_stats().hash_mismatches, 0);
    (missed, most)
}

/// Half a second in which nothing arrives leaves the client behind the race, its inputs too
/// late to count. It is back in time once it has heard of it and run the ticks it is short, not
/// one tick every fifth of a second.
#[test]
fn a_client_left_behind_by_a_silence_has_its_input_back_in_time_soon() {
    let (missed, _) = after(DEAF, 300);
    assert!(missed < 60, "{missed} ticks without the player's input");
}

/// Inputs that were lost on the way are not a client that is late: running ahead for them would
/// only make every later input wait.
#[test]
fn a_client_whose_inputs_were_lost_does_not_run_ahead() {
    let (missed, most) = after(MUTE, 300);
    assert!(missed < 30, "{missed} ticks without the player's input");
    assert!(most <= 8, "the server came to hold {most} ticks of input");
}

/// The same for a client that was not there for the start, before it has ever been in time.
#[test]
fn a_client_that_starts_late_has_its_input_in_time_soon() {
    let (missed, most) = after(ASLEEP, 0);
    assert!(missed < 60, "{missed} ticks without the player's input");
    assert!(most <= 8, "the server came to hold {most} ticks of input");
}
