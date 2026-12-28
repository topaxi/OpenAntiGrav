//! The authoritative side: the race the server runs, and what it does with each
//! person's input.
//!
//! [`Host`] holds the canonical race and one [`Seat`] per person. Every tick it
//! takes each seat's input for that tick out of the seat's buffer, **repeats the
//! seat's last input when there is none** (late, lost, or the person stopped
//! sending), derives the press and release edges from the held stream itself
//! ([`Held::snapshot`]), runs the tick, and sends every seat the confirmed record:
//! what it applied to each person and the state hash it arrived at
//! (ADR-0069, decision 3; `docs/networking/README.md`, decision 2). An input that
//! arrives for a tick already run is dropped, never applied late.
//!
//! It knows no clock and no socket: the server binary paces it at 60 Hz on the
//! wall clock and feeds it links, and a test drives it over [`crate::link::Loopback`].
//!
//! # Chosen, not measured
//!
//! - [`REDUNDANCY`]: how many of the newest confirmed ticks each datagram repeats.
//! - [`RESEND_CHUNK`]: how many ticks a resend carries per message.
//! - [`MAX_WINDOW`]: how far a client predicts past what the server has confirmed.

use crate::sentences;
use std::collections::BTreeMap;
use web_time::{Duration, Instant};

use oag_gameplay::input::Input;
use oag_gameplay::{MAX_PLAYERS, PlayerInputs};
use oag_raceplay::Race;

use crate::limits::LogLimit;
use crate::link::Link;
#[cfg(not(target_arch = "wasm32"))]
use crate::online::moderation::subnet;
use crate::series::seat_is;
use crate::wire::board::Board;
use crate::wire::{Confirmed, Control, Datagram, Held, PROTOCOL, RaceParams, State, TickRecord};

/// The newest confirmed ticks each server datagram carries, at most (fewer when
/// they would not fit the link's datagram). Chosen, not measured: 16 ticks is
/// 267 ms of datagrams lost in a row before a client has to ask for a resend.
pub const REDUNDANCY: usize = 16;

/// Ticks per resend message. Chosen.
pub const RESEND_CHUNK: usize = 256;

/// The most ticks a client runs its present ahead of its confirmed state before it waits
/// ([`crate::client`]). Chosen: half a second.
pub const MAX_WINDOW: u32 = 30;

/// How far before a seat's newest input its confirmed state can be: the window, the two ticks
/// one step may predict past it, and the tick the input is for.
const CONFIRMED_BEHIND_INPUT: u32 = MAX_WINDOW + 2;

/// How many ticks past the next one a seat's input may be for before it is dropped, so a seat
/// buffers fewer than 120 inputs. Chosen: two seconds, far beyond any client's lead.
pub const MAX_INPUT_AHEAD: u32 = 119;

/// The least time between two resend requests a seat is answered. Chosen.
pub const RESEND_INTERVAL: Duration = Duration::from_secs(1);

/// The most connections a race host keeps waiting for their hello; past it the oldest is
/// closed. Chosen, not measured: four times the seats of a full race
/// (`docs/networking/server-roadmap.md`, "V1: survive the network", the memory arithmetic).
pub const MAX_JOINING: usize = 48;

/// The most of them one address (an IPv6 one by its /64) may be, so that one stranger cannot
/// push the lobby's people out of the queue. Chosen: a LAN party behind one address.
pub const MAX_JOINING_PER_ADDRESS: usize = 16;

/// Reliable messages read from one seat in one pass: a client sends a handful in a whole race,
/// and a seat that never runs dry would hold the tick for everyone. Chosen.
const CONTROL_PER_POLL: usize = 8;

/// How long a connection may go without saying hello before it is closed. Chosen.
pub const HELLO_TIMEOUT: Duration = Duration::from_secs(10);

/// How long a person with a seat in the running race keeps it after their link closed: the
/// lobby keeps their session that long so a reconnect under the session token can still take it
/// over and be handed the race's address, and the race host keeps the seat to hand it back
/// ([`Host::poll`]) and does not end the race for want of people before it is over.
/// A close usually reaches the lobby before the new link's hello does. Chosen.
pub const SEAT_GRACE: Duration = Duration::from_secs(30);

/// How long a seat that came back to a running race may take to load it again and say it is
/// ready, and then to catch up to the race and send its first input, before
/// [`Host::drop_silent`] gives it up (each stretch has the whole grace). Chosen, not measured.
pub const RELOAD_GRACE: Duration = Duration::from_secs(60);

/// How far an axis has to move from where it last counted before a person is taken to be
/// doing something: past the noise a resting stick or trigger sends. Chosen.
const STIRRED: f32 = 0.1;

fn stirred(from: &Held, to: &Held) -> bool {
    let moved = |a: f32, b: f32| (a - b).abs() > STIRRED;
    from.buttons != to.buttons
        || moved(from.stick_x, to.stick_x)
        || moved(from.stick_y, to.stick_y)
        || moved(from.airbrake_left, to.airbrake_left)
        || moved(from.airbrake_right, to.airbrake_right)
}

/// One person's connection and input stream.
pub struct Seat {
    link: Box<dyn Link>,
    name: String,
    ready: bool,
    /// Its copy of the circuit differs from this one's: it takes the race's state.
    follows: bool,
    /// Inputs that arrived for ticks not yet run, by tick.
    inputs: BTreeMap<u32, Held>,
    /// The signed datagram (encoded) each of [`Self::inputs`] came in, in a player-hosted race.
    signed: BTreeMap<u32, std::sync::Arc<[u8]>>,
    /// The input applied last, repeated when the buffer has nothing for a tick.
    last: Held,
    /// The input this seat last stirred to ([`stirred`]). Measured from here, not from the
    /// tick before, so a slow drift adds up.
    anchor: Held,
    /// The edge state the held stream has advanced, the server's own.
    edges: Input,
    /// The newest tick an input has arrived for.
    newest: Option<u32>,
    /// Why the seat left, once it has, and when.
    left: Option<String>,
    left_at: Option<Instant>,
    /// When anything last arrived from the seat; a returning seat's Ready counts too.
    heard: Instant,
    /// A returning seat has said ready and not yet sent an input for a tick still to run: it is
    /// resimulating the ticks it missed, which is silent for as long as the machine needs
    /// ([`RELOAD_GRACE`]).
    catching_up: bool,
    /// When a resend request was last answered.
    resent: Option<Instant>,
    /// Whether the seat has said it heard the end of the race.
    heard_end: bool,
    counts: SeatCounts,
    /// One warning a second about this seat.
    log: LogLimit,
}

impl Seat {
    /// The link is gone; the person has [`SEAT_GRACE`] to come back.
    fn leave(&mut self, why: String) {
        self.left = Some(why);
        self.left_at = Some(Instant::now());
    }

    /// The person quit or was refused: the grace is spent already.
    fn leave_for_good(&mut self, why: String) {
        self.leave(why);
        self.left_at = Instant::now().checked_sub(SEAT_GRACE).or(self.left_at);
    }
}

/// What happened to one seat's input since [`Host::take_counts`] was last asked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SeatCounts {
    /// Ticks the seat's input was there in time.
    pub fresh: u32,
    /// Ticks the buffer was empty and the last input was repeated.
    pub repeated: u32,
    /// Inputs that arrived for a tick already run, dropped (each counted once).
    pub late: u32,
    /// The newest buffered tick less the tick about to run, at the last tick.
    pub lead: i32,
}

/// Where the race is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Waiting for every seat to join and load.
    Lobby,
    /// Ticking.
    Racing,
    /// Over: [`Host::end`] was called.
    Over,
}

/// The authoritative race and its seats.
pub struct Host {
    race: Box<Race>,
    params: RaceParams,
    fingerprint: u64,
    /// `RaceSim::circuit_hash` and `RaceSim::rules_hash`, for a client whose copy of the
    /// circuit differs.
    circuit: u64,
    rules: u64,
    seats: Vec<Option<Seat>>,
    joining: Vec<(Box<dyn Link>, Instant)>,
    hello_timeout: Duration,
    reload_grace: Duration,
    /// One warning a second about refused connections.
    refusals: LogLimit,
    history: Vec<TickRecord>,
    /// The tick at which somebody last stirred or came back.
    stirred_at: u32,
    /// The race's state after the newest tick, in a mixed room.
    state: Option<State>,
    phase: Phase,
    /// The seats nobody takes, one bit a seat: a Tournament's people who left before this
    /// leg. They are not waited for, and our AI flies them.
    vacant: u8,
    /// Seat tokens a lobby issued, by seat: when set, a hello is seated by its token.
    expected: Vec<(String, String)>,
    /// A player host's own seat: its race never starts short of it.
    own_seat: Option<usize>,
    /// What the seats are told when whoever runs this host stops it.
    stop_reason: &'static str,
    /// A player host's checkpoints and input checks ([`Self::sign_with`]).
    #[cfg(not(target_arch = "wasm32"))]
    fair: Option<Fair>,
    /// The test-only cheat this host commits.
    #[cfg(feature = "test-cheats")]
    cheat: Cheat,
}

/// What a player host signs and checks
/// (`docs/architecture/adr/0092-a-player-hosted-race-is-a-room-whose-owner-runs-the-race-host.md`,
/// "The anti-cheat path").
#[cfg(not(target_arch = "wasm32"))]
struct Fair {
    key: std::sync::Arc<crate::online::hostkey::PlayerKey>,
    params: [u8; 32],
    chain: crate::fair::Chain,
    /// Each seat's player key, all zero for a seat whose inputs need no signature.
    seat_keys: Vec<[u8; 32]>,
    ledger: crate::fair::SharedLedger,
}

/// A cheat a test makes a host commit, to prove it is caught. Built only with the
/// `test-cheats` feature, which no shipped build turns on.
#[cfg(feature = "test-cheats")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cheat {
    /// An honest host.
    #[default]
    None,
    /// From [`CHEAT_AT`] on, the host's own craft (seat 0) is moved 0.05 world units a tick
    /// further than the simulation moves it: a speed hack, which alters the state whether
    /// or not the craft is under way.
    Speed,
    /// At [`CHEAT_AT`], seat 1 is confirmed an input it never sent.
    Forge,
    /// The race is loaded and welcomed with another seed than the lobby issued.
    Seed,
}

#[cfg(feature = "test-cheats")]
impl Cheat {
    /// The cheat `OAG_TEST_CHEAT` names (`speed`, `forge`, `seed`), else none.
    #[must_use]
    pub fn from_env() -> Self {
        match std::env::var("OAG_TEST_CHEAT").as_deref() {
            Ok("speed") => Self::Speed,
            Ok("forge") => Self::Forge,
            Ok("seed") => Self::Seed,
            _ => Self::None,
        }
    }
}

/// The tick a test cheat starts at: five seconds in.
#[cfg(feature = "test-cheats")]
pub const CHEAT_AT: u32 = 300;

impl Host {
    /// A host for `race`, already prepared ([`crate::race::prepare`]), seating
    /// `params.people` people.
    #[must_use]
    pub fn new(mut race: Box<Race>, params: RaceParams) -> Self {
        let fingerprint = crate::race::fingerprint(&race, &params);
        // The first tick would learn the plans, seconds of it on a slow core, and a race
        // process that says nothing for `QUIET_TIMEOUT` is stopped as hung. Here it is still
        // loading, which has its own, long limit.
        race.core.ensure_speed_plans();
        let circuit = race.core.sim.circuit_hash();
        let rules = race.core.sim.rules_hash();
        let vacant = params.series.as_ref().map_or(0, |series| series.absent);
        let people = usize::from(params.people).clamp(1, MAX_PLAYERS);
        Self {
            race,
            params,
            fingerprint,
            circuit,
            rules,
            seats: (0..people).map(|_| None).collect(),
            joining: Vec::new(),
            hello_timeout: HELLO_TIMEOUT,
            reload_grace: RELOAD_GRACE,
            refusals: LogLimit::default(),
            history: Vec::new(),
            stirred_at: 0,
            state: None,
            phase: Phase::Lobby,
            vacant,
            expected: Vec::new(),
            own_seat: None,
            stop_reason: crate::ended::HOST_STOPPED,
            #[cfg(not(target_arch = "wasm32"))]
            fair: None,
            #[cfg(feature = "test-cheats")]
            cheat: Cheat::None,
        }
    }

    /// Makes this a player host's race: it signs a checkpoint of the confirmed records once a
    /// second with `key`, and takes a seat's inputs only signed by that seat's key in
    /// `seat_keys` (a zero key takes them unsigned), noting each applied one's datagram in
    /// `ledger` to show the lobby on a challenge.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn sign_with(
        &mut self,
        key: std::sync::Arc<crate::online::hostkey::PlayerKey>,
        seat_keys: Vec<[u8; 32]>,
        ledger: crate::fair::SharedLedger,
    ) {
        let params = crate::fair::params_hash(&self.params);
        self.fair = Some(Fair {
            key,
            params,
            chain: crate::fair::Chain::new(&params, self.fingerprint, self.circuit),
            seat_keys,
            ledger,
        });
    }

    /// Makes this host commit `cheat` (tests only).
    #[cfg(feature = "test-cheats")]
    pub fn set_cheat(&mut self, cheat: Cheat) {
        self.cheat = cheat;
    }

    /// What the seats are told when whoever runs this host stops it ([`crate::serve::run`]).
    #[must_use]
    pub fn stop_reason(&self) -> &'static str {
        self.stop_reason
    }

    /// Replaces [`Self::stop_reason`]: a player's machine says its player left.
    pub fn set_stop_reason(&mut self, reason: &'static str) {
        self.stop_reason = reason;
    }

    /// Seats only the people a lobby named: `seats[i]` is the (name, token) of seat `i`,
    /// and a hello is seated where its token says whatever order the clients arrive in.
    /// A hello without a listed token is refused by name.
    pub fn expect_seats(&mut self, seats: Vec<(String, String)>) {
        self.seats = (0..seats.len().clamp(1, MAX_PLAYERS))
            .map(|_| None)
            .collect();
        self.expected = seats;
    }

    /// The tick-0 hash every client must reproduce.
    #[must_use]
    pub fn fingerprint(&self) -> u64 {
        self.fingerprint
    }

    /// The race, for the server's log.
    #[must_use]
    pub fn race(&self) -> &Race {
        &self.race
    }

    /// Where the race is.
    #[must_use]
    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// The next tick to run.
    #[must_use]
    pub fn tick_number(&self) -> u32 {
        u32::try_from(self.history.len()).unwrap_or(u32::MAX)
    }

    /// The confirmed ticks so far, index = tick.
    #[must_use]
    pub fn history(&self) -> &[TickRecord] {
        &self.history
    }

    /// How many inputs are buffered for `slot`'s future ticks.
    #[must_use]
    pub fn buffered_inputs(&self, slot: usize) -> usize {
        self.seats
            .get(slot)
            .and_then(Option::as_ref)
            .map_or(0, |seat| seat.inputs.len())
    }

    /// A new connection. It is seated when its hello arrives.
    pub fn join(&mut self, link: Box<dyn Link>) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(net) = link.peer_ip().map(subnet) {
            let held = self
                .joining
                .iter()
                .filter(|(other, _)| other.peer_ip().map(subnet) == Some(net))
                .count();
            if held >= MAX_JOINING_PER_ADDRESS {
                return;
            }
        }
        if self.joining.len() >= MAX_JOINING {
            self.joining.remove(0);
        }
        self.joining.push((link, Instant::now()));
    }

    /// Connections that have not yet said hello.
    #[must_use]
    pub fn joining(&self) -> usize {
        self.joining.len()
    }

    /// Sets the grace a returning seat has to load and catch up ([`RELOAD_GRACE`]).
    pub fn set_reload_grace(&mut self, grace: Duration) {
        self.reload_grace = grace;
    }

    /// Sets how long a connection may stay silent before its hello ([`HELLO_TIMEOUT`]).
    pub fn set_hello_timeout(&mut self, timeout: Duration) {
        self.hello_timeout = timeout;
    }

    /// Whether every seat has joined and loaded the race.
    #[must_use]
    pub fn all_ready(&self) -> bool {
        self.seats.iter().enumerate().all(|(slot, seat)| {
            seat_is(self.vacant, slot) || seat.as_ref().is_some_and(|seat| seat.ready)
        })
    }

    /// This host's own player sits in `slot`: the race waits for them or fails.
    pub fn keep_seat(&mut self, slot: usize) {
        self.own_seat = Some(slot);
    }

    /// Gives up the seats nobody came to, so the race starts without them: it waits for a
    /// person only so long. A game still loading for one is told before its link goes.
    pub fn vacate_missing(&mut self) {
        for (slot, seat) in self.seats.iter_mut().enumerate().take(8) {
            if !seat.as_ref().is_some_and(|seat| seat.ready) {
                self.vacant |= 1 << slot;
                if let Some(mut gone) = seat.take() {
                    gone.link.send_control(&Control::Reject {
                        reason: crate::ended::STARTED.into(),
                    });
                }
            }
        }
    }

    /// Whether all that holds the start is seats whose link has gone before they loaded, with
    /// somebody still here who has: a seat never come to, or still loading, is not such a one.
    #[must_use]
    pub fn waits_only_for_the_gone(&self) -> bool {
        let (mut here, mut gone) = (false, false);
        for (slot, seat) in self.seats.iter().enumerate() {
            if seat_is(self.vacant, slot) {
                continue;
            }
            match seat {
                Some(seat) if seat.ready => here |= seat.left.is_none(),
                Some(seat) if seat.left.is_some() => gone = true,
                _ => return false,
            }
        }
        here && gone
    }

    /// Whether nobody has loaded and every link has gone: each seat was come to, and none is
    /// still here. A seat may yet be taken back.
    #[must_use]
    pub fn left_unloaded_by_all(&self) -> bool {
        let mut gone = false;
        for (slot, seat) in self.seats.iter().enumerate() {
            if seat_is(self.vacant, slot) {
                continue;
            }
            match seat {
                Some(seat) if !seat.ready && seat.left.is_some() => gone = true,
                _ => return false,
            }
        }
        gone
    }

    /// Whether this race is a Tournament's second or later leg.
    #[must_use]
    pub fn later_leg(&self) -> bool {
        self.params.series.as_ref().is_some_and(|s| s.leg > 0)
    }

    /// Whether the race may start without whoever has not loaded it by now: a Tournament's
    /// later leg once anybody has joined, a first race once somebody has loaded and a player
    /// host's own seat is among them.
    #[must_use]
    pub fn may_start_short(&self) -> bool {
        let ready = |seat: &Option<Seat>| seat.as_ref().is_some_and(|seat| seat.ready);
        (self.later_leg() && self.seats.iter().any(Option::is_some))
            || (self.seats.iter().any(ready)
                && self
                    .own_seat
                    .is_none_or(|slot| self.seats.get(slot).is_some_and(ready)))
    }

    /// The seats' names, in slot order, `None` for an empty one.
    #[must_use]
    pub fn seat_names(&self) -> Vec<Option<String>> {
        self.seats
            .iter()
            .map(|seat| seat.as_ref().map(|seat| seat.name.clone()))
            .collect()
    }

    /// Reads every link: hellos and readiness in the lobby, inputs and resend
    /// requests while racing.
    pub fn poll(&mut self) {
        self.poll_joining();
        let next = self.tick_number();
        let (fingerprint, rules) = (self.fingerprint, self.rules);
        let mixed = crate::race::mixed(&self.params);
        let racing = self.phase == Phase::Racing;
        let over = self.phase == Phase::Over;
        for (slot, seat) in self.seats.iter_mut().enumerate() {
            let Some(seat) = seat.as_mut() else { continue };
            if seat.left.is_some() {
                continue;
            }
            // Read before the messages are: a goodbye that came ahead of the close is heard.
            let closed = seat.link.closed();
            for _ in 0..CONTROL_PER_POLL {
                let Some(message) = seat.link.recv_control() else {
                    break;
                };
                match message {
                    Ok(Control::Ready {
                        fingerprint: theirs,
                        follows,
                    }) if theirs == if follows { rules } else { fingerprint } => {
                        // Once: a client may say it again as often as it likes.
                        if !seat.ready {
                            log::info!("net: seat {slot} ({}) is ready", seat.name);
                        }
                        seat.ready = true;
                        if follows && !seat.follows {
                            log::info!(
                                "net: seat {slot} ({}) has another copy of the circuit: it takes \
                                 the race's state",
                                seat.name
                            );
                        }
                        seat.follows = follows;
                        if racing {
                            self.stirred_at = next;
                            seat.catching_up = true;
                            seat.heard = Instant::now();
                        }
                        // A person who came back to a running race has missed its start.
                        if racing {
                            seat.link.send_control(&Control::Start { lead_ticks: 0 });
                        }
                    }
                    Ok(Control::Ready {
                        fingerprint: theirs,
                        follows,
                    }) => {
                        let fingerprint = if follows { rules } else { fingerprint };
                        let reason = sentences::start_state_differs(
                            format!("{theirs:#018x}"),
                            format!("{fingerprint:#018x}"),
                        );
                        log::warn!("net: seat {slot} ({}) refused: {reason}", seat.name);
                        seat.link.send_control(&Control::Reject {
                            reason: reason.clone(),
                        });
                        seat.leave_for_good(reason);
                    }
                    Ok(Control::Resend { .. })
                        if seat.resent.is_some_and(|at| at.elapsed() < RESEND_INTERVAL) => {}
                    Ok(Control::Resend { from }) => {
                        seat.resent = Some(Instant::now());
                        send_from(seat.link.as_mut(), &self.history, from as usize);
                        if let Some(state) = self.state.as_ref().filter(|_| mixed || seat.follows) {
                            seat.link.send_control(&Control::State(state.clone()));
                        }
                    }
                    Ok(Control::End { .. }) if over => seat.heard_end = true,
                    Ok(Control::End { reason, .. }) => {
                        log::info!("net: seat {slot} ({}) left: {reason}", seat.name);
                        seat.leave_for_good(reason);
                    }
                    Ok(other) => seat
                        .log
                        .warn(|| format!("net: seat {slot}: unexpected {other:?}")),
                    Err(e) => seat.log.warn(|| format!("net: seat {slot}: {e}")),
                }
            }
            while let Some(message) = seat.link.recv() {
                match message {
                    Ok(datagram @ Datagram::Inputs { seat: from, .. })
                        if usize::from(from) == slot =>
                    {
                        seat.heard = Instant::now();
                        #[cfg(not(target_arch = "wasm32"))]
                        let signed = match self.fair.as_ref() {
                            Some(fair) => match fair.seat_keys.get(slot).filter(|k| **k != [0; 32])
                            {
                                Some(key)
                                    if crate::fair::inputs_signed(
                                        &datagram,
                                        &fair.params,
                                        from,
                                        key,
                                    ) =>
                                {
                                    Some(std::sync::Arc::<[u8]>::from(datagram.encode()))
                                }
                                Some(_) => {
                                    seat.log.warn(|| {
                                        format!(
                                            "net: seat {slot}: an input datagram not signed by \
                                             the seat's key, dropped"
                                        )
                                    });
                                    continue;
                                }
                                None => None,
                            },
                            None => None,
                        };
                        #[cfg(target_arch = "wasm32")]
                        let signed = None::<std::sync::Arc<[u8]>>;
                        let Datagram::Inputs { first, inputs, .. } = datagram else {
                            continue;
                        };
                        for (i, held) in inputs.into_iter().enumerate() {
                            let tick = first.saturating_add(u32::try_from(i).unwrap_or(u32::MAX));
                            // Only an input still in time shows a returning seat has caught up:
                            // its first ones are for ticks long run, sent before it resimulates.
                            seat.catching_up &= tick < next;
                            if tick < next {
                                // Already run, or already counted late.
                                if seat.newest.is_none_or(|newest| tick > newest) {
                                    seat.counts.late += 1;
                                    seat.newest = Some(tick);
                                }
                                continue;
                            }
                            if tick - next >= MAX_INPUT_AHEAD {
                                continue;
                            }
                            seat.inputs.insert(tick, held);
                            if let Some(bytes) = &signed {
                                seat.signed.insert(tick, bytes.clone());
                            }
                            seat.newest = Some(seat.newest.map_or(tick, |n| n.max(tick)));
                        }
                    }
                    Ok(other) => seat
                        .log
                        .warn(|| format!("net: seat {slot}: unexpected {other:?}")),
                    Err(e) => seat.log.warn(|| format!("net: seat {slot}: {e}")),
                }
            }
            if let Some(why) = closed.filter(|_| seat.left.is_none()) {
                log::warn!("net: seat {slot} ({}) left: {why}", seat.name);
                // A game that was quit is not coming back; a link that was lost may.
                if seat.link.peer_quit() {
                    seat.leave_for_good(why);
                } else {
                    seat.leave(why);
                }
            }
        }
    }

    fn poll_joining(&mut self) {
        let mut still = Vec::new();
        for (mut link, since) in std::mem::take(&mut self.joining) {
            let Some(message) = link.recv_control() else {
                if link.closed().is_none() && since.elapsed() < self.hello_timeout {
                    still.push((link, since));
                }
                continue;
            };
            let reason = match message {
                Ok(Control::Hello {
                    protocol,
                    name,
                    token,
                    ..
                }) if protocol == PROTOCOL => {
                    // `seat_at` has already sent a refusal its reason by name.
                    let placed = if self.expected.is_empty() {
                        self.seat(link, name)
                    } else if let Some(slot) = self
                        .expected
                        .iter()
                        .position(|(_, wanted)| !token.is_empty() && *wanted == token)
                    {
                        let name = self.expected[slot].0.clone();
                        if self.seat_has_left(slot) || self.seat_is_held_by_a_dead_link(slot) {
                            self.reseat(slot, link)
                        } else {
                            self.seat_at(Some(slot), link, name)
                        }
                    } else {
                        link.send_control(&Control::Reject {
                            reason: sentences::NOT_NAMED.into(),
                        });
                        Err("unknown seat token".to_string())
                    };
                    if let Err(why) = placed {
                        self.refusals
                            .warn(|| format!("net: refused a connection: {why}"));
                    }
                    continue;
                }
                Ok(Control::Hello { protocol, .. }) => {
                    sentences::server_protocol(PROTOCOL, protocol)
                }
                Ok(other) => sentences::expected_hello(format!("{other:?}")),
                Err(e) => format!("{e}"),
            };
            self.refusals
                .warn(|| format!("net: refused a connection: {reason}"));
            link.send_control(&Control::Reject { reason });
        }
        self.joining = still;
    }

    /// Seats `link`, whose hello (`name`) the caller has already read, in the first empty
    /// seat and welcomes it. A lobby that holds its welcomes until the head count is known
    /// ([`crate::lobby::Lobby`]) seats through this; [`Self::poll`] does the same for a link
    /// that says hello to the host itself. A link that cannot be seated is sent a reject
    /// naming why, and `Err` says the same.
    ///
    /// # Errors
    ///
    /// The race has started, or every seat is taken.
    pub fn seat(&mut self, link: Box<dyn Link>, name: String) -> Result<usize, String> {
        self.seat_at(None, link, name)
    }

    /// [`Self::seat`] into `slot` when given (it must be empty), else the first empty one.
    ///
    /// # Errors
    ///
    /// The race has started, or the seat is taken.
    pub fn seat_at(
        &mut self,
        slot: Option<usize>,
        mut link: Box<dyn Link>,
        name: String,
    ) -> Result<usize, String> {
        let free = match slot {
            Some(slot) => self
                .seats
                .get(slot)
                .is_some_and(Option::is_none)
                .then_some(slot),
            None => self
                .seats
                .iter()
                .enumerate()
                .position(|(slot, seat)| seat.is_none() && !seat_is(self.vacant, slot)),
        };
        let reason = match free {
            Some(slot) if self.phase == Phase::Lobby => {
                log::info!("net: {name:?} takes seat {slot}");
                link.send_control(&Control::Welcome {
                    seat: u8::try_from(slot).unwrap_or(0),
                    params: self.params.clone(),
                    fingerprint: self.fingerprint,
                    circuit: self.circuit,
                    rules: self.rules,
                });
                self.seats[slot] = Some(Seat {
                    link,
                    name,
                    ready: false,
                    inputs: BTreeMap::new(),
                    signed: BTreeMap::new(),
                    last: Held::default(),
                    anchor: Held::default(),
                    edges: Input::new(),
                    newest: None,
                    left: None,
                    left_at: None,
                    heard: Instant::now(),
                    catching_up: false,
                    follows: false,
                    resent: None,
                    heard_end: false,
                    log: LogLimit::default(),
                    counts: SeatCounts::default(),
                });
                return Ok(slot);
            }
            Some(_) => crate::ended::STARTED.to_string(),
            None => sentences::EVERY_SEAT_TAKEN.to_string(),
        };
        link.send_control(&Control::Reject {
            reason: reason.clone(),
        });
        Err(reason)
    }

    /// Whether seat `slot` was taken and its person has since left, in a race that is loading
    /// or running.
    fn seat_has_left(&self, slot: usize) -> bool {
        self.phase != Phase::Over
            && self
                .seats
                .get(slot)
                .and_then(Option::as_ref)
                .is_some_and(|seat| seat.left.is_some())
    }

    /// Whether seat `slot` is taken in a race that is not over and has not been given up, so a
    /// token arriving for it is its person coming back before the host noticed the old link was
    /// dead (a killed game sends no close frame; [`Self::drop_silent`] waits seconds, QUIC's
    /// idle timeout longer). The token is the proof of who it is, so the new link replaces the
    /// old one; the race never saw the seat leave.
    fn seat_is_held_by_a_dead_link(&self, slot: usize) -> bool {
        self.phase != Phase::Over
            && self
                .seats
                .get(slot)
                .and_then(Option::as_ref)
                .is_some_and(|seat| seat.left.is_none())
    }

    /// Seats a returning person's new `link` in seat `slot`, which they left (or whose old
    /// link is still held, [`Self::seat_is_held_by_a_dead_link`]): the welcome
    /// again, then the seat counts as present from the next tick ([`TickRecord::retired`]
    /// clears and the craft is handed back). The seat keeps its held input and edge state, so
    /// the press and release edges go on from where the person's last input left them; what
    /// was buffered or counted as late for the gap is dropped. The client asks for the ticks
    /// it lacks ([`Control::Resend`]) and says it is ready, which is answered with the start.
    fn reseat(&mut self, slot: usize, mut link: Box<dyn Link>) -> Result<usize, String> {
        let Some(seat) = self.seats.get_mut(slot).and_then(Option::as_mut) else {
            return Err(sentences::EVERY_SEAT_TAKEN.to_string());
        };
        log::info!("net: {:?} returns to seat {slot}", seat.name);
        link.send_control(&Control::Welcome {
            seat: u8::try_from(slot).unwrap_or(0),
            params: self.params.clone(),
            fingerprint: self.fingerprint,
            circuit: self.circuit,
            rules: self.rules,
        });
        seat.link = link;
        seat.left = None;
        seat.left_at = None;
        seat.ready = false;
        seat.catching_up = false;
        seat.inputs.clear();
        seat.signed.clear();
        seat.newest = None;
        seat.heard = Instant::now();
        seat.resent = None;
        self.stirred_at = self.tick_number();
        Ok(slot)
    }

    /// Tells every seat the race clock starts; the first [`Self::tick`] should run
    /// `lead_ticks` ticks from now.
    pub fn start(&mut self, lead_ticks: u16) {
        for seat in self.seats.iter_mut().flatten() {
            seat.heard = Instant::now();
            seat.link.send_control(&Control::Start { lead_ticks });
        }
        self.phase = Phase::Racing;
    }

    /// Runs one authoritative tick and sends every seat the confirmed record.
    pub fn tick(&mut self) {
        let tick = self.tick_number();
        let mut inputs = PlayerInputs::none();
        let mut applied = Vec::with_capacity(self.seats.len());
        for (slot, seat) in self.seats.iter_mut().enumerate() {
            let held = match seat.as_mut() {
                Some(seat) => {
                    seat.inputs.retain(|&t, _| t >= tick);
                    seat.signed.retain(|&t, _| t >= tick);
                    if let Some(held) = seat.inputs.remove(&tick) {
                        seat.counts.fresh += 1;
                        seat.last = held;
                        let signed = seat.signed.remove(&tick);
                        #[cfg(not(target_arch = "wasm32"))]
                        if let (Some(fair), Some(bytes)) = (self.fair.as_ref(), signed)
                            && let Ok(mut ledger) = fair.ledger.lock()
                        {
                            ledger.applied(slot, tick, bytes);
                        }
                        #[cfg(target_arch = "wasm32")]
                        drop(signed);
                    } else {
                        seat.counts.repeated += 1;
                    }
                    #[cfg(feature = "test-cheats")]
                    if self.cheat == Cheat::Forge && slot == 1 && tick == CHEAT_AT {
                        let mut forged = seat.last;
                        forged.buttons ^= oag_gameplay::input::Button::Square.bit();
                        forged.stick_x = if forged.stick_x > 0.0 { -0.75 } else { 0.75 };
                        let snapshot = forged.snapshot(&mut seat.edges);
                        inputs.set(slot, snapshot);
                        applied.push(forged);
                        continue;
                    }
                    seat.counts.lead = seat
                        .newest
                        .map_or(-1, |newest| i64::from(newest) - i64::from(tick))
                        .clamp(i64::from(i32::MIN), i64::from(i32::MAX))
                        as i32;
                    if stirred(&seat.anchor, &seat.last) {
                        seat.anchor = seat.last;
                        self.stirred_at = tick;
                    }
                    let snapshot = seat.last.snapshot(&mut seat.edges);
                    inputs.set(slot, snapshot);
                    seat.last
                }
                None => Held::default(),
            };
            applied.push(held);
        }
        let retired = self.retired_mask();
        crate::race::presence(&mut self.race, retired);
        self.race.tick_sim_only(&inputs);
        #[cfg(feature = "test-cheats")]
        if self.cheat == Cheat::Speed && tick >= CHEAT_AT {
            self.race.core.sim.world.ships[0].physics.body.position.z += 0.05;
        }
        self.history.push(TickRecord {
            hash: self.race.core.sim.state_hash(),
            inputs: applied,
            retired,
        });
        let wanted = crate::race::mixed(&self.params)
            || self.seats.iter().flatten().any(|seat| seat.follows);
        self.state = wanted.then(|| State {
            tick: self.tick_number(),
            part: 0,
            parts: 1,
            bytes: self.race.core.sim.server_state(),
        });
        self.broadcast();
        #[cfg(not(target_arch = "wasm32"))]
        self.checkpoint(false);
    }

    /// Folds the newest record into the chain and, once a second (or `now`), sends every seat
    /// the signed checkpoint: a player host's word on the records it sent.
    #[cfg(not(target_arch = "wasm32"))]
    fn checkpoint(&mut self, now: bool) {
        let Some(fair) = self.fair.as_mut() else {
            return;
        };
        for record in self.history.iter().skip(fair.chain.ticks() as usize) {
            fair.chain.push(record);
        }
        if fair.chain.ticks() == 0
            || !(now
                || fair
                    .chain
                    .ticks()
                    .is_multiple_of(crate::fair::CHECKPOINT_EVERY))
        {
            return;
        }
        let signed = crate::fair::Checkpoint::sign(&fair.key, &fair.params, &fair.chain);
        let message = Control::Checkpoint {
            ticks: signed.ticks,
            chain: signed.chain,
            signature: signed.signature,
        };
        for seat in self.seats.iter_mut().flatten() {
            if seat.left.is_none() {
                seat.link.send_control(&message);
            }
        }
    }

    /// The seats whose person is away now, as [`TickRecord::retired`] carries them.
    fn retired_mask(&self) -> u8 {
        self.vacant
            | self
                .seats
                .iter()
                .enumerate()
                .take(8)
                .filter(|(_, seat)| seat.as_ref().is_some_and(|seat| seat.left.is_some()))
                .fold(0, |mask, (slot, _)| mask | 1 << slot)
    }

    fn broadcast(&mut self) {
        let mixed = crate::race::mixed(&self.params);
        let people = self.seats.len();
        let next = self.tick_number();
        for seat in self.seats.iter_mut().flatten() {
            if seat.left.is_some() {
                continue;
            }
            let room = seat.link.max_datagram().saturating_sub(16);
            let fit = (room / Confirmed::record_bytes(people)).clamp(1, REDUNDANCY);
            let first = self.history.len().saturating_sub(fit);
            let lead = seat
                .newest
                .map_or(-1, |newest| i64::from(newest) - i64::from(next))
                .clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16;
            seat.link.send(&Datagram::Confirmed {
                lead,
                confirmed: Confirmed {
                    first: u32::try_from(first).unwrap_or(u32::MAX),
                    ticks: self.history[first..].to_vec(),
                },
            });
            if let Some(state) = self.state.as_ref().filter(|_| mixed || seat.follows) {
                let room = room.saturating_sub(State::HEADER).max(1);
                let parts = state.bytes.len().div_ceil(room);
                for (part, bytes) in state.bytes.chunks(room).enumerate() {
                    seat.link.send(&Datagram::State(State {
                        tick: state.tick,
                        part: u8::try_from(part).unwrap_or(u8::MAX),
                        parts: u8::try_from(parts).unwrap_or(u8::MAX),
                        bytes: bytes.to_vec(),
                    }));
                }
            }
        }
    }

    /// Retires every seat nothing has arrived from for `after` while the race runs: a vanished
    /// player (no close frame) would otherwise hold the seat until QUIC's 30 s idle timeout.
    /// Returns how many were retired. Chosen, not measured.
    ///
    /// **A seat a lobby gave a token is retired without a word**: its person redials once the
    /// silence reaches them ([`crate::redial::REDIAL_AFTER`]) and takes it back. A seat with no
    /// token cannot be taken back, so its person is told the race is over for them.
    pub fn drop_silent(&mut self, after: Duration) -> usize {
        let told = self.expected.is_empty();
        let mut dropped = 0;
        for (slot, seat) in self.seats.iter_mut().enumerate() {
            let Some(seat) = seat.as_mut() else { continue };
            // A person who came back is loading the race again, then resimulating what it missed,
            // and sends no input until that is done: longer than the silence a flying seat may
            // keep on a slow machine. The grace runs from reseat, then from Ready, to the first
            // input, and is capped by `RELOAD_GRACE` each time.
            let allowed = if seat.ready && !seat.catching_up {
                after
            } else {
                after.max(self.reload_grace)
            };
            if seat.left.is_none() && seat.heard.elapsed() > allowed {
                let why = format!("no input for {after:?}");
                log::warn!("net: seat {slot} ({}) left: {why}", seat.name);
                // Told, so a player who only stalled is taken back to the menus rather than left
                // watching a race that no longer moves for them.
                if told {
                    seat.link.send_control(&Control::End {
                        reason: format!("you were dropped from the race: {why}"),
                        board: Board::default(),
                    });
                }
                seat.leave(why);
                dropped += 1;
            }
        }
        dropped
    }

    /// Whether every person's craft has finished ([`RaceSim::finished`](oag_raceplay::RaceSim::finished)),
    /// with nobody still due back ([`Self::awaits_a_return`]).
    ///
    /// Never while seats exist and every one has left: a retired seat is flown by the AI, so
    /// the check over person-flown craft would hold vacuously and end the race before
    /// [`SEAT_GRACE`] gave anyone the time to come back. [`Self::deserted`] ends that race.
    #[must_use]
    pub fn finished(&self) -> bool {
        let mut seated = self.seats.iter().flatten().peekable();
        let everyone_away = seated.peek().is_some() && seated.all(|seat| seat.left.is_some());
        !everyone_away && !self.awaits_a_return() && self.race.core.sim.finished()
    }

    /// Whether no person's input has stirred for `ticks` ticks and nobody is still due back
    /// ([`Self::awaits_a_return`]): a race nobody plays.
    #[must_use]
    pub fn idle(&self, ticks: u32) -> bool {
        self.tick_number().saturating_sub(self.stirred_at) >= ticks && !self.awaits_a_return()
    }

    /// Whether a person whose craft has not finished lost their link less than [`SEAT_GRACE`]
    /// ago and can take the seat back. Only a seat a lobby gave a token can be.
    fn awaits_a_return(&self) -> bool {
        !self.expected.is_empty()
            && self.seats.iter().enumerate().any(|(slot, seat)| {
                seat.as_ref()
                    .is_some_and(|seat| seat.left_at.is_some_and(|at| at.elapsed() < SEAT_GRACE))
                    && !self.race.core.sim.world.race[slot].finished
            })
    }

    /// Whether a seat that was seated has left (a refused or closed connection, an end).
    #[must_use]
    pub fn departed(&self) -> bool {
        self.seats.iter().flatten().any(|seat| seat.left.is_some())
    }

    /// Whether every seat has left and none has been away for less than [`SEAT_GRACE`], the
    /// time a person has to return.
    #[must_use]
    pub fn deserted(&self) -> bool {
        self.seats.iter().all(|seat| {
            seat.as_ref().is_none_or(|seat| {
                seat.left.is_some() && seat.left_at.is_some_and(|at| at.elapsed() >= SEAT_GRACE)
            })
        })
    }

    /// Tells every seat the race is over, after every confirmed tick its client can still lack,
    /// on the reliable stream: this host goes soon after ([`crate::serve`]), so nothing can be
    /// asked for again. A client runs at most [`MAX_WINDOW`] ahead of what it has confirmed, so its
    /// newest input bounds where it is; a seat that sent none gets the whole race
    /// (`docs/networking/server-roadmap.md`, "The end of a race reaches a client far behind").
    pub fn end(&mut self, reason: &str) {
        let board = self.board();
        // A server gone before it has said the result: its clients end with no board
        // (tests only).
        #[cfg(feature = "test-cheats")]
        let board = match std::env::var_os("OAG_TEST_NO_BOARD") {
            Some(_) => Board::default(),
            None => board,
        };
        #[cfg(not(target_arch = "wasm32"))]
        let last = self
            .fair
            .as_ref()
            .map(|fair| crate::fair::Checkpoint::sign(&fair.key, &fair.params, &fair.chain));
        let mixed = crate::race::mixed(&self.params);
        for seat in self.seats.iter_mut().flatten() {
            let confirmed = seat
                .newest
                .map_or(0, |newest| newest.saturating_sub(CONFIRMED_BEHIND_INPUT));
            send_from(seat.link.as_mut(), &self.history, confirmed as usize);
            if let Some(state) = self.state.as_ref().filter(|_| mixed || seat.follows) {
                seat.link.send_control(&Control::State(state.clone()));
            }
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(last) = last {
                seat.link.send_control(&Control::Checkpoint {
                    ticks: last.ticks,
                    chain: last.chain,
                    signature: last.signature,
                });
            }
            seat.link.send_control(&Control::End {
                reason: reason.to_string(),
                board: board.clone(),
            });
        }
        self.phase = Phase::Over;
    }

    /// Whether everybody still connected has said they heard the end ([`Self::end`]).
    #[must_use]
    pub fn all_heard_the_end(&self) -> bool {
        self.seats
            .iter()
            .flatten()
            .all(|seat| seat.heard_end || seat.left.is_some())
    }

    /// The seats whose person is gone with their craft unfinished, one bit a seat.
    fn left_unfinished(&self) -> u8 {
        let finished = |slot: usize| self.race.core.sim.world.race[slot].finished;
        self.seats
            .iter()
            .enumerate()
            .take(8)
            .filter(|(slot, seat)| {
                seat.as_ref().is_some_and(|seat| seat.left.is_some()) && !finished(*slot)
            })
            .fold(0, |mask, (slot, _)| mask | 1 << slot)
    }

    /// The race's final board with the people's names, empty before the race has a result.
    #[must_use]
    pub fn board(&self) -> Board {
        let mut board = crate::race::final_board(&self.race, &self.seat_names());
        if let Some(series) = &self.params.series {
            series.score(&mut board, self.vacant | self.left_unfinished());
        }
        board
    }

    /// The counters of the link of `slot`'s person ([`Link::path`]).
    #[must_use]
    pub fn path(&self, slot: usize) -> Option<crate::stats::PathStats> {
        self.seats.get(slot)?.as_ref()?.link.path()
    }

    /// Each seat's counts since the last call, and resets them.
    pub fn take_counts(&mut self) -> Vec<Option<SeatCounts>> {
        self.seats
            .iter_mut()
            .map(|seat| {
                seat.as_mut().map(|seat| {
                    let counts = seat.counts;
                    seat.counts = SeatCounts {
                        lead: counts.lead,
                        ..SeatCounts::default()
                    };
                    counts
                })
            })
            .collect()
    }
}

/// Sends the confirmed ticks of `history` from tick `from` on, in order on the reliable stream.
fn send_from(link: &mut dyn Link, history: &[TickRecord], from: usize) {
    let ticks = history.get(from..).unwrap_or(&[]);
    for (n, chunk) in ticks.chunks(RESEND_CHUNK).enumerate() {
        link.send_control(&Control::Ticks(Confirmed {
            first: u32::try_from(from + n * RESEND_CHUNK).unwrap_or(u32::MAX),
            ticks: chunk.to_vec(),
        }));
    }
}

impl std::fmt::Debug for Host {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Host")
            .field("phase", &self.phase)
            .field("tick", &self.tick_number())
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for Seat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Seat")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
