//! A lobby client over any [`Link`]: says hello, keeps the list of rooms, the room it is
//! in and the hand-off to a race, and sends what a person does on the lobby screens.
//!
//! A frame at a time like [`crate::client::Client`]: [`LobbyClient::poll`] reads the link and
//! updates the fields, and the screens (or a test) read the fields.

use crate::link::Link;
use crate::online::rooms::answers_an_offer;
use crate::wire::Pick;
use crate::wire::board::Board;
use crate::wire::online::{
    Edition, HostOffer, Message, RaceJob, Refusal, RoomInfo, RoomSettings, Snapshot,
};

/// Where a race is, as the lobby told this client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handoff {
    /// The address the race is on: empty for the host the lobby was dialled on, else a player
    /// host's own.
    pub host: String,
    /// The race's UDP port.
    pub port: u16,
    /// SHA-256 of the race server's certificate.
    pub cert_hash: [u8; 32],
    /// The seat token for the race hello.
    pub token: String,
    /// The name the seat is under.
    pub name: String,
    /// The hash of the race the lobby issued (`crate::fair::params_hash`); all zero for none.
    pub params: [u8; 32],
    /// A player host's public key, all zero for a server race.
    pub host_key: [u8; 32],
    /// The host is reached through the lobby with [`Self::token`], not by dialling
    /// [`Self::host`] ([`Message::Handoff`]).
    pub punched: bool,
}

/// A connection to a lobby.
pub struct LobbyClient {
    link: Box<dyn Link>,
    /// The name the lobby accepted, once welcomed.
    pub name: Option<String>,
    /// The session token, once welcomed.
    pub token: Option<String>,
    /// The titles the server races, once welcomed.
    pub served: Vec<String>,
    /// The newest room list.
    pub rooms: Vec<RoomInfo>,
    /// The room this client is in, as of the newest push.
    pub room: Option<Snapshot>,
    /// A race to go to; taken with [`Self::take_handoff`].
    handoff: Option<Handoff>,
    /// The answer of the last [`Self::ready`], until the room shows it.
    ready_asked: Option<bool>,
    /// Why this client is no longer in a room it did not leave itself, from the newest `Left`.
    pub left: Option<String>,
    /// A [`Self::leave`] the lobby has not answered yet.
    leaving: bool,
    /// The newest refusal.
    pub refused: Option<(Refusal, String)>,
    /// What of this person's mods the server room just asked for does not race, once.
    pub room_mods: Option<RoomMods>,
    /// A race the lobby asked this machine to host; taken with [`Self::take_launch`].
    launch: Option<(u32, RaceJob)>,
    /// The ticket the lobby wants said from the hosting socket; taken with [`Self::take_open_path`].
    open_path: Option<String>,
    /// The way to this lobby, from which a host behind a router is reached.
    #[cfg(not(target_arch = "wasm32"))]
    through: Option<crate::wt::Through>,
    /// Whether the host of the room just joined answers here: the ticket, and the answer.
    #[cfg(not(target_arch = "wasm32"))]
    trial: Option<(String, std::sync::mpsc::Receiver<bool>)>,
    /// Inputs the lobby asked this machine, as a room's host, to show: `(room, seat, tick)`.
    challenges: Vec<(u32, u8, u32)>,
    /// Report parts still to send, one a poll, so a long proof never fills the link's queue.
    outgoing: std::collections::VecDeque<Message>,
}

/// Challenges a host keeps unanswered at most; past it the oldest is dropped.
const MAX_CHALLENGES: usize = 64;

/// The race mods of this person's that a server room does not race ([`Message::RoomMods`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RoomMods {
    /// Theirs the server does not hold: the room was not made.
    pub absent: Vec<oag_replay::RaceMod>,
    /// The server's entry of each it holds another version of: the room was not made.
    pub differing: Vec<oag_replay::RaceMod>,
    /// Theirs that run code: the room was made without them.
    pub left_out: Vec<oag_replay::RaceMod>,
}

impl RoomMods {
    /// Whether no room was made.
    #[must_use]
    pub fn refused(&self) -> bool {
        !self.absent.is_empty() || !self.differing.is_empty()
    }
}

impl std::fmt::Display for RoomMods {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let said: Vec<String> = [
            (
                "the server has another version of your mods",
                &self.differing,
            ),
            ("the server does not have your mods", &self.absent),
            ("not raced, the server runs no mod code", &self.left_out),
        ]
        .into_iter()
        .filter(|(_, mods)| !mods.is_empty())
        .map(|(sentence, mods)| {
            let names: Vec<String> = mods.iter().map(oag_replay::RaceMod::label).collect();
            format!("{sentence}: {}", names.join(", "))
        })
        .collect();
        f.write_str(&said.join("; "))
    }
}

impl LobbyClient {
    /// Says hello on `link` as `name`, able to race `titles` (each with its platform and content); `token` is an earlier
    /// session's, empty for a new one.
    pub fn connect(link: Box<dyn Link>, name: &str, titles: &[Edition], token: &str) -> Self {
        Self::connect_keyed(link, name, titles, token, [0; 32])
    }

    /// [`Self::connect_keyed`] proving the key is this player's, so a relaunched game takes its
    /// name back from its own earlier session.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn connect_signed(
        link: Box<dyn Link>,
        name: &str,
        titles: &[Edition],
        token: &str,
        key: &super::hostkey::PlayerKey,
    ) -> Self {
        let proof = link.channel_binding().map_or([0; 64], |binding| {
            key.sign(&super::hostkey::hello_statement(&binding, name))
        });
        Self::hello(
            link,
            Message::hello(name, titles, token, key.public(), proof),
        )
    }

    /// [`Self::connect`] naming the player's public `key`, which a player-hosted race checks
    /// this person's signed inputs against.
    pub fn connect_keyed(
        link: Box<dyn Link>,
        name: &str,
        titles: &[Edition],
        token: &str,
        key: [u8; 32],
    ) -> Self {
        Self::hello(link, Message::hello(name, titles, token, key, [0; 64]))
    }

    /// Sends `hello` on `link` and starts a client that knows nothing yet.
    fn hello(mut link: Box<dyn Link>, hello: Message) -> Self {
        link.send_lobby(&hello);
        Self {
            link,
            name: None,
            token: None,
            served: Vec::new(),
            rooms: Vec::new(),
            room: None,
            handoff: None,
            ready_asked: None,
            left: None,
            leaving: false,
            refused: None,
            room_mods: None,
            launch: None,
            open_path: None,
            #[cfg(not(target_arch = "wasm32"))]
            through: None,
            #[cfg(not(target_arch = "wasm32"))]
            trial: None,
            challenges: Vec::new(),
            outgoing: std::collections::VecDeque::new(),
        }
    }

    /// Reads the link. `Err` when the connection ended.
    ///
    /// # Errors
    ///
    /// The link closed, and why. A refusal read in the same poll is held back one call, in `refused`.
    pub fn poll(&mut self) -> Result<(), String> {
        // Read before the queue: a message that lands after this is read on the next poll,
        // never lost behind a close seen after it.
        let closed = self.link.closed();
        // The next part only once the link has written most of the last: a long proof on a slow
        // uplink must not fill the link's send queue, which closes the link.
        if self
            .link
            .unsent()
            .is_none_or(|bytes| bytes < crate::wire::online::REPORT_PART_BYTES)
            && let Some(part) = self.outgoing.pop_front()
        {
            self.link.send_lobby(&part);
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.answer_trial();
        while let Some(message) = self.link.recv_lobby() {
            match message {
                Ok(Message::Welcome {
                    token,
                    name,
                    titles,
                }) => {
                    self.token = Some(token);
                    self.name = Some(name);
                    self.served = titles;
                }
                Ok(Message::Rooms(rooms)) => self.rooms = rooms,
                Ok(Message::Room(room)) => {
                    self.left = None;
                    let mine = room
                        .members
                        .iter()
                        .find(|m| Some(&m.name) == self.name.as_ref());
                    if mine.is_some_and(|m| Some(m.ready) == self.ready_asked) {
                        self.ready_asked = None;
                    }
                    self.room = Some(room);
                }
                Ok(Message::Left { reason }) => {
                    self.room = None;
                    self.forget_room();
                    // Leaving is this person's own doing: kept, it would be read as the reason
                    // the next room was closed.
                    let own = reason == super::rooms::YOU_LEFT;
                    self.left = (!own && !self.leaving).then_some(reason);
                    self.leaving &= !own;
                }
                Ok(Message::Launch { room, job }) => self.launch = Some((room, job)),
                Ok(Message::Handoff {
                    host,
                    port,
                    cert_hash,
                    token,
                    name,
                    params,
                    host_key,
                    punched,
                }) => {
                    self.handoff = Some(Handoff {
                        host,
                        port,
                        cert_hash,
                        token,
                        name,
                        params,
                        host_key,
                        punched,
                    });
                }
                Ok(Message::ShowInput { room, seat, tick }) => {
                    if self.challenges.len() >= MAX_CHALLENGES {
                        self.challenges.remove(0);
                    }
                    self.challenges.push((room, seat, tick));
                }
                Ok(Message::OpenPath { ticket }) => self.open_path = Some(ticket),
                Ok(Message::TryPath { ticket }) => self.try_path(ticket),
                // The room was closed before the lobby read the leave.
                Ok(Message::Rejected {
                    code: Refusal::NotInRoom,
                    ..
                }) if self.leaving => self.leaving = false,
                Ok(Message::Rejected { code, text }) => {
                    if code == Refusal::NoPath {
                        // Said in place of the reason the room was left for.
                        self.left = None;
                    }
                    // One read may bring both; an offer's answer is waited for, so it stays.
                    let held = self
                        .refused
                        .as_ref()
                        .is_some_and(|(code, text)| answers_an_offer(*code, text));
                    if !held || answers_an_offer(code, &text) {
                        self.refused = Some((code, text));
                    }
                }
                Ok(Message::RoomMods {
                    absent,
                    differing,
                    left_out,
                }) => {
                    let said = RoomMods {
                        absent,
                        differing,
                        left_out,
                    };
                    if said.refused() {
                        self.refused = Some((Refusal::Content, said.to_string()));
                    }
                    self.room_mods = Some(said);
                }
                Ok(other) => log::warn!("lobby: unexpected {other:?}"),
                Err(e) => log::warn!("lobby: {e}"),
            }
        }
        match closed {
            // A refused hello is followed by a hang-up that can be read in this same poll: hand
            // the refusal over first, and report the close on the next.
            Some(_) if self.refused.is_some() => Ok(()),
            Some(why) => Err(why),
            None => Ok(()),
        }
    }

    /// Says how this lobby was dialled, which is also the way to a host behind a router. Without
    /// it this client can join no such host's room.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_through(&mut self, through: crate::wt::Through) {
        self.through = Some(through);
    }

    /// The way to the host of `handoff`'s race, when that is through this lobby.
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn way_to(&self, handoff: &Handoff) -> Option<crate::wt::Through> {
        self.through.clone().filter(|_| handoff.punched)
    }

    /// The way to this lobby ([`Self::set_through`]).
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn through(&self) -> Option<&crate::wt::Through> {
        self.through.as_ref()
    }

    /// The ticket the lobby wants said from the socket this machine hosts on, once
    /// ([`Message::OpenPath`]).
    pub fn take_open_path(&mut self) -> Option<String> {
        self.open_path.take()
    }

    /// Finds out off this thread whether the host answers here. The answer goes with a later
    /// [`Self::poll`].
    #[cfg(not(target_arch = "wasm32"))]
    fn try_path(&mut self, ticket: String) {
        let (tx, answer) = std::sync::mpsc::channel();
        if let Some(through) = self.through.clone() {
            let ticket = ticket.clone();
            let spawned = std::thread::Builder::new()
                .name("oag-host-reach".into())
                .spawn(move || {
                    let reached = crate::wt::reach(&through, &ticket);
                    if let Err(e) = &reached {
                        log::debug!("lobby: the host is out of reach: {e:#}");
                    }
                    let _ = tx.send(reached.is_ok());
                });
            if let Err(e) = spawned {
                log::warn!("lobby: cannot try the way to the host: {e}");
            }
        }
        self.trial = Some((ticket, answer));
    }

    /// A browser cannot choose the socket it dials from, so it reaches no such host.
    #[cfg(target_arch = "wasm32")]
    fn try_path(&mut self, ticket: String) {
        self.link.send_lobby(&Message::PathTried {
            ticket,
            reached: false,
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn answer_trial(&mut self) {
        use std::sync::mpsc::TryRecvError;
        let Some((ticket, answer)) = self.trial.take() else {
            return;
        };
        let reached = match answer.try_recv() {
            Ok(reached) => reached,
            Err(TryRecvError::Empty) => return self.trial = Some((ticket, answer)),
            Err(TryRecvError::Disconnected) => false,
        };
        self.link
            .send_lobby(&Message::PathTried { ticket, reached });
    }

    /// Whether the lobby has welcomed this client.
    #[must_use]
    pub fn welcomed(&self) -> bool {
        self.token.is_some()
    }

    /// The race to go to, once the lobby has one up; once only.
    pub fn take_handoff(&mut self) -> Option<Handoff> {
        self.handoff.take()
    }

    /// Whether a hand-off is waiting to be taken.
    #[must_use]
    pub fn has_handoff(&self) -> bool {
        self.handoff.is_some()
    }

    /// Asks for the room list.
    pub fn list(&mut self) {
        self.link.send_lobby(&Message::ListRooms);
    }

    /// Lets go of what the last room said and nobody took: a race, a launch or a reason that
    /// crossed the leave would be read as the next room's.
    fn forget_room(&mut self) {
        self.handoff = None;
        self.launch = None;
        self.open_path = None;
        self.challenges.clear();
    }

    /// Asks for another room: why the last one closed is no word on this one.
    fn ask_for_room(&mut self, message: &Message) {
        self.forget_room();
        self.left = None;
        self.link.send_lobby(message);
    }

    /// Opens a room.
    pub fn create(&mut self, settings: RoomSettings) {
        self.ask_for_room(&Message::CreateRoom(settings));
    }

    /// Opens a room whose race this machine hosts ([`Message::HostRoom`]); with `punch`, also
    /// when its port does not answer.
    pub fn host_room(&mut self, settings: RoomSettings, offer: HostOffer, punch: bool) {
        self.ask_for_room(&Message::HostRoom {
            settings,
            offer,
            punch,
        });
    }

    /// The race the lobby asked this machine to host, once; the room and its job.
    pub fn take_launch(&mut self) -> Option<(u32, RaceJob)> {
        self.launch.take()
    }

    /// Tells the lobby the hosted race of `room` is loaded and its seats may dial.
    pub fn host_up(&mut self, room: u32) {
        self.link.send_lobby(&Message::HostUp { room });
    }

    /// The inputs the lobby asked this machine to show, as `(room, seat, tick)`; taken.
    pub fn take_challenges(&mut self) -> Vec<(u32, u8, u32)> {
        std::mem::take(&mut self.challenges)
    }

    /// Answers a challenge: the signed datagram behind the input, empty for none.
    pub fn show_input(&mut self, room: u32, seat: u8, tick: u32, datagram: Vec<u8>) {
        self.link.send_lobby(&Message::InputShown {
            room,
            seat,
            tick,
            datagram,
        });
    }

    /// Sends the lobby a case against the host of `room`'s race (a `crate::fair::Proof`'s
    /// bytes), one part each [`Self::poll`].
    pub fn queue_report(&mut self, room: u32, proof: &[u8]) {
        let parts: Vec<&[u8]> = proof
            .chunks(crate::wire::online::REPORT_PART_BYTES)
            .collect();
        let count = u16::try_from(parts.len()).unwrap_or(u16::MAX);
        for (part, bytes) in parts.into_iter().enumerate().take(usize::from(count)) {
            self.outgoing.push_back(Message::Report {
                room,
                part: u16::try_from(part).unwrap_or(u16::MAX),
                parts: count,
                bytes: bytes.to_vec(),
            });
        }
    }

    /// Whether report parts are still waiting to be sent.
    #[must_use]
    pub fn reporting(&self) -> bool {
        !self.outgoing.is_empty()
    }

    /// Sends the lobby one part of a case against the host of `room`'s race.
    pub fn report_part(&mut self, room: u32, part: u16, parts: u16, bytes: Vec<u8>) {
        self.link.send_lobby(&Message::Report {
            room,
            part,
            parts,
            bytes,
        });
    }

    /// Tells the lobby the hosted race of `room` is over.
    pub fn host_over(&mut self, room: u32, reason: &str, board: Board) {
        self.link.send_lobby(&Message::HostOver {
            room,
            reason: reason.to_string(),
            board,
        });
    }

    /// Joins a room.
    pub fn join(&mut self, room: u32) {
        self.ask_for_room(&Message::JoinRoom { room });
    }

    /// Changes the room's settings (the owner).
    pub fn edit(&mut self, settings: RoomSettings) {
        self.link.send_lobby(&Message::Edit(settings));
    }

    /// Picks a team and its skin and says ready, or takes it back.
    ///
    /// `assist` is the Pilot Assist level this person flies with if the room allows it.
    pub fn ready<'a>(
        &mut self,
        pick: impl Into<Pick<'a>>,
        ready: bool,
        assist: oag_physics::pilot_assist::Level,
    ) {
        let pick = pick.into();
        self.ready_asked = Some(ready);
        self.link.send_lobby(&Message::Ready {
            team: pick.team.to_string(),
            livery: pick.livery.to_string(),
            ready,
            assist: assist_index(assist),
        });
    }

    /// Whether the room has shown the last [`Self::ready`] as standing, though it may have
    /// changed since: one [`Self::poll`] can read both.
    #[must_use]
    pub fn ready_shown(&self) -> bool {
        self.ready_asked.is_none()
    }

    /// Presses START (the owner).
    pub fn start(&mut self) {
        self.link.send_lobby(&Message::Start);
    }

    /// Asks the room for another race with the same settings (see [`Message::Rematch`]).
    pub fn rematch(&mut self) {
        self.link.send_lobby(&Message::Rematch);
    }

    /// Removes the named person from the room (the owner).
    pub fn kick(&mut self, name: &str) {
        self.link.send_lobby(&Message::Kick {
            name: name.to_string(),
        });
    }

    /// Leaves the room.
    pub fn leave(&mut self) {
        self.leaving = true;
        self.link.send_lobby(&Message::Leave);
    }
}

impl std::fmt::Debug for LobbyClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LobbyClient")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// The wire's spelling of a Pilot Assist level: its index in `Level::ALL`.
#[must_use]
pub fn assist_index(level: oag_physics::pilot_assist::Level) -> u8 {
    oag_physics::pilot_assist::Level::ALL
        .iter()
        .position(|&l| l == level)
        .map_or(0, |i| u8::try_from(i).unwrap_or(0))
}
