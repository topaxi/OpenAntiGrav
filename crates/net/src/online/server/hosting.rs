//! The lobby's side of a player-hosted race: the signed offer, the ban list, the probe of the
//! offered port, the launch sent to the owner instead of a race child, and the hand-off to the
//! owner's address
//! (`docs/architecture/adr/0092-a-player-hosted-race-is-a-room-whose-owner-runs-the-race-host.md`).

use crate::sentences;
use std::net::{IpAddr, SocketAddr};
use std::sync::mpsc;
use std::time::SystemTime;

use web_time::{Duration, Instant};

use super::super::visits::{End, Played, Racing};
use super::paths::{self, PathSet};
use super::{Server, random_seed, token};
use crate::limits::Budget;
use crate::online::hostkey;
use crate::online::moderation::{canonical, subnet};
use crate::online::notes;
use crate::online::rooms::{ClientId, HOST_LEFT_RACING, Launch, offered};
use crate::wire::board::Board;
use crate::wire::online::{HostOffer, Message, RaceJob, Refusal, RoomSettings};

/// Player-hosted rooms the lobby lists at once, probes under way included. Chosen.
pub const MAX_HOSTED_ROOMS: usize = 32;

/// Player-hosted rooms one address may hold at once. Chosen.
pub const MAX_HOSTED_PER_ADDRESS: usize = 2;

/// Probes of offered ports under way at once. Chosen: each is a thread for at most 5 s.
pub const MAX_PROBES: usize = 4;

/// The least time between two hosting requests of one connection. Chosen.
pub const HOST_ASK_INTERVAL: Duration = Duration::from_secs(5);

/// How long a host has to load the race it was sent before the room is given up. Chosen: the
/// race child's own load timeout.
const HOST_LOAD_TIMEOUT: Duration = Duration::from_secs(120);

/// How long a host that is up may send no sign of life before it is taken for gone. The sign
/// comes from the host game's own loop, which one long frame (a race's first, on a slow device)
/// stops, so a race child's [`crate::online::race_proc::QUIET_TIMEOUT`] is too short for it.
/// Chosen: the transport's idle timeout, after which a killed machine's link drops anyway.
pub const HOSTED_QUIET_TIMEOUT: Duration = Duration::from_secs(30);

/// How long after its launch a hosted race the lobby hears nothing of is declared over.
/// Chosen: the 30 minutes a server race may run, and its join time.
const HOSTED_RACE_LIMIT: Duration = Duration::from_secs(35 * 60);

/// A player whose offer verified and whom the lobby reached.
pub(super) struct HostRec {
    pub(super) key: [u8; 32],
    pub(super) addr: SocketAddr,
    pub(super) cert_hash: [u8; 32],
    /// The way through the host's router, when its port does not answer by itself.
    pub(super) paths: Option<PathSet>,
    /// How often people may join by it.
    pub(super) joins: Budget,
}

/// An offered port being dialled, off the serving thread.
pub(super) struct Probe {
    client: ClientId,
    settings: RoomSettings,
    offer: HostOffer,
    addr: SocketAddr,
    punch: bool,
    result: mpsc::Receiver<Result<(), String>>,
}

/// A race a player's machine runs for a room.
pub(super) struct HostedRace {
    pub(super) host: ClientId,
    /// `(client, name, seat token)` by seat.
    pub(super) seats: Vec<(ClientId, String, String)>,
    /// `crate::fair::params_hash` of the job: what the hand-off carries.
    pub(super) hash: [u8; 32],
    /// How often each seat may ask for the way to the host; `None` once its person left.
    pub(super) asks: Vec<Option<Budget>>,
    pub(super) up: bool,
    pub(super) launched: Instant,
    /// For the day's counts: what it plays, its count once it came up, and whether the
    /// host's link was lost.
    played: Played,
    counted: Option<Racing>,
    lost: bool,
    /// When the host last said it is up: it says so once a second while the race runs.
    heard: Instant,
}

/// An address as the host part of `host:port`.
fn host_part(addr: IpAddr) -> String {
    match addr {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => format!("[{v6}]"),
    }
}

pub(super) fn short(key: &[u8; 32]) -> String {
    crate::wt::hex(&key[..8])
}

impl Server {
    fn refuse_host(&mut self, id: ClientId, code: Refusal, text: String) {
        let name = self.rooms.name(id).unwrap_or_default().to_string();
        if let Some(client) = self.clients.get_mut(&id) {
            // A stranger may ask as often as their link is read, and reconnect to ask again.
            if let Some(held) = self.host_refusals.allow(Instant::now()) {
                log::info!(
                    "host-log: refused client {id} ({name:?}): {code:?}: {text} ({held} held back)"
                );
            }
            client.link.send_lobby(&Message::Rejected { code, text });
        }
    }

    /// A player asks to host a room's race: the signature, the ban list, the limits, then the
    /// probe. The room is made when the probe passes ([`Self::poll_probes`]).
    pub(super) fn host_room(
        &mut self,
        id: ClientId,
        settings: RoomSettings,
        offer: HostOffer,
        punch: bool,
    ) {
        let Some(client) = self.clients.get_mut(&id) else {
            return;
        };
        let (ip, session) = (canonical(client.ip), client.token.clone());
        let asked = client.host_asked.replace(Instant::now());
        if asked.is_some_and(|at| at.elapsed() < HOST_ASK_INTERVAL) {
            let text = sentences::host_ask_interval(HOST_ASK_INTERVAL.as_secs());
            return self.refuse_host(id, Refusal::BadHost, text);
        }
        if self.probes.iter().any(|probe| probe.client == id) {
            return self.refuse_host(id, Refusal::BadHost, sentences::CHECKING_YOUR_PORT.into());
        }
        // A new offer takes the place of one whose way was still being looked for.
        self.openings.retain(|opening| opening.client != id);
        // The offer names the certificate this person was shown, which may be one renewed since.
        let signed_for_us = self
            .listener
            .served_hashes()
            .iter()
            .any(|hash| hostkey::verify(&offer, hash, &session));
        if offer.port == 0 || !signed_for_us {
            let text = sentences::OFFER_UNSIGNED.into();
            return self.refuse_host(id, Refusal::BadHost, text);
        }
        if let Some(refused) = self.bans.bans().banned(&offer.key, ip, SystemTime::now()) {
            let text = sentences::may_not_host(refused);
            return self.refuse_host(id, Refusal::Banned, text);
        }
        if let Err((code, text)) = self.rooms.vet_hosted(id, &settings) {
            return self.refuse_host(id, code, text);
        }
        let checking = self.probes.len() + self.openings.len();
        if self.rooms.hosted_rooms() + checking >= MAX_HOSTED_ROOMS {
            let text = sentences::hosted_games_full(MAX_HOSTED_ROOMS);
            return self.refuse_host(id, Refusal::Full, text);
        }
        let net = subnet(ip);
        let hosted = self.hosts.values().map(|h| h.addr.ip());
        let probed = self.probes.iter().map(|p| p.addr.ip());
        let opening = self.openings.iter().map(|o| o.addr.ip());
        let from_here = hosted
            .chain(probed)
            .chain(opening)
            .filter(|ip| subnet(*ip) == net)
            .count();
        if from_here >= MAX_HOSTED_PER_ADDRESS {
            let text = sentences::hosted_from_address(MAX_HOSTED_PER_ADDRESS);
            return self.refuse_host(id, Refusal::Full, text);
        }
        if checking >= MAX_PROBES {
            let text = sentences::CHECKING_OTHERS.into();
            return self.refuse_host(id, Refusal::Full, text);
        }
        // Only ever the address the offer came from: an offer cannot aim the lobby elsewhere.
        let addr = SocketAddr::new(ip, offer.port);
        let (tx, result) = mpsc::channel();
        let hash = offer.cert_hash;
        let probe = Probe {
            client: id,
            settings,
            offer,
            addr,
            punch,
            result,
        };
        if self.punched_lately(addr) {
            let _ = tx.send(Err("the port was reached through the router lately".into()));
            return self.probes.push(probe);
        }
        let spawned = std::thread::Builder::new()
            .name("oag-host-probe".into())
            .spawn(move || {
                // One byte on the stream completes the listener's side of the handshake; the
                // host reads nothing from a probe.
                let reached = crate::wt::connect(&addr.to_string(), hash)
                    .map(|mut link| crate::link::Link::send_reliable(&mut link, vec![0]))
                    .map_err(|e| format!("{e:#}"));
                let _ = tx.send(reached);
            });
        if spawned.is_err() {
            return self.refuse_host(id, Refusal::Full, sentences::CHECK_FAILED.into());
        }
        self.probes.push(probe);
    }

    /// Probes that have answered: the room is made, or the host is told its port is closed.
    pub(super) fn poll_probes(&mut self) {
        for probe in std::mem::take(&mut self.probes) {
            let reached = match probe.result.try_recv() {
                Ok(reached) => reached,
                Err(mpsc::TryRecvError::Empty) => {
                    self.probes.push(probe);
                    continue;
                }
                Err(mpsc::TryRecvError::Disconnected) => Err("the check stopped".into()),
            };
            let id = probe.client;
            if !self.clients.contains_key(&id) {
                continue;
            }
            match reached {
                Ok(()) => self.list_host(
                    id,
                    probe.settings,
                    HostRec {
                        key: probe.offer.key,
                        addr: probe.addr,
                        cert_hash: probe.offer.cert_hash,
                        paths: None,
                        joins: paths::room_budget(),
                    },
                ),
                Err(why) if probe.punch => {
                    self.open_path(id, probe.settings, probe.offer, probe.addr, why);
                }
                Err(why) => self.refuse_unreachable(id, probe.addr.port(), &why),
            }
        }
    }

    pub(super) fn refuse_unreachable(&mut self, id: ClientId, port: u16, why: &str) {
        let text = format!(
            "the lobby could not reach you on UDP port {port}: open or forward that port to this \
             machine ({why})"
        );
        self.refuse_host(id, Refusal::Unreachable, text);
    }

    /// The lobby reached `host`, so the room of `id` is made and listed.
    pub(super) fn list_host(&mut self, id: ClientId, settings: RoomSettings, host: HostRec) {
        let how = match &host.paths {
            Some(paths) => {
                let at: Vec<String> = paths.addresses().map(|a| a.to_string()).collect();
                format!("through its router at {}", at.join(" and "))
            }
            None => "on its open port".to_string(),
        };
        let (key, addr) = (short(&host.key), host.addr);
        self.hosts.insert(id, host);
        self.rooms.create_hosted(id, settings.clone());
        log::info!(
            "host-log: key {key} addr {addr} name {:?} hosts room {:?} {how}: {settings:?}",
            self.rooms.name(id).unwrap_or_default(),
            self.rooms.hosted_by(id),
        );
    }

    /// A player-hosted room's countdown ran out: its owner is sent the race to run.
    pub(super) fn launch_hosted(&mut self, launch: Launch) {
        let room = launch.room;
        let host = launch.seats.first().map(|(id, _)| *id);
        let (Some(host), true) = (host, host.is_some_and(|id| self.hosts.contains_key(&id))) else {
            log::warn!("lobby: room {room}'s host is not registered");
            self.visits.race_failed_to_start();
            self.rooms.launch_failed(room);
            return;
        };
        let seats: Vec<(ClientId, String, String)> = launch
            .seats
            .iter()
            .map(|(id, name)| (*id, name.clone(), token()))
            .collect();
        // The lobby draws the seed, so the host cannot pick one that suits it (ADR-0092, "The
        // anti-cheat path", item 1).
        let mut params = launch.params;
        if self.draws_seeds {
            params.seed = random_seed();
        }
        self.rooms.drawn(room, &mut params);
        let job = RaceJob {
            params,
            seats: seats
                .iter()
                .map(|(_, n, t)| (n.clone(), t.clone()))
                .collect(),
            keys: seats
                .iter()
                .map(|(id, _, _)| self.clients.get(id).map_or([0; 32], |c| c.key))
                .collect(),
        };
        let hash = crate::fair::params_hash(&job.params);
        let race_params = job.params.clone();
        let played = Played::of(&race_params);
        let host_build = self
            .rooms
            .edition_of(host, &race_params.title)
            .map(|e| e.build.clone())
            .unwrap_or_default();
        if let Some(rec) = self.hosts.get(&host) {
            let seated = seats
                .iter()
                .zip(&job.keys)
                .map(|((id, name, _), key)| (*id, name.clone(), *key))
                .collect();
            self.referee.races.insert(
                room,
                super::referee::RaceCase::new(
                    host,
                    rec.key,
                    rec.addr,
                    host_build,
                    race_params,
                    seated,
                ),
            );
        }
        log::info!(
            "host-log: room {room} races on its host's machine: {:?}",
            job.params
        );
        if let Some(client) = self.clients.get_mut(&host) {
            client.link.send_lobby(&Message::Launch { room, job });
        }
        self.hosted.insert(
            room,
            HostedRace {
                host,
                asks: seats.iter().map(|_| Some(paths::seat_budget())).collect(),
                seats,
                hash,
                up: false,
                launched: Instant::now(),
                played,
                counted: None,
                lost: false,
                heard: Instant::now(),
            },
        );
    }

    /// The hand-off of `room`'s hosted race for `seat`, once the host has said it is up.
    fn hosted_handoff(&self, room: u32, seat: ClientId) -> Option<Message> {
        // Whoever left the room is not sent into its race.
        if self.rooms.room_of(seat) != Some(room) {
            return None;
        }
        let race = self.hosted.get(&room).filter(|race| race.up)?;
        let host = self.hosts.get(&race.host)?;
        let (_, name, token) = race.seats.iter().find(|(id, _, _)| *id == seat)?;
        let through = host.paths.as_ref();
        let at = through
            .and_then(|paths| paths.addresses().next())
            .map_or(host.addr, |at| {
                SocketAddr::new(canonical(at.ip()), at.port())
            });
        Some(Message::Handoff {
            host: host_part(at.ip()),
            port: at.port(),
            cert_hash: host.cert_hash,
            token: token.clone(),
            name: name.clone(),
            params: race.hash,
            host_key: host.key,
            // The host's own seat dials its own machine.
            punched: through.is_some() && seat != race.host,
        })
    }

    /// The host has loaded the race: every seat is handed its address. Said again, it is the
    /// host's sign of life.
    pub(super) fn host_up(&mut self, id: ClientId, room: u32) {
        let Some(race) = self.hosted.get_mut(&room).filter(|race| race.host == id) else {
            return;
        };
        race.heard = Instant::now();
        if race.up {
            return;
        }
        race.up = true;
        let played = race.played;
        self.rooms.raced(room);
        if let Some(case) = self.referee.races.get_mut(&room) {
            case.up = Some(Instant::now());
        }
        let seats: Vec<ClientId> = race.seats.iter().map(|(seat, _, _)| *seat).collect();
        let mut sent = 0;
        for seat in seats {
            if let (Some(message), Some(client)) =
                (self.hosted_handoff(room, seat), self.clients.get_mut(&seat))
            {
                client.link.send_lobby(&message);
                sent += 1;
            }
        }
        let counted = self.visits.race_started(played, sent, true);
        if let Some(race) = self.hosted.get_mut(&room) {
            race.counted = Some(counted);
        }
    }

    /// Takes the hosted race of `room` off the books, counted as `end` if it had come up.
    /// Returns whether it had not.
    fn end_hosted(&mut self, room: u32, end: End) -> bool {
        match self.hosted.remove(&room).map(|race| race.counted) {
            Some(Some(counted)) => {
                self.visits.race_ended(counted, end);
                false
            }
            Some(None) => true,
            None => false,
        }
    }

    /// The link of `id` was lost, not closed by its game: a race it hosts dies with it.
    pub(super) fn hosted_lost(&mut self, id: ClientId) {
        for race in self.hosted.values_mut().filter(|race| race.host == id) {
            race.lost = true;
        }
    }

    /// The host says its race is over.
    pub(super) fn host_over(&mut self, id: ClientId, room: u32, reason: &str, board: Board) {
        if self.hosted.get(&room).is_none_or(|race| race.host != id) {
            return;
        }
        let end = if board.rows.is_empty() {
            End::Aborted
        } else {
            End::Finished
        };
        if self.end_hosted(room, end) {
            self.visits.race_failed_to_start();
        }
        // The host's own words: a newline in them must not start a line of this log.
        log::info!(
            "host-log: room {room}'s hosted race is over: {}",
            reason.escape_debug()
        );
        self.rooms.race_over(
            room,
            &offered::host_note(reason),
            offered::host_board(board),
        );
    }

    /// The hand-off again for a person who took their session over after it went out.
    pub(super) fn resend_hosted_handoff(&mut self, id: ClientId) {
        let room = self
            .hosted
            .iter()
            .find(|(_, race)| race.seats.iter().any(|(seat, _, _)| *seat == id))
            .map(|(room, _)| *room);
        if let Some(message) = room.and_then(|room| self.hosted_handoff(room, id))
            && let Some(client) = self.clients.get_mut(&id)
        {
            client.link.send_lobby(&message);
        }
    }

    /// Whether `id` sits in a hosted race as a guest: a seat the lobby holds through a
    /// dropped link, as it does a server race's. The host's own is not held: its race is gone
    /// with it.
    pub(super) fn hosted_guest(&self, id: ClientId) -> bool {
        self.hosted
            .values()
            .any(|race| race.host != id && race.seats.iter().any(|(seat, _, _)| *seat == id))
    }

    /// Every pass: probes, hosted races whose room or time is gone, and the ban list.
    pub(super) fn watch_hosted(&mut self) {
        self.poll_probes();
        self.watch_paths();
        let rooms: Vec<u32> = self.hosted.keys().copied().collect();
        for room in rooms {
            let Some(race) = self.hosted.get(&room) else {
                continue;
            };
            let why = if !self.rooms.exists(room) {
                // Its host left, and the rooms closed it and told its people.
                let end = if race.lost {
                    End::Crashed
                } else {
                    End::Aborted
                };
                self.end_hosted(room, end);
                log::info!("host-log: room {room}'s hosted race ended with its host");
                continue;
            } else if race.up && race.heard.elapsed() > HOSTED_QUIET_TIMEOUT {
                // A machine that was killed closes no link; its silence is the sign.
                self.end_hosted(room, End::Crashed);
                log::info!("host-log: room {room}'s host went quiet: closing the room");
                self.rooms.close(room, HOST_LEFT_RACING);
                continue;
            } else if !race.up && race.launched.elapsed() > HOST_LOAD_TIMEOUT {
                notes::HOST_NOT_UP
            } else if race.launched.elapsed() > HOSTED_RACE_LIMIT {
                notes::HOSTED_TOO_LONG
            } else {
                continue;
            };
            if self.end_hosted(room, End::Aborted) {
                self.visits.race_failed_to_start();
            }
            log::info!("host-log: room {room}'s hosted race is over: {why}");
            self.rooms.race_over(room, why, Board::default());
        }
        let hosting: Vec<ClientId> = self.hosts.keys().copied().collect();
        for id in hosting {
            if self.rooms.hosted_by(id).is_none() || !self.clients.contains_key(&id) {
                self.hosts.remove(&id);
            }
        }
        if self.bans.refresh() {
            self.drop_banned();
            let now = SystemTime::now();
            let banned: Vec<(u32, String, [u8; 32], SocketAddr)> = self
                .hosts
                .iter()
                .filter_map(|(id, host)| {
                    let reason = self.bans.bans().banned(&host.key, host.addr.ip(), now)?;
                    Some((
                        self.rooms.hosted_by(*id)?,
                        reason.to_string(),
                        host.key,
                        host.addr,
                    ))
                })
                .collect();
            for (room, reason, key, addr) in banned {
                log::info!(
                    "host-log: room {room} delisted: key {} addr {addr} is banned: {reason}",
                    short(&key)
                );
                self.end_hosted(room, End::Aborted);
                self.rooms.close(room, &notes::closed_may_not_host(reason));
            }
        }
    }

    /// How many player-hosted races are under way.
    #[must_use]
    pub fn hosted_races(&self) -> usize {
        self.hosted.len()
    }
}
