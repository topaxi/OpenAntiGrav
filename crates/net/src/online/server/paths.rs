//! The lobby's part in reaching a host whose port does not answer
//! (`docs/architecture/adr/0125-a-host-behind-a-router-is-reached-by-udp-hole-punching.md`): the
//! links it keeps from the hosting socket, its own try of them before a room is listed, each
//! guest's as they join, and the meeting of the two ends when a race is dialled.
//!
//! **Every address handed out here is one a handshake completed at**, on a link whose ticket
//! the lobby gave to a person in that room: none is claimed by anybody, and none is taken from
//! a packet alone.

use std::net::SocketAddr;
use std::sync::mpsc;

use web_time::{Duration, Instant};

use super::{ClientId, HostRec, Pending, Server, token};
use crate::limits::Budget;
use crate::link::Link;
use crate::online::moderation::subnet;
use crate::wire::online::{HostOffer, Message, NoWay, PathMessage, Refusal, RoomSettings};
use crate::wt::{Rehearsal, WtLink};

/// How long a host whose port does not answer has to show a way through its router. Chosen:
/// two dials of at most 5 s, the host's and the lobby's, and the messages between.
const OPEN_TIME: Duration = Duration::from_secs(12);

/// How long a guest who joined has to try theirs. Chosen: past the two dials of each address
/// family at 5 s each.
const TRY_TIME: Duration = Duration::from_secs(22);

/// The lobby's own dials for one host: one a family, and as many again. Chosen.
pub const MAX_REHEARSALS: u8 = 4;

/// The times one ticket of a joining guest is answered: once a family, and once over. Chosen.
pub const MAX_TRIES: u8 = 3;

/// Joins of such rooms one address or IPv6 /64 may ask for at once; then one a second. Chosen.
pub const JOIN_BURST: u32 = 4;

/// Joins one such room answers at once; then one a second. Each has its host send
/// [`crate::wt::PUNCHES`] packets. Chosen: two full rooms.
pub const ROOM_JOIN_BURST: u32 = 16;

/// Times one seat may ask for the way to its race at once; then once a second. Chosen: a
/// client that lost its link asks at most that often (`crate::redial::BACKOFF`).
pub const SEAT_BURST: u32 = 6;

/// Connections held past the lobby's limits to ask for a way and nothing else, so a full lobby
/// does not keep a racer from coming back. Chosen: two full rooms.
pub const PATH_RESERVE: usize = 16;

/// Of those, from one address or IPv6 /64. Chosen: two seats each of two people coming back.
pub const PATH_RESERVE_PER_ADDRESS: usize = 4;

/// How long the port of a host reached this way is not taken for an open one: a router may let
/// anybody in for as long as it remembers the last packet out. Chosen: the longest a home
/// router commonly remembers one.
const LATELY: Duration = Duration::from_secs(300);

/// The links from one hosting socket, at most one for each address family.
pub(super) struct PathSet {
    ticket: String,
    cert_hash: [u8; 32],
    links: Vec<HostLink>,
    /// The families the lobby has reached the host over, by whether it is IPv4.
    proven: Vec<bool>,
    rehearsals: u8,
}

struct HostLink {
    link: WtLink,
    v4: bool,
    /// The lobby's own dial, until it has an answer.
    rehearsal: Option<mpsc::Receiver<bool>>,
}

fn is_v4(addr: SocketAddr) -> bool {
    addr.ip().to_canonical().is_ipv4()
}

fn say(link: &mut WtLink, message: &PathMessage) {
    link.send_reliable(message.encode());
}

impl PathSet {
    fn new(cert_hash: [u8; 32]) -> Self {
        Self {
            ticket: token(),
            cert_hash,
            links: Vec::new(),
            proven: Vec::new(),
            rehearsals: 0,
        }
    }

    /// Takes a link that said this set's ticket: in use at once over a family the lobby has
    /// reached the host on, else once it has.
    fn adopt(&mut self, mut link: WtLink) {
        let v4 = is_v4(link.peer());
        self.links.retain(|held| held.v4 != v4);
        let rehearsal = if self.proven.contains(&v4) {
            None
        } else {
            match self.rehearse(&mut link) {
                Some(answer) => Some(answer),
                None => return say(&mut link, &PathMessage::No(NoWay::Ticket)),
            }
        };
        self.links.push(HostLink {
            link,
            v4,
            rehearsal,
        });
    }

    /// Has the host send to a new socket of the lobby's, and dials the host from it.
    fn rehearse(&mut self, link: &mut WtLink) -> Option<mpsc::Receiver<bool>> {
        if self.rehearsals >= MAX_REHEARSALS {
            return None;
        }
        self.rehearsals += 1;
        let rehearsal = Rehearsal::new(link.peer(), self.cert_hash).ok()?;
        say(
            link,
            &PathMessage::Rehearse {
                port: rehearsal.port(),
            },
        );
        let (tx, answer) = mpsc::channel();
        std::thread::Builder::new()
            .name("oag-host-path".into())
            .spawn(move || {
                let reached = rehearsal.run();
                if let Err(e) = &reached {
                    log::debug!("lobby: no way through a host's router: {e:#}");
                }
                let _ = tx.send(reached.is_ok());
            })
            .ok()?;
        Some(answer)
    }

    /// Drops the links that closed, moved or led nowhere. A host opens a closed one again,
    /// which is how the lobby learns the address it moved to.
    fn poll(&mut self) {
        let proven = &mut self.proven;
        self.links.retain_mut(|held| {
            if held.link.closed().is_some() || held.link.moved() {
                return false;
            }
            let Some(answer) = &held.rehearsal else {
                return true;
            };
            match answer.try_recv() {
                Err(mpsc::TryRecvError::Empty) => true,
                Ok(true) => {
                    proven.push(held.v4);
                    held.rehearsal = None;
                    true
                }
                Ok(false) | Err(mpsc::TryRecvError::Disconnected) => {
                    say(&mut held.link, &PathMessage::No(NoWay::Ticket));
                    false
                }
            }
        });
    }

    /// The addresses the host can be reached at by somebody it sends to first.
    pub(super) fn addresses(&self) -> impl Iterator<Item = SocketAddr> + '_ {
        self.links
            .iter()
            .filter(|held| held.rehearsal.is_none())
            .map(|held| held.link.peer())
    }

    /// Has the host send to `guest`, and says where to dial it.
    fn meet(&mut self, guest: SocketAddr) -> PathMessage {
        let v4 = is_v4(guest);
        let found = self
            .links
            .iter_mut()
            .find(|held| held.v4 == v4 && held.rehearsal.is_none());
        match found {
            Some(held) => {
                say(&mut held.link, &PathMessage::Punch { to: guest });
                PathMessage::To {
                    to: held.link.peer(),
                    cert_hash: self.cert_hash,
                }
            }
            None if self.proven.contains(&v4) => PathMessage::No(NoWay::Away),
            None => PathMessage::No(NoWay::OtherFamily),
        }
    }
}

/// A host whose port did not answer, showing a way through its router.
pub(super) struct Opening {
    pub(super) client: ClientId,
    settings: RoomSettings,
    offer: HostOffer,
    pub(super) addr: SocketAddr,
    /// Why the port was not reached.
    why: String,
    since: Instant,
    paths: PathSet,
}

/// A guest who joined such a host's room, trying to reach it.
pub(super) struct Trial {
    room: u32,
    ticket: String,
    since: Instant,
    tries: u8,
}

/// The budget of one room's joins.
pub(super) fn room_budget() -> Budget {
    Budget::new(1, ROOM_JOIN_BURST, Instant::now())
}

/// The budget of one seat's dials.
pub(super) fn seat_budget() -> Budget {
    Budget::new(1, SEAT_BURST, Instant::now())
}

impl Server {
    /// The host's port did not answer and it asked for this: it is given a ticket to say from
    /// its hosting socket.
    pub(super) fn open_path(
        &mut self,
        client: ClientId,
        settings: RoomSettings,
        offer: HostOffer,
        addr: SocketAddr,
        why: String,
    ) {
        let paths = PathSet::new(offer.cert_hash);
        if let Some(person) = self.clients.get_mut(&client) {
            person.link.send_lobby(&Message::OpenPath {
                ticket: paths.ticket.clone(),
            });
        }
        self.openings.push(Opening {
            client,
            settings,
            offer,
            addr,
            why,
            since: Instant::now(),
            paths,
        });
    }

    /// Every port offered from here on reads as closed.
    #[cfg(feature = "test-cheats")]
    pub fn close_offered_ports(&mut self) {
        self.ports_closed = true;
    }

    /// Whether the port at `addr` may look open only because it was punched through lately.
    pub(super) fn punched_lately(&mut self, addr: SocketAddr) -> bool {
        #[cfg(feature = "test-cheats")]
        if self.ports_closed {
            return true;
        }
        self.punched.retain(|_, at| at.elapsed() < LATELY);
        self.punched.contains_key(&addr)
    }

    /// Links held for hosts' paths, in all and from addresses `of`.
    pub(super) fn path_links(&self, of: impl Fn(SocketAddr) -> bool) -> (usize, usize) {
        let opening = self.openings.iter().map(|opening| &opening.paths);
        let hosting = self.hosts.values().filter_map(|host| host.paths.as_ref());
        let peers = opening
            .chain(hosting)
            .flat_map(|paths| &paths.links)
            .map(|held| held.link.peer());
        peers.fold((0, 0), |(all, some), peer| {
            (all + 1, some + usize::from(of(peer)))
        })
    }

    /// A connection that said a ticket: a host's is kept, a guest's is told the way.
    pub(super) fn path_opened(&mut self, mut asking: Pending, ticket: &str) {
        let opening = self.openings.iter_mut().map(|opening| &mut opening.paths);
        let hosting = self.hosts.values_mut().filter_map(|h| h.paths.as_mut());
        if let Some(paths) = opening.chain(hosting).find(|paths| paths.ticket == ticket) {
            return paths.adopt(asking.link);
        }
        let host = self.way_for(ticket);
        let Some((host, paths)) =
            host.and_then(|id| Some((id, self.hosts.get_mut(&id)?.paths.as_mut()?)))
        else {
            return say(&mut asking.link, &PathMessage::No(NoWay::Ticket));
        };
        let way = paths.meet(asking.link.peer());
        log::debug!("lobby: the way to client {host}'s race is asked for: {way:?}");
        say(&mut asking.link, &way);
        // It may ask again for as long as it might have waited with its first message.
        self.joining.push(asking);
    }

    /// The host that `ticket` leads to, if it may be asked for now: a joining guest's, or the
    /// seat token of a guest whose race is up.
    fn way_for(&mut self, ticket: &str) -> Option<ClientId> {
        if let Some(trial) = self.trials.values_mut().find(|t| t.ticket == ticket) {
            trial.tries = trial.tries.saturating_add(1);
            let (room, may) = (trial.room, trial.tries <= MAX_TRIES);
            return self.path_host(room).filter(|_| may);
        }
        let (room, race) = self
            .hosted
            .iter_mut()
            .find(|(_, race)| race.seats.iter().any(|(_, _, token)| token == ticket))?;
        let seat = race.seats.iter().position(|(_, _, t)| t == ticket)?;
        let person = race.seats[seat].0;
        // One the lobby lost may be a game that crashed and was started again.
        let gone = self.clients.contains_key(&person) && self.rooms.room_of(person) != Some(*room);
        if gone || !race.up || person == race.host {
            return None;
        }
        let may = race.asks[seat].as_mut()?.take(Instant::now());
        may.then_some(race.host)
    }

    /// The host of `room`, when it is reached through its router.
    fn path_host(&self, room: u32) -> Option<ClientId> {
        self.hosts
            .iter()
            .find(|(id, host)| host.paths.is_some() && self.rooms.hosted_by(**id) == Some(room))
            .map(|(id, _)| *id)
    }

    /// A person joins a room. Where its host is behind a router, whether they can reach it is
    /// tried at once, and until then they are not ready.
    pub(super) fn join_room(&mut self, id: ClientId, room: u32) {
        let join = Message::JoinRoom { room };
        let host = self
            .path_host(room)
            .filter(|_| self.rooms.room_of(id).is_none());
        let Some(host) = host else {
            return self.rooms.handle(id, join);
        };
        let now = Instant::now();
        let Some(net) = self.clients.get(&id).map(|c| subnet(c.ip)) else {
            return;
        };
        let from_here = self
            .join_budgets
            .entry(net)
            .or_insert_with(|| Budget::new(1, JOIN_BURST, now));
        let may =
            from_here.take(now) && self.hosts.get_mut(&host).is_some_and(|h| h.joins.take(now));
        if !may {
            if let Some(client) = self.clients.get_mut(&id) {
                client.link.send_lobby(&Message::Rejected {
                    code: Refusal::Full,
                    text: "too many people are joining: try again in a moment".into(),
                });
            }
            return;
        }
        self.rooms.handle(id, join);
        if self.rooms.room_of(id) != Some(room) {
            return;
        }
        self.rooms.reaching(id);
        let ticket = token();
        if let Some(client) = self.clients.get_mut(&id) {
            client.link.send_lobby(&Message::TryPath {
                ticket: ticket.clone(),
            });
        }
        self.trials.insert(
            id,
            Trial {
                room,
                ticket,
                since: now,
                tries: 0,
            },
        );
    }

    /// A guest says whether they reached the host.
    pub(super) fn path_tried(&mut self, id: ClientId, ticket: &str, reached: bool) {
        let Some(trial) = self.trials.get(&id).filter(|t| t.ticket == ticket) else {
            return;
        };
        let reached = reached && trial.tries > 0;
        self.trials.remove(&id);
        self.tried(id, reached);
    }

    fn tried(&mut self, id: ClientId, reached: bool) {
        if reached {
            self.rooms.reached(id);
        } else {
            log::info!("host-log: client {id} cannot reach the host of the room they joined");
            self.rooms.unreachable(id);
        }
    }

    /// Whoever is out of the room of a race (kicked, banned, gone to another) has no way back to
    /// its host, also once their session has ended.
    fn close_left_seats(&mut self) {
        for (room, race) in &mut self.hosted {
            for ((person, _, _), asks) in race.seats.iter().zip(&mut race.asks) {
                if self.clients.contains_key(person) && self.rooms.room_of(*person) != Some(*room) {
                    *asks = None;
                }
            }
        }
    }

    /// `id` left their room: a seat of theirs in a race has no way back to its host, also once
    /// their session has ended.
    pub(super) fn seat_given_up(&mut self, id: ClientId) {
        for race in self.hosted.values_mut() {
            for ((person, _, _), asks) in race.seats.iter().zip(&mut race.asks) {
                if *person == id {
                    *asks = None;
                }
            }
        }
    }

    /// Every pass: hosts showing a way, the links kept, and guests trying theirs.
    pub(super) fn watch_paths(&mut self) {
        let now = Instant::now();
        self.join_budgets.retain(|_, budget| !budget.full(now));
        self.close_left_seats();
        for host in self.hosts.values_mut() {
            if let Some(paths) = &mut host.paths {
                paths.poll();
            }
        }
        for mut opening in std::mem::take(&mut self.openings) {
            if !self.clients.contains_key(&opening.client) {
                continue;
            }
            opening.paths.poll();
            if opening.paths.addresses().next().is_some() {
                self.path_opens_room(opening);
                continue;
            }
            let spent = !opening.paths.links.iter().any(|l| l.rehearsal.is_some())
                && opening.paths.rehearsals > 0
                && opening.since.elapsed() > OPEN_TIME / 2;
            if !spent && opening.since.elapsed() < OPEN_TIME {
                self.openings.push(opening);
                continue;
            }
            self.refuse_unreachable(opening.client, opening.offer.port, &opening.why);
        }
        let late: Vec<ClientId> = self
            .trials
            .iter()
            .filter(|(_, trial)| trial.since.elapsed() > TRY_TIME)
            .map(|(id, _)| *id)
            .collect();
        for id in late {
            self.trials.remove(&id);
            self.tried(id, false);
        }
        // Whoever left, was removed or went on to another room is trying nothing.
        let rooms = &self.rooms;
        self.trials
            .retain(|id, trial| rooms.room_of(*id) == Some(trial.room));
    }

    fn path_opens_room(&mut self, opening: Opening) {
        let now = Instant::now();
        for addr in opening.paths.addresses() {
            self.punched
                .insert(SocketAddr::new(addr.ip().to_canonical(), addr.port()), now);
        }
        self.list_host(
            opening.client,
            opening.settings,
            HostRec {
                key: opening.offer.key,
                addr: opening.addr,
                cert_hash: opening.offer.cert_hash,
                paths: Some(opening.paths),
                joins: room_budget(),
            },
        );
    }
}
