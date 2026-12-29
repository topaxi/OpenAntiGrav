//! The online lobby as a service: a WebTransport listener, the people who connected, the
//! rooms ([`super::rooms`]) and the races they share the slots of ([`super::race_proc`]).
//!
//! [`Server::poll`] is one non-blocking pass; [`Server::serve`] repeats it. Identity is a
//! chosen name plus a session token this server issues; there are no accounts. A person's
//! lobby link stays open while their race runs (the hand-off tells them where the race is
//! and they open a second link there), so the lobby can push the queue and the end of the
//! race, and everyone is back in their room when it ends. Chosen, not measured.

use crate::sentences;
use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};

use anyhow::Result;
use std::time::SystemTime;
use web_time::{Duration, Instant};

use super::hostkey;
use super::moderation::{BanFile, subnet};
use super::race_proc::{Handle, Runner, Status};
use super::rooms::{ClientId, Config as RoomsConfig, Launch, Rooms, names};
use super::visits::{End, Played, Racing, Turned, Visits};
use crate::limits::{Budget, LogLimit};
use crate::link::Link;
use crate::online::notes;
use crate::wire::online::{Edition, Message, PathMessage, RaceJob, Refusal};
use crate::wire::{Control, PROTOCOL};
use crate::wt::{CertificateFiles, Identity, LinkLimits, Listener, WtLink};

/// How long a new connection has to say hello. Chosen.
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
use crate::host::SEAT_GRACE;

/// Connections the lobby keeps at once, joining or joined, by default. Chosen: 16 addresses are
/// needed to fill it, and 256 that each make it hold all they can were measured at 348 MB, inside
/// a 1 GB host with the race beside them (`docs/networking/server-roadmap.md`, "What a stranger
/// costs before the session").
pub const MAX_CONNECTIONS: usize = 256;

/// Connections one address may hold at once, by default. Chosen: a household or a LAN party
/// behind one NAT, with room for a full race of twelve to reconnect.
pub const MAX_PER_ADDRESS: usize = 16;

/// Lobby messages one person's link is read for each second: the most a client sends is one
/// report part a frame. Past it they wait on the link, which holds four and then stops the
/// sender, so nothing is lost. Chosen.
pub const MESSAGE_RATE: u32 = 60;

/// The messages a quiet link may then have read at once. Chosen: two seconds' worth.
pub const MESSAGE_BURST: u32 = 120;

/// Lines a second about people coming and going, and how many may come at once. A stranger
/// who reconnects in a loop sets their number, and the log file is pruned only at a start.
/// Chosen.
const CHATTER_RATE: u32 = 4;
const CHATTER_BURST: u32 = 32;

mod closing;
mod hosting;
mod paths;
mod referee;
mod report;
use hosting::HostRec;
pub use hosting::{HOST_ASK_INTERVAL, MAX_HOSTED_PER_ADDRESS, MAX_HOSTED_ROOMS, MAX_PROBES};
pub use paths::{
    JOIN_BURST, MAX_REHEARSALS, MAX_TRIES, PATH_RESERVE, PATH_RESERVE_PER_ADDRESS, ROOM_JOIN_BURST,
    SEAT_BURST,
};
pub use referee::{CHALLENGE_TIMEOUT, JUDGE_TIME, MAX_ASSEMBLING, MAX_HELD_BYTES, Ruling};

/// What the service is built from.
#[derive(Debug, Clone)]
pub struct Config {
    /// Where the lobby listens.
    pub listen: SocketAddr,
    /// More names the certificate is valid for.
    pub cert_names: Vec<String>,
    /// The rooms' rules and the titles served.
    pub rooms: RoomsConfig,
    /// Connections held at once; the next is refused by name ([`MAX_CONNECTIONS`]).
    pub max_connections: usize,
    /// Connections one address may hold at once ([`MAX_PER_ADDRESS`]).
    pub max_per_address: usize,
    /// The ban list for players who host ([`super::moderation`]), if the operator keeps one.
    pub ban_file: Option<std::path::PathBuf>,
}

struct Pending {
    link: WtLink,
    since: Instant,
    /// The refusal of a connection past the lobby's limits ([`PATH_RESERVE`]): it may ask for
    /// the way to a race and nothing else.
    full: Option<String>,
}

impl Pending {
    fn new(link: WtLink) -> Self {
        Self {
            link,
            since: Instant::now(),
            full: None,
        }
    }
}

struct Connected {
    link: Box<dyn Link>,
    ip: IpAddr,
    /// How fast this person's messages are read ([`MESSAGE_RATE`]).
    budget: Budget,
    token: String,
    /// When the link was first seen closed, for a person held by `SEAT_GRACE`.
    dropped: Option<Instant>,
    /// When this connection last asked to host.
    host_asked: Option<Instant>,
    /// The player's public key its hello named, all zero for none.
    key: [u8; 32],
}

struct Running {
    room: u32,
    handle: Box<dyn Handle>,
    /// `(client, name, seat token)` by seat.
    seats: Vec<(ClientId, String, String)>,
    /// Where the race listens once it is up: what a hand-off carries.
    up: Option<(u16, [u8; 32])>,
    handed_off: bool,
    /// `crate::fair::params_hash` of the job: what a hand-off carries.
    params: [u8; 32],
    /// The race's title, and when it was brought up, for the status file.
    title: String,
    since: Instant,
    /// For the day's counts: what it plays, and its count once it came up.
    played: Played,
    counted: Option<Racing>,
}

fn message_budget() -> Budget {
    Budget::new(MESSAGE_RATE, MESSAGE_BURST, Instant::now())
}

/// What a banned address is told.
fn banned_text(refused: &super::moderation::Refused<'_>) -> String {
    sentences::may_not_use(refused)
}

/// The lobby service.
pub struct Server {
    listener: Listener,
    rooms: Rooms,
    joining: Vec<Pending>,
    clients: BTreeMap<ClientId, Connected>,
    runner: Box<dyn Runner>,
    /// The race of each race slot.
    races: Vec<Option<Running>>,
    next_client: ClientId,
    started: Instant,
    max_connections: usize,
    max_per_address: usize,
    /// Every offered port reads as closed, so a test on one machine hosts through the router.
    #[cfg(feature = "test-cheats")]
    ports_closed: bool,
    /// Each race's seed is drawn at its launch, a player-hosted one's too ([`RoomsConfig::seed`] is `None`).
    draws_seeds: bool,
    /// One warning a second about refused connections.
    refusals: LogLimit,
    /// One warning a second about messages that do not parse, and one line a second about
    /// refused hosts, whoever sends them: a limit per person ends with their connection.
    complaints: LogLimit,
    host_refusals: LogLimit,
    /// How many lines about people coming and going are written ([`CHATTER_RATE`]).
    chatter: Budget,
    /// The players whose machines run a listed room's race, by client.
    hosts: BTreeMap<ClientId, hosting::HostRec>,
    /// Offered ports being checked.
    probes: Vec<hosting::Probe>,
    /// Hosts whose port did not answer, showing a way through their router.
    openings: Vec<paths::Opening>,
    /// Guests finding out whether they can reach the host of the room they joined.
    trials: BTreeMap<ClientId, paths::Trial>,
    /// How often each address or /64 may join a room whose host is reached through its router.
    join_budgets: BTreeMap<IpAddr, Budget>,
    /// Where hosts were reached through their router, and when.
    punched: BTreeMap<SocketAddr, Instant>,
    /// The player-hosted races under way, by room.
    hosted: BTreeMap<u32, hosting::HostedRace>,
    bans: BanFile,
    /// What is counted each day.
    visits: Visits,
    /// Reports against player hosts, and their judging.
    referee: referee::Referee,
}

/// A seed from the system's random source.
pub fn random_seed() -> u64 {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; 8];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .expect("the system's random source works");
    u64::from_le_bytes(bytes)
}

/// A fresh 128-bit token, hex.
fn token() -> String {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; 16];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .expect("the system's random source works");
    crate::wt::hex(&bytes)
}

impl Server {
    /// Binds the lobby and mints its certificate.
    ///
    /// # Errors
    ///
    /// The address could not be bound.
    pub fn bind(config: Config, runner: Box<dyn Runner>) -> Result<Self> {
        let identity = Identity::self_signed(&config.cert_names)?;
        let listener = Listener::bind(config.listen, &identity, LinkLimits::LOBBY)?;
        Ok(Self::on(listener, config, runner))
    }

    /// Binds the lobby with an operator's certificate, read again when its files change
    /// ([`Config::cert_names`] is unused: the files name the server).
    ///
    /// # Errors
    ///
    /// The files cannot be used, or the address could not be bound.
    pub fn bind_with_certificate(
        config: Config,
        files: CertificateFiles,
        runner: Box<dyn Runner>,
    ) -> Result<Self> {
        let listener = Listener::bind_with_files(config.listen, files, LinkLimits::LOBBY)?;
        Ok(Self::on(listener, config, runner))
    }

    fn on(listener: Listener, config: Config, runner: Box<dyn Runner>) -> Self {
        let races = (0..config.rooms.race_slots).map(|_| None).collect();
        let draws_seeds = config.rooms.seed.is_none();
        Self {
            listener,
            rooms: Rooms::new(config.rooms),
            joining: Vec::new(),
            clients: BTreeMap::new(),
            runner,
            races,
            next_client: 1,
            started: Instant::now(),
            max_connections: config.max_connections,
            max_per_address: config.max_per_address,
            draws_seeds,
            refusals: LogLimit::default(),
            complaints: LogLimit::default(),
            host_refusals: LogLimit::default(),
            chatter: Budget::new(CHATTER_RATE, CHATTER_BURST, Instant::now()),
            hosts: BTreeMap::new(),
            probes: Vec::new(),
            openings: Vec::new(),
            #[cfg(feature = "test-cheats")]
            ports_closed: false,
            trials: BTreeMap::new(),
            punched: BTreeMap::new(),
            join_budgets: BTreeMap::new(),
            hosted: BTreeMap::new(),
            bans: BanFile::new(config.ban_file),
            visits: Visits::default(),
            referee: referee::Referee::default(),
        }
    }

    /// Keeps the day's counts in `visits` ([`super::visits`]) instead of in memory only.
    pub fn count_into(&mut self, visits: Visits) {
        self.visits = visits;
    }

    /// The day's counts.
    #[must_use]
    pub fn visits(&self) -> &Visits {
        &self.visits
    }

    /// The address the lobby listens on.
    #[must_use]
    pub fn local_addr(&self) -> SocketAddr {
        self.listener.local_addr()
    }

    /// SHA-256 of the lobby's certificate: what a client pins, and what it signs a hosting
    /// offer for.
    #[must_use]
    pub fn cert_hash(&self) -> [u8; 32] {
        self.listener.cert_hash()
    }

    /// The certificate hash as hex.
    #[must_use]
    pub fn cert_hash_hex(&self) -> String {
        crate::wt::hex(&self.cert_hash())
    }

    /// How many people are connected.
    #[must_use]
    pub fn connected(&self) -> usize {
        self.clients.len()
    }

    /// The room of the race in the first taken slot, if a slot is taken.
    #[must_use]
    pub fn racing_room(&self) -> Option<u32> {
        self.races.iter().flatten().map(|r| r.room).next()
    }

    /// The rooms whose races are under way, in slot order.
    #[must_use]
    pub fn racing_rooms(&self) -> Vec<u32> {
        self.races.iter().flatten().map(|r| r.room).collect()
    }

    /// One non-blocking pass: new connections, messages, the clock, the race, and the sends.
    pub fn poll(&mut self) {
        self.listener.refresh();
        self.visits.poll(self.clients.len());
        self.accept();
        self.read();
        let now = u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX);
        self.rooms.tick(now);
        self.launch();
        self.watch_races();
        self.watch_hosted();
        self.watch_referee();
        self.count_rooms();
        self.flush();
    }

    fn count_rooms(&mut self) {
        let tally = self.rooms.take_tally();
        self.visits.rooms(tally.opened, tally.closed_without_race);
        self.visits.queue(self.rooms.waiting());
    }

    /// Polls until `stop` says so.
    pub fn serve(&mut self, stop: &dyn Fn() -> bool) {
        while !stop() {
            self.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// A debug line about somebody coming or going, while [`CHATTER_RATE`] allows.
    fn note(&mut self, line: impl FnOnce(&Self) -> String) {
        if self.chatter.take(Instant::now()) {
            log::debug!("{}", line(self));
        }
    }

    fn accept(&mut self) {
        while let Some(mut link) = self.listener.accept() {
            self.note(|_| format!("lobby: connection from {}", link.peer()));
            let ip = link.peer().ip();
            // Before the hello, so a session token cannot take a banned address back in.
            if let Some(refused) = self.bans.bans().address_banned(ip, SystemTime::now()) {
                let text = banned_text(&refused);
                self.refusals
                    .warn(|| format!("lobby: refused {ip}: {text}"));
                self.visits.turned_away(Turned::Banned);
                link.send_lobby(&Message::Rejected {
                    code: Refusal::Banned,
                    text,
                });
                continue;
            }
            let net = subnet(ip);
            let (paths, paths_by_ip) = self.path_links(|peer| subnet(peer.ip()) == net);
            let held = self.joining.len() + self.clients.len() + paths;
            let held_by_ip = self
                .joining
                .iter()
                .filter(|p| subnet(p.link.peer().ip()) == net)
                .count()
                + paths_by_ip
                + self
                    .clients
                    .values()
                    .filter(|c| subnet(c.ip) == net)
                    .count();
            if held >= self.max_connections || held_by_ip >= self.max_per_address {
                let what = if held >= self.max_connections {
                    sentences::connections_held(self.max_connections)
                } else {
                    sentences::connections_from_address(self.max_per_address)
                };
                let reserved = self.joining.iter().filter(|p| p.full.is_some());
                let (all, here) = reserved.fold((0, 0), |(all, here), p| {
                    let ours = subnet(p.link.peer().ip()) == net;
                    (all + 1, here + usize::from(ours))
                });
                if all < PATH_RESERVE && here < PATH_RESERVE_PER_ADDRESS {
                    self.joining.push(Pending {
                        full: Some(what),
                        ..Pending::new(link)
                    });
                } else {
                    self.refuse_full(link, what);
                }
                continue;
            }
            self.joining.push(Pending::new(link));
        }
        for mut pending in std::mem::take(&mut self.joining) {
            let closed = pending.link.closed();
            let Some(bytes) = pending.link.recv_reliable() else {
                if closed.is_none() && pending.since.elapsed() < HELLO_TIMEOUT {
                    self.joining.push(pending);
                }
                continue;
            };
            if let Ok(PathMessage::Open { ticket }) = PathMessage::decode(&bytes) {
                self.path_opened(pending, &ticket);
                continue;
            }
            if let Some(what) = pending.full {
                self.refuse_full(pending.link, what);
                continue;
            }
            match Message::decode(&bytes) {
                Ok(Message::Hello {
                    protocol,
                    name,
                    titles,
                    token,
                    key,
                    proof,
                }) => {
                    if self.rooms.admit(&name, &titles).is_ok() {
                        self.replace_own_session(&pending.link, protocol, &name, &key, &proof);
                    }
                    self.hello(pending.link, protocol, &name, titles, &token, key);
                }
                Ok(_) => {
                    self.visits.turned_away(Turned::Other);
                    let mut link = pending.link;
                    link.send_lobby(&Message::Rejected {
                        code: Refusal::BadName,
                        text: sentences::EXPECTED_LOBBY_HELLO.to_string(),
                    });
                }
                Err(_) if matches!(Control::decode(&bytes), Ok(Control::Hello { .. })) => {
                    self.visits.turned_away(Turned::Other);
                    let mut link = pending.link;
                    link.send_control(&Control::Reject {
                        reason: sentences::THIS_IS_THE_LOBBY.into(),
                    });
                }
                Err(e) => {
                    self.visits.turned_away(Turned::WrongBuild);
                    let mut link = pending.link;
                    link.send_lobby(&Message::Rejected {
                        code: Refusal::Version,
                        text: format!("{e}"),
                    });
                }
            }
        }
    }

    fn refuse_full(&mut self, mut link: WtLink, what: String) {
        let ip = link.peer().ip();
        self.refusals
            .warn(|| format!("lobby: refused {ip}: {what}"));
        self.visits.turned_away(Turned::Full);
        link.send_lobby(&Message::Rejected {
            code: Refusal::Full,
            text: what,
        });
    }

    /// Puts out everyone whose address the ban file now names. A race already running in its
    /// own process is not cut.
    fn drop_banned(&mut self) {
        let now = SystemTime::now();
        let bans = self.bans.bans();
        let banned: Vec<(ClientId, String)> = self
            .clients
            .iter()
            .filter_map(|(id, client)| {
                let refused = bans.address_banned(client.ip, now)?;
                Some((*id, banned_text(&refused)))
            })
            .collect();
        for (id, text) in banned {
            log::info!("lobby: client {id} put out: {text}");
            self.seat_given_up(id);
            self.rooms.disconnect(id);
            if let Some(mut client) = self.clients.remove(&id) {
                client.link.send_lobby(&Message::Rejected {
                    code: Refusal::Banned,
                    text,
                });
            }
        }
    }

    fn hello(
        &mut self,
        mut link: WtLink,
        protocol: u16,
        name: &str,
        titles: Vec<Edition>,
        token_in: &str,
        key: [u8; 32],
    ) {
        // Again here: the ban may have landed while this connection was still silent.
        let ip = link.peer().ip();
        if let Some(refused) = self.bans.bans().address_banned(ip, SystemTime::now()) {
            self.visits.turned_away(Turned::Banned);
            link.send_lobby(&Message::Rejected {
                code: Refusal::Banned,
                text: banned_text(&refused),
            });
            return;
        }
        if protocol != PROTOCOL {
            self.visits.turned_away(Turned::WrongBuild);
            link.send_lobby(&Message::Rejected {
                code: Refusal::Version,
                text: format!("this lobby speaks protocol {PROTOCOL}, you speak {protocol}"),
            });
            return;
        }
        // A session token takes over a session of the same name: a dropped link, a reconnect.
        let taken = (!token_in.is_empty())
            .then(|| {
                self.clients.iter().find_map(|(id, c)| {
                    (c.token == token_in && self.rooms.name(*id) == Some(name.trim()))
                        .then_some(*id)
                })
            })
            .flatten();
        if let Some(id) = taken {
            self.note(|_| format!("lobby: {name:?} took over their session"));
            let ip = link.peer().ip();
            self.clients.insert(
                id,
                Connected {
                    link: Box::new(link),
                    ip,
                    budget: message_budget(),
                    token: token_in.to_string(),
                    dropped: None,
                    host_asked: None,
                    key,
                },
            );
            self.welcome(id);
            self.resend_handoff(id);
            self.resend_hosted_handoff(id);
            return;
        }
        let id = self.next_client;
        match self.rooms.connect(id, name, titles) {
            Err((code, text)) => {
                self.visits.turned_away(match code {
                    Refusal::Version => Turned::WrongBuild,
                    Refusal::Full => Turned::Full,
                    Refusal::Banned => Turned::Banned,
                    _ => Turned::Other,
                });
                link.send_lobby(&Message::Rejected { code, text });
            }
            Ok(()) => {
                self.next_client += 1;
                let ip = link.peer().ip();
                self.rooms.lives_at(id, subnet(ip));
                self.clients.insert(
                    id,
                    Connected {
                        link: Box::new(link),
                        ip,
                        budget: message_budget(),
                        token: token(),
                        dropped: None,
                        host_asked: None,
                        key,
                    },
                );
                self.note(|server| {
                    format!("lobby: {:?} joined as client {id}", server.rooms.name(id))
                });
                self.visits.connection(self.clients.len());
                self.welcome(id);
            }
        }
    }

    /// A person is gone: out of their room and out of the lobby.
    fn drop_client(&mut self, id: ClientId) {
        self.clients.remove(&id);
        self.rooms.disconnect(id);
    }

    /// A player who proves `key` is theirs ends their own earlier session under `name`, so
    /// the hello that follows finds the name free: a relaunched game, or one whose network
    /// went, before the lobby noticed. **Nothing of the old session is inherited** (no room,
    /// no seat, no token); the key alone, which others may know, does nothing.
    fn replace_own_session(
        &mut self,
        link: &WtLink,
        protocol: u16,
        name: &str,
        key: &[u8; 32],
        proof: &[u8; 64],
    ) {
        if protocol != PROTOCOL || *key == [0; 32] {
            return;
        }
        // A banned address is refused by the hello, and takes nobody with it.
        let now = SystemTime::now();
        if self
            .bans
            .bans()
            .address_banned(link.peer().ip(), now)
            .is_some()
        {
            return;
        }
        let wanted = names::fold(name.trim());
        let Some(id) = self.clients.iter().find_map(|(id, c)| {
            let held = self.rooms.name(*id)?;
            (c.key == *key && names::fold(held) == wanted).then_some(*id)
        }) else {
            return;
        };
        let proven = link.channel_binding().is_some_and(|binding| {
            hostkey::signed_by(key, &hostkey::hello_statement(&binding, name), proof)
        });
        if proven {
            self.note(|_| format!("lobby: {name:?} signed in again, their earlier session ends"));
            self.drop_client(id);
        }
    }

    /// A person who took their session over after the hand-off went out gets it again: the
    /// first one went to the link that dropped.
    fn resend_handoff(&mut self, id: ClientId) {
        // Only the race of the room they are in: a seat in a room they left is no way back.
        let room = self.rooms.room_of(id);
        let Some(running) = self.races.iter().flatten().find(|r| {
            Some(r.room) == room && r.handed_off && r.seats.iter().any(|(seat, _, _)| *seat == id)
        }) else {
            return;
        };
        let (Some((port, cert_hash)), Some((_, name, token))) = (
            running.up,
            running.seats.iter().find(|(seat, _, _)| *seat == id),
        ) else {
            return;
        };
        let message = Message::Handoff {
            host: String::new(),
            port,
            cert_hash,
            token: token.clone(),
            name: name.clone(),
            params: running.params,
            host_key: [0; 32],
            punched: false,
        };
        if let Some(client) = self.clients.get_mut(&id) {
            client.link.send_lobby(&message);
        }
    }

    fn welcome(&mut self, id: ClientId) {
        let (Some(client), Some(name)) = (self.clients.get_mut(&id), self.rooms.name(id)) else {
            return;
        };
        let message = Message::Welcome {
            token: client.token.clone(),
            name: name.to_string(),
            titles: self.rooms.titles(),
        };
        client.link.send_lobby(&message);
    }

    fn read(&mut self) {
        let ids: Vec<ClientId> = self.clients.keys().copied().collect();
        for id in ids {
            let mut gone = None;
            let mut incoming = Vec::new();
            if let Some(client) = self.clients.get_mut(&id) {
                gone = client.link.closed();
                while client.budget.has(Instant::now()) {
                    let Some(message) = client.link.recv_lobby() else {
                        break;
                    };
                    client.budget.take(Instant::now());
                    match message {
                        Ok(message) => incoming.push(message),
                        Err(e) => self.complaints.warn(|| format!("lobby: client {id}: {e}")),
                    }
                }
            }
            for message in incoming {
                match message {
                    Message::HostRoom {
                        settings,
                        offer,
                        punch,
                    } => self.host_room(id, settings, offer, punch),
                    Message::JoinRoom { room } => self.join_room(id, room),
                    Message::PathTried { ticket, reached } => {
                        self.path_tried(id, &ticket, reached);
                    }
                    Message::HostUp { room } => self.host_up(id, room),
                    Message::HostOver {
                        room,
                        reason,
                        board,
                    } => self.host_over(id, room, &reason, board),
                    Message::Report {
                        room,
                        part,
                        parts,
                        bytes,
                    } => self.report_part(id, room, part, parts, bytes),
                    Message::InputShown {
                        room,
                        seat,
                        tick,
                        datagram,
                    } => self.input_shown(id, room, seat, tick, &datagram),
                    Message::Leave => {
                        self.seat_given_up(id);
                        self.rooms.handle(id, Message::Leave);
                    }
                    other => self.rooms.handle(id, other),
                }
            }
            if let Some(why) = gone {
                let seated = self
                    .races
                    .iter()
                    .flatten()
                    .any(|r| r.seats.iter().any(|(seat, _, _)| *seat == id))
                    || self.hosted_guest(id);
                // The grace is for a link that was lost: a player who quit is gone at once.
                if let Some(client) = self
                    .clients
                    .get_mut(&id)
                    .filter(|c| seated && !c.link.peer_quit())
                {
                    let since = *client.dropped.get_or_insert_with(Instant::now);
                    if since.elapsed() < SEAT_GRACE {
                        continue;
                    }
                }
                if self.clients.get(&id).is_some_and(|c| !c.link.peer_quit()) {
                    self.hosted_lost(id);
                }
                self.note(|_| format!("lobby: client {id} left: {why}"));
                self.drop_client(id);
            }
        }
    }

    fn launch(&mut self) {
        while let Some(launch) = self.rooms.take_launch() {
            match launch.slot {
                Some(slot) => self.launch_in(slot, launch),
                None => self.launch_hosted(launch),
            }
        }
    }

    fn launch_in(&mut self, slot: u8, launch: Launch) {
        let index = usize::from(slot);
        if !matches!(self.races.get(index), Some(None)) {
            log::warn!(
                "lobby: race slot {slot} is not free for room {}",
                launch.room
            );
            self.visits.race_failed_to_start();
            self.rooms.launch_failed(launch.room);
            return;
        }
        let seats: Vec<(ClientId, String, String)> = launch
            .seats
            .iter()
            .map(|(id, name)| (*id, name.clone(), token()))
            .collect();
        let mut params = launch.params;
        if self.draws_seeds {
            params.seed = random_seed();
        }
        self.rooms.drawn(launch.room, &mut params);
        let job = RaceJob {
            params,
            seats: seats
                .iter()
                .map(|(_, n, t)| (n.clone(), t.clone()))
                .collect(),
            keys: Vec::new(),
        };
        let title = job.params.title.clone();
        let played = Played::of(&job.params);
        let params = crate::fair::params_hash(&job.params);
        match self.runner.launch(&job, slot) {
            Ok(handle) => {
                log::info!("lobby: room {} races: {:?}", launch.room, job.params);
                log::debug!("lobby: room {} holds race slot {slot}", launch.room);
                self.races[index] = Some(Running {
                    room: launch.room,
                    handle,
                    seats,
                    up: None,
                    handed_off: false,
                    params,
                    title,
                    since: Instant::now(),
                    played,
                    counted: None,
                });
            }
            Err(why) => {
                log::warn!("lobby: room {} could not race: {why}", launch.room);
                if !self.rooms.start_again(launch.room) {
                    self.visits.race_failed_to_start();
                    self.rooms.launch_failed(launch.room);
                }
            }
        }
    }

    fn watch_races(&mut self) {
        for slot in 0..self.races.len() {
            self.watch_race(slot);
        }
    }

    fn watch_race(&mut self, slot: usize) {
        let Some(running) = self.races[slot].as_mut() else {
            return;
        };
        // Everybody left before anybody was sent the race: nobody can come to it, so the slot
        // is free at once. After the hand-off a relaunched game may still, so not then.
        if !running.handed_off && self.rooms.racing_members(running.room).is_empty() {
            let room = running.room;
            log::info!("lobby: room {room} emptied while its race loaded");
            // The handle's drop stops the race, which frees the port.
            self.races[slot] = None;
            self.rooms
                .race_over(room, notes::EVERY_PERSON_LEFT, Default::default());
            return;
        }
        match running.handle.poll() {
            Status::Starting => {}
            Status::Up { port, cert_hash } => {
                running.up = Some((port, cert_hash));
                if !running.handed_off {
                    running.handed_off = true;
                    self.rooms.raced(running.room);
                    let mut sent = 0;
                    for (id, name, token) in &running.seats {
                        // Whoever left the room while the race loaded is not sent into it.
                        if self.rooms.room_of(*id) != Some(running.room) {
                            continue;
                        }
                        if let Some(client) = self.clients.get_mut(id) {
                            client.link.send_lobby(&Message::Handoff {
                                host: String::new(),
                                port,
                                cert_hash,
                                token: token.clone(),
                                name: name.clone(),
                                params: running.params,
                                host_key: [0; 32],
                                punched: false,
                            });
                            sent += 1;
                        }
                    }
                    running.counted = Some(self.visits.race_started(running.played, sent, false));
                }
            }
            Status::Over(ended) => {
                let room = running.room;
                log::info!("lobby: room {room}'s race is over: {}", ended.reason);
                // The handle goes first: its drop reaps the process, which frees the port
                // before the slot is handed to the next room.
                let never_up = running.up.is_none();
                if let Some(counted) = running.counted.take() {
                    // A board is a result.
                    let end = if !ended.board.rows.is_empty() {
                        End::Finished
                    } else if ended.lost {
                        End::Crashed
                    } else {
                        End::Aborted
                    };
                    self.visits.race_ended(counted, end);
                }
                self.races[slot] = None;
                // A race that never came up failed on this machine: a port still held, a
                // process that died loading.
                if !(never_up && self.rooms.start_again(room)) {
                    if never_up {
                        self.visits.race_failed_to_start();
                    }
                    self.rooms.race_over(room, &ended.reason, ended.board);
                }
            }
        }
    }

    fn flush(&mut self) {
        for (to, message) in self.rooms.take_outbox() {
            if let Some(client) = self.clients.get_mut(&to) {
                client.link.send_lobby(&message);
            }
        }
    }
}

impl std::fmt::Debug for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Server")
            .field("addr", &self.local_addr())
            .field("clients", &self.clients.len())
            .finish_non_exhaustive()
    }
}
