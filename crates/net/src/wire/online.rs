//! The online lobby's messages: rooms, a ready and start gate, the queue for the one game
//! slot, and the hand-off to a race.
//!
//! They ride the same reliable stream as [`super::Control`] (a lobby is a WebTransport
//! endpoint like a race), with tag bytes of their own (`0x20..`) that collide with neither
//! [`super::Control`] (1 to 8) nor [`super::Datagram`] (`0x10`, `0x11`), so a client that
//! dials the wrong port is refused by name by either end. Chosen, not measured: the
//! shapes follow Omega's lobby (`docs/networking/online-lobby.md`), the bytes are ours.

mod path;
pub use path::{NoWay, PathMessage};

use super::board::Board;
use super::{Malformed, PROTOCOL, RaceParams, ReaderExt, put_string};
use oag_bytes::{Le, Reader};

/// The first four bytes of a lobby hello, so a race client dialling a lobby is refused by name.
pub const MAGIC: [u8; 4] = *b"OAGL";

/// The fewest people a room can start with. Omega's lobby says "at least %d players"
/// (`ONL_LOB_STARTFAILED`) without the number; two is chosen.
pub const MIN_PLAYERS: u8 = 2;

/// The most people a room seats (Omega's lobby draws eight rows).
pub const MAX_PLAYERS: u8 = 8;

/// What a machine says it can race, per title: enough for the lobby to show it only rooms it
/// can join. The same facts LAN discovery compares ([`crate::discovery::differs`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Edition {
    /// The title (`oag_title::Title::name`).
    pub title: String,
    /// The platform of the image (`oag_disc::Platform`'s display): a PSP and a PS2 pressing of
    /// one title are told apart, as in discovery.
    pub platform: String,
    /// The overall hash of `mods` ([`crate::race_mods::overall_hash`]).
    pub content: u64,
    /// The race-changing mods this machine has on: what a room it hosts races.
    pub mods: Vec<oag_replay::RaceMod>,
    /// Every race-changing mod installed, on or off: what a room it joins may mount.
    pub installed: Vec<crate::race_mods::Installed>,
    /// The whole-mod hashes of those in [`Self::mods`] that run code: a server room leaves
    /// them out. On a server's own edition, those of its folder.
    pub runs_code: Vec<oag_replay::ContentHash>,
    /// The build ([`crate::BUILD_VERSION`]): a different build may simulate differently, and
    /// the lobby refuses it by name at the hello rather than at the race's tick-0 hash.
    pub build: String,
    /// The cross-play family this machine holds the content of (`oag_title::cross_play`), empty
    /// for none. A lobby believes it only for a title that names that family.
    pub family: String,
    /// Every craft this machine can fly of the title ([`crate::wire::can_fly`]), empty for
    /// unsaid. A room starts no race with a pick a member's list leaves out.
    pub flies: Vec<String>,
}

/// What the owner of a room decides, after Omega's `MP Select` table.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RoomSettings {
    /// The title (`oag_title::Title::name`): the server loads this title's image for the race.
    pub title: String,
    /// The circuit as `--track` spells it, empty for the title's default.
    pub track: String,
    /// The speed class, as the title spells it.
    pub class: String,
    /// [`oag_race::Mode::name`].
    pub mode: String,
    /// How many people the room seats, `2..=8`.
    pub max_players: u8,
    /// Whether the AI fills the rest of the grid.
    pub opponents: bool,
    /// Laps the race runs, `0` for the mode's own, else `1..=20` (Omega's slider is 3 to 20;
    /// fewer is chosen, for a short test race).
    pub laps: u8,
    /// Whether barrel rolls are off (Omega's `Barrel rolls` row, inverted so the default is the
    /// originals' race).
    pub no_barrel_rolls: bool,
    /// Whether people may fly with Pilot Assist (Omega's `Pilot assist allowed`). Off, every
    /// seat flies without it whatever its owner has set.
    pub pilot_assist: bool,
    /// Whether weapons are on (Omega's `Weapons` row, `RB_WEAP`, default on). An Eliminator room
    /// is always on: the mode is about them.
    pub weapons: bool,
    /// Zone's ending in zones: `0` for none, else `15..=55` in fives (Omega's `NitroTarget`
    /// slider, default 30). Zeroed outside Zone.
    pub zone_target: u8,
    /// The Eliminator rule set (`oag_title::eliminator::RuleSet::name`), empty for the title's
    /// own. Emptied outside Eliminator and for the title's own.
    pub eliminator_rules: String,
    /// The score a FURY Eliminator ends on, `0` for the rule set's own minimum. Zeroed
    /// without FURY.
    pub eliminator_score_target: u16,
    /// The kills a kill-count Eliminator ends on, `0` for the mode's own. Zeroed outside an
    /// Eliminator and under FURY.
    pub eliminator_kill_target: u8,
    /// A Tournament's circuits after [`Self::track`], in order, as `--track` spells them.
    /// Emptied outside a Tournament.
    pub legs: Vec<String>,
}

/// One person in a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// The chosen name.
    pub name: String,
    /// The team (ship) picked, empty before a pick.
    pub team: String,
    /// Whether the pick is made and the person is ready for START.
    pub ready: bool,
    /// Whether this person owns the room: edits settings, presses START.
    pub owner: bool,
}

/// Where a room is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Gathering people; joinable.
    Open,
    /// START was pressed and every race slot is busy: this room is `position`th in line
    /// (1 is next).
    Queued {
        /// Rooms ahead, plus one.
        position: u16,
    },
    /// A slot is ours: the race starts in `millis`.
    Countdown {
        /// Milliseconds left.
        millis: u32,
    },
    /// The race is being brought up or run.
    Racing,
}

/// A room as its members see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// The room's id.
    pub id: u32,
    /// The settings.
    pub settings: RoomSettings,
    /// Everyone in it, owner first, then in join order.
    pub members: Vec<Member>,
    /// Where it is.
    pub phase: Phase,
    /// A line for the screen (why a start was refused, who was made owner), possibly empty.
    pub note: String,
    /// The last race's final board, empty until the room has raced.
    pub board: Board,
    /// The owner has asked for a rematch and the room is waiting for the rest to be ready.
    pub rematch: bool,
    /// The owner's machine runs this room's race, not the server ([`Message::HostRoom`]).
    pub player_hosted: bool,
    /// The family whose other titles this room takes in, empty for a room of its title alone.
    pub family: String,
    /// The family's name for the circuit, empty with [`Self::family`].
    pub circuit: String,
    /// The race of the Tournament under way that is raced or waited for, from 1; `0` with no
    /// Tournament under way.
    pub leg: u8,
    /// The craft every member can fly, empty where nobody said: what a room's Ship Select
    /// offers.
    pub flies: Vec<String>,
}

/// A room as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomInfo {
    /// The room's id.
    pub id: u32,
    /// The owner's name.
    pub owner: String,
    /// The settings.
    pub settings: RoomSettings,
    /// How many are in it.
    pub members: u8,
    /// Whether a join would be accepted right now.
    pub joinable: bool,
    /// The owner's machine runs this room's race, not the server ([`Message::HostRoom`]).
    pub player_hosted: bool,
    /// The host's race mods the person listing has not installed: why the room, otherwise
    /// theirs, cannot be joined (ADR-0103). Empty for every other room.
    pub missing: Vec<oag_replay::RaceMod>,
    /// The host's race mods the person listing has another version of: they cannot join
    /// either (ADR-0119).
    pub differing: Vec<oag_replay::RaceMod>,
    /// [`Snapshot::family`].
    pub family: String,
    /// [`Snapshot::circuit`].
    pub circuit: String,
}

/// What a player who hosts a room's race says of the host: where it listens and who signs for
/// it (`docs/architecture/adr/0092-a-player-hosted-race-is-a-room-whose-owner-runs-the-race-host.md`,
/// decision 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostOffer {
    /// The UDP port the host listens on, at the address its lobby link comes from.
    pub port: u16,
    /// SHA-256 of the host's certificate.
    pub cert_hash: [u8; 32],
    /// The player's Ed25519 public key.
    pub key: [u8; 32],
    /// The player's signature over [`HostOffer::statement`].
    pub signature: [u8; 64],
}

impl HostOffer {
    /// The bytes a host signs: a tag, the lobby it registers with (its certificate's hash), the
    /// session token that lobby's welcome issued, and the listener offered.
    #[must_use]
    pub fn statement(lobby: &[u8; 32], token: &str, port: u16, cert_hash: &[u8; 32]) -> Vec<u8> {
        let mut out = b"OAG-HOST-1".to_vec();
        out.extend_from_slice(lobby);
        put_string(&mut out, token);
        out.extend_from_slice(&port.to_le_bytes());
        out.extend_from_slice(cert_hash);
        out
    }

    fn put(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.port.to_le_bytes());
        out.extend_from_slice(&self.cert_hash);
        out.extend_from_slice(&self.key);
        out.extend_from_slice(&self.signature);
    }

    fn take(r: &mut Reader<'_, Le>) -> Result<Self, Malformed> {
        let port = r.u16()?;
        let mut offer = Self {
            port,
            cert_hash: [0; 32],
            key: [0; 32],
            signature: [0; 64],
        };
        offer.cert_hash.copy_from_slice(r.take(32)?);
        offer.key.copy_from_slice(r.take(32)?);
        offer.signature.copy_from_slice(r.take(64)?);
        Ok(offer)
    }
}

/// Why the lobby said no.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The room is full.
    Full,
    /// The room has pressed START: "This game has already started".
    Started,
    /// This client lacks the room's title or speaks another build.
    Content,
    /// The lobby speaks another protocol.
    Version,
    /// No such room.
    NoSuchRoom,
    /// Only the room's owner can do that.
    NotOwner,
    /// START needs more people in the room.
    NeedPlayers,
    /// START needs every person's pick made.
    NotReady,
    /// The name is empty, too long, or in use by another session.
    BadName,
    /// This client is not in a room.
    NotInRoom,
    /// This client is already in a room.
    InRoom,
    /// The settings name something this server cannot race.
    BadSettings,
    /// The room's owner removed this person from it, and the room remembers.
    Kicked,
    /// This player's key or address is on the lobby's ban list: no hosting.
    Banned,
    /// The lobby could not reach the port a host offered.
    Unreachable,
    /// A host's offer is unsigned, wrongly signed, or one too many.
    BadHost,
    /// The title is one this lobby does not offer online (`Title::online_by_default`).
    NotOffered,
    /// The lobby was asked to stop: it takes no new arrival and starts no race.
    Closing,
    /// No way to the host's machine was found from this client's network.
    NoPath,
    /// The room takes another title of the family, and this install lacks its content.
    LacksContent,
    /// The room is open to the whole family, which does not race that craft.
    FamilyOnly,
}

impl Refusal {
    const ALL: [Self; 21] = [
        Self::Full,
        Self::Started,
        Self::Content,
        Self::Version,
        Self::NoSuchRoom,
        Self::NotOwner,
        Self::NeedPlayers,
        Self::NotReady,
        Self::BadName,
        Self::NotInRoom,
        Self::InRoom,
        Self::BadSettings,
        Self::Kicked,
        Self::Banned,
        Self::Unreachable,
        Self::BadHost,
        Self::NotOffered,
        Self::Closing,
        Self::NoPath,
        Self::LacksContent,
        Self::FamilyOnly,
    ];

    fn from_byte(byte: u8) -> Result<Self, Malformed> {
        Self::ALL
            .get(usize::from(byte))
            .copied()
            .ok_or(Malformed("unknown refusal code"))
    }

    fn byte(self) -> u8 {
        Self::ALL
            .iter()
            .position(|&code| code == self)
            .map_or(0, |i| u8::try_from(i).unwrap_or(0))
    }
}

/// The lobby's messages, both ways.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// Client to lobby, first: the protocol, a chosen name, the titles this machine can
    /// race (so the list shows only rooms it can join), and a session token to take a
    /// session over (empty for a new one).
    Hello {
        /// [`PROTOCOL`] as the client speaks it.
        protocol: u16,
        /// The chosen name.
        name: String,
        /// What this machine can race, one per title it has an image for.
        titles: Vec<Edition>,
        /// A token an earlier [`Self::Welcome`] issued, empty for none.
        token: String,
        /// The player's Ed25519 public key, all zero for none: what a player-hosted race checks
        /// this person's signed inputs against.
        key: [u8; 32],
        /// `key`'s signature over this connection and `name`
        /// (`online::hostkey::hello_statement`), all zero for none: what lets
        /// a relaunched game take its name back from its own earlier session.
        proof: [u8; 64],
    },
    /// Client to lobby: send [`Self::Rooms`].
    ListRooms,
    /// Client to lobby: open a room and own it.
    CreateRoom(RoomSettings),
    /// Client to lobby: join a room.
    JoinRoom {
        /// The room.
        room: u32,
    },
    /// Owner to lobby: change the settings (everyone's pick is cleared, as in Omega's lobby).
    Edit(RoomSettings),
    /// Client to lobby: pick a team and say ready (or take the ready back).
    Ready {
        /// The team, as `--team` spells it.
        team: String,
        /// The skin picked for it ([`crate::wire::Pick::livery`]).
        livery: String,
        /// Ready or not.
        ready: bool,
        /// The Pilot Assist level this person flies with if the room allows it, as the index
        /// into `oag_physics::pilot_assist::Level::ALL`.
        assist: u8,
    },
    /// Owner to lobby: press START.
    Start,
    /// Client to lobby: leave the room.
    Leave,
    /// Client to lobby: race again with the same settings. The sender is ready with the team
    /// last picked (also while the race is still running, taking effect when it ends); from
    /// the owner it also arms the start, which fires once everyone is ready.
    Rematch,
    /// Owner to lobby: remove the named person from the room. The room refuses them back.
    Kick {
        /// The person's name.
        name: String,
    },
    /// Client to lobby: open a room and own it, with this machine as its race host. The lobby
    /// checks the signature and its ban list and dials the offered port before the room exists.
    HostRoom {
        /// The room's settings.
        settings: RoomSettings,
        /// Where the host listens, signed.
        offer: HostOffer,
        /// When the port does not answer, open a way through this host's router instead
        /// ([`Self::OpenPath`]). A host asks for it on its last try.
        punch: bool,
    },
    /// Client to lobby: the answer to [`Self::TryPath`], whether the host's machine answered.
    PathTried {
        /// The ticket tried.
        ticket: String,
        /// Whether it did.
        reached: bool,
    },
    /// Host to lobby: the race of [`Self::Launch`] is loaded and its seats may dial. Sent again
    /// once a second while the race runs, as the host's sign of life.
    HostUp {
        /// The room.
        room: u32,
    },
    /// Client to lobby: one part of a case against a player host (`crate::fair::Proof`'s bytes
    /// in [`REPORT_PART_BYTES`] parts, in order).
    Report {
        /// The room whose race it is.
        room: u32,
        /// This part's index.
        part: u16,
        /// How many parts the proof has.
        parts: u16,
        /// The part's bytes.
        bytes: Vec<u8>,
    },
    /// Host to lobby: the answer to [`Self::ShowInput`], the signed input datagram (encoded) or
    /// empty for none.
    InputShown {
        /// The room.
        room: u32,
        /// The seat asked about.
        seat: u8,
        /// The tick asked about.
        tick: u32,
        /// The datagram's bytes.
        datagram: Vec<u8>,
    },
    /// Host to lobby: the hosted race is over, and why.
    HostOver {
        /// The room.
        room: u32,
        /// Why it ended.
        reason: String,
        /// The host's final board, empty when nobody was placed.
        board: Board,
    },
    /// Lobby to client: the session, with the token that takes it over after a dropped link.
    Welcome {
        /// The session token.
        token: String,
        /// The name as the lobby accepted it.
        name: String,
        /// The titles this server races.
        titles: Vec<String>,
    },
    /// Lobby to client: the rooms this client can join (or see).
    Rooms(Vec<RoomInfo>),
    /// Lobby to client: the room the client is in, pushed on every change.
    Room(Snapshot),
    /// Lobby to client: no longer in a room, and why (a race ended, the room closed).
    Left {
        /// Why.
        reason: String,
    },
    /// Lobby to the owner of a player-hosted room: run this race. The host answers
    /// [`Self::HostUp`] once it has loaded it, and [`Self::HostOver`] when it ends.
    Launch {
        /// The room.
        room: u32,
        /// The race and its seats, as a race child is told them.
        job: RaceJob,
    },
    /// Lobby to a player host: show the signed datagram behind the input the race confirmed for
    /// `seat` at `tick` ([`Self::InputShown`]); its seat says it never sent it.
    ShowInput {
        /// The room.
        room: u32,
        /// The seat.
        seat: u8,
        /// The tick.
        tick: u32,
    },
    /// Lobby to a player host whose port does not answer: connect again from the hosting socket
    /// and say `ticket` there ([`PathMessage::Open`]), so the lobby sees the address the host's
    /// router gives it.
    OpenPath {
        /// The ticket.
        ticket: String,
    },
    /// Lobby to a guest who joined such a host's room: find out whether the host can be reached
    /// from here, with `ticket`, and say [`Self::PathTried`].
    TryPath {
        /// The ticket.
        ticket: String,
    },
    /// Lobby to client: the race is up. Reconnect to `host` on `port`, trusting only
    /// `cert_hash`, and say the seat `token` in the race hello. The lobby link stays open.
    Handoff {
        /// The address the race is on: empty for the host the lobby was dialled on, else a
        /// player host's address as the lobby saw it.
        host: String,
        /// The race's UDP port.
        port: u16,
        /// SHA-256 of the race server's certificate.
        cert_hash: [u8; 32],
        /// The seat token for [`super::Control::Hello`].
        token: String,
        /// The name the seat is under.
        name: String,
        /// `crate::fair::params_hash` of the race the lobby issued: a welcome naming another
        /// race is refused.
        params: [u8; 32],
        /// A player host's public key, which signs its checkpoints; all zero for a server race.
        host_key: [u8; 32],
        /// The host is behind a router that lets in only whom it has sent to: ask the lobby for
        /// the way with the seat `token` ([`PathMessage::Open`]) rather than dial `host`.
        punched: bool,
    },
    /// Lobby to the person making a server room: what of their mods it will not race. With
    /// `absent` or `differing` not empty the room was not made.
    RoomMods {
        /// Race mods of theirs the server does not hold.
        absent: Vec<oag_replay::RaceMod>,
        /// The server's own entry of each mod of theirs it holds another version of.
        differing: Vec<oag_replay::RaceMod>,
        /// Mods of theirs that run code, left out of the room.
        left_out: Vec<oag_replay::RaceMod>,
    },
    /// Lobby to client: refused, and why.
    Rejected {
        /// The named reason.
        code: Refusal,
        /// A line for the screen.
        text: String,
    },
}

/// The most bytes one [`Message::Report`] part carries: well under the reliable stream's
/// 256 KiB message, and one a poll keeps a long proof inside a lobby link's 1 MiB send queue.
/// Chosen.
pub const REPORT_PART_BYTES: usize = 128 << 10;

/// What the lobby tells a race process it brought up: the race, and who sits where with
/// the token each person must say in their race hello. Written to the child's standard
/// input as one hex line (not argv, where any local user can read the tokens).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaceJob {
    /// The race.
    pub params: RaceParams,
    /// `(name, seat token)` by seat.
    pub seats: Vec<(String, String)>,
    /// Each seat's player key as its lobby hello named it, by seat, all zero for none. A player
    /// host takes only inputs signed by it.
    pub keys: Vec<[u8; 32]>,
}

impl RaceJob {
    /// The job as bytes.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.params.put(&mut out);
        out.push(u8::try_from(self.seats.len()).unwrap_or(u8::MAX));
        for (name, token) in self.seats.iter().take(usize::from(u8::MAX)) {
            put_string(&mut out, name);
            put_string(&mut out, token);
        }
        out.push(u8::try_from(self.keys.len()).unwrap_or(u8::MAX));
        for key in self.keys.iter().take(usize::from(u8::MAX)) {
            out.extend_from_slice(key);
        }
        out
    }

    /// Parses the job.
    ///
    /// # Errors
    ///
    /// [`Malformed`] for truncated bytes or bytes left over.
    pub fn decode(bytes: &[u8]) -> Result<Self, Malformed> {
        let mut r = Reader::new(bytes);
        let job = Self::take(&mut r)?;
        r.end()?;
        Ok(job)
    }

    fn take(r: &mut Reader<'_, Le>) -> Result<Self, Malformed> {
        let params = RaceParams::take(r)?;
        let count = r.u8()?;
        let seats = (0..count)
            .map(|_| Ok((r.string()?, r.string()?)))
            .collect::<Result<Vec<_>, Malformed>>()?;
        let count = r.u8()?;
        let keys = (0..count)
            .map(|_| take_key(r))
            .collect::<Result<Vec<_>, Malformed>>()?;
        Ok(Self {
            params,
            seats,
            keys,
        })
    }

    /// The job as one line of hex.
    #[must_use]
    pub fn to_line(&self) -> String {
        super::to_hex(&self.encode())
    }

    /// Parses [`Self::to_line`].
    ///
    /// # Errors
    ///
    /// [`Malformed`] for odd or non-hex text, or bytes that are not a job.
    pub fn from_line(line: &str) -> Result<Self, Malformed> {
        Self::decode(&super::from_hex(line)?)
    }
}

fn take_key(r: &mut Reader<'_, Le>) -> Result<[u8; 32], Malformed> {
    let mut key = [0; 32];
    key.copy_from_slice(r.take(32)?);
    Ok(key)
}

fn put_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    let len = bytes.len().min(u32::MAX as usize);
    out.extend_from_slice(&u32::try_from(len).unwrap_or(u32::MAX).to_le_bytes());
    out.extend_from_slice(&bytes[..len]);
}

fn take_signature(r: &mut Reader<'_, Le>) -> Result<[u8; 64], Malformed> {
    let mut signature = [0; 64];
    signature.copy_from_slice(r.take(64)?);
    Ok(signature)
}

fn take_bytes(r: &mut Reader<'_, Le>) -> Result<Vec<u8>, Malformed> {
    let len = r.u32()? as usize;
    Ok(r.take(len)?.to_vec())
}

fn put_editions(out: &mut Vec<u8>, list: &[Edition]) {
    out.push(u8::try_from(list.len()).unwrap_or(u8::MAX));
    for e in list.iter().take(usize::from(u8::MAX)) {
        put_string(out, &e.title);
        put_string(out, &e.platform);
        out.extend_from_slice(&e.content.to_le_bytes());
        put_string(out, &e.build);
        put_string(out, &e.family);
        super::put_craft(out, &e.flies);
        crate::race_mods::put(out, &e.mods);
        crate::race_mods::put_installed(out, &e.installed);
        let code = &e.runs_code[..e.runs_code.len().min(crate::race_mods::MAX_MODS)];
        out.push(u8::try_from(code.len()).unwrap_or(u8::MAX));
        for hash in code {
            out.extend_from_slice(hash);
        }
    }
}

fn take_editions(r: &mut Reader<'_, Le>) -> Result<Vec<Edition>, Malformed> {
    let count = r.u8()?;
    (0..count)
        .map(|_| {
            Ok(Edition {
                title: r.string()?,
                platform: r.string()?,
                content: r.u64()?,
                build: r.string()?,
                family: r.string()?,
                flies: super::take_craft(r)?,
                mods: crate::race_mods::take(r)?,
                installed: crate::race_mods::take_installed(r)?,
                runs_code: take_hashes(r)?,
            })
        })
        .collect()
}

fn take_hashes(r: &mut Reader<'_, Le>) -> Result<Vec<[u8; 32]>, Malformed> {
    let count = usize::from(r.u8()?);
    if count > crate::race_mods::MAX_MODS {
        return Err(Malformed("too many race mods"));
    }
    (0..count).map(|_| take_key(r)).collect()
}

fn put_settings(out: &mut Vec<u8>, s: &RoomSettings) {
    for text in [&s.title, &s.track, &s.class, &s.mode] {
        put_string(out, text);
    }
    out.push(s.max_players);
    out.push(u8::from(s.opponents));
    out.push(s.laps);
    out.push(u8::from(s.no_barrel_rolls));
    out.push(u8::from(s.pilot_assist));
    out.push(u8::from(s.weapons));
    out.push(s.zone_target);
    put_string(out, &s.eliminator_rules);
    out.extend_from_slice(&s.eliminator_score_target.to_le_bytes());
    out.push(s.eliminator_kill_target);
    put_strings(
        out,
        &s.legs[..s.legs.len().min(crate::series::MAX_LEGS - 1)],
    );
}

fn take_settings(r: &mut Reader<'_, Le>) -> Result<RoomSettings, Malformed> {
    Ok(RoomSettings {
        title: r.string()?,
        track: r.string()?,
        class: r.string()?,
        mode: r.string()?,
        max_players: r.u8()?,
        opponents: r.u8()? != 0,
        laps: r.u8()?,
        no_barrel_rolls: r.u8()? != 0,
        pilot_assist: r.u8()? != 0,
        weapons: r.u8()? != 0,
        zone_target: r.u8()?,
        eliminator_rules: r.string()?,
        eliminator_score_target: r.u16()?,
        eliminator_kill_target: r.u8()?,
        legs: take_legs(r)?,
    })
}

fn take_legs(r: &mut Reader<'_, Le>) -> Result<Vec<String>, Malformed> {
    let count = usize::from(r.u8()?);
    if count >= crate::series::MAX_LEGS {
        return Err(Malformed("more legs than a tournament has"));
    }
    (0..count).map(|_| r.string()).collect()
}

fn put_strings(out: &mut Vec<u8>, list: &[String]) {
    out.push(u8::try_from(list.len()).unwrap_or(u8::MAX));
    for text in list.iter().take(usize::from(u8::MAX)) {
        put_string(out, text);
    }
}

fn take_strings(r: &mut Reader<'_, Le>) -> Result<Vec<String>, Malformed> {
    let count = r.u8()?;
    (0..count).map(|_| r.string()).collect()
}

fn put_phase(out: &mut Vec<u8>, phase: Phase) {
    match phase {
        Phase::Open => out.push(0),
        Phase::Queued { position } => {
            out.push(1);
            out.extend_from_slice(&position.to_le_bytes());
        }
        Phase::Countdown { millis } => {
            out.push(2);
            out.extend_from_slice(&millis.to_le_bytes());
        }
        Phase::Racing => out.push(3),
    }
}

fn take_phase(r: &mut Reader<'_, Le>) -> Result<Phase, Malformed> {
    Ok(match r.u8()? {
        0 => Phase::Open,
        1 => Phase::Queued { position: r.u16()? },
        2 => Phase::Countdown { millis: r.u32()? },
        3 => Phase::Racing,
        _ => return Err(Malformed("unknown room phase")),
    })
}

impl Message {
    /// The message's bytes, without the stream's length prefix.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Self::Hello {
                protocol,
                name,
                titles,
                token,
                key,
                proof,
            } => {
                out.push(0x20);
                out.extend_from_slice(&MAGIC);
                out.extend_from_slice(&protocol.to_le_bytes());
                put_string(&mut out, name);
                put_editions(&mut out, titles);
                put_string(&mut out, token);
                out.extend_from_slice(key);
                out.extend_from_slice(proof);
            }
            Self::ListRooms => out.push(0x21),
            Self::CreateRoom(settings) => {
                out.push(0x22);
                put_settings(&mut out, settings);
            }
            Self::JoinRoom { room } => {
                out.push(0x23);
                out.extend_from_slice(&room.to_le_bytes());
            }
            Self::Edit(settings) => {
                out.push(0x24);
                put_settings(&mut out, settings);
            }
            Self::Ready {
                team,
                livery,
                ready,
                assist,
            } => {
                out.push(0x25);
                put_string(&mut out, team);
                put_string(&mut out, livery);
                out.push(u8::from(*ready));
                out.push(*assist);
            }
            Self::Start => out.push(0x26),
            Self::Leave => out.push(0x27),
            Self::Rematch => out.push(0x28),
            Self::Kick { name } => {
                out.push(0x29);
                put_string(&mut out, name);
            }
            Self::HostRoom {
                settings,
                offer,
                punch,
            } => {
                out.push(0x2A);
                put_settings(&mut out, settings);
                offer.put(&mut out);
                out.push(u8::from(*punch));
            }
            Self::HostUp { room } => {
                out.push(0x2B);
                out.extend_from_slice(&room.to_le_bytes());
            }
            Self::HostOver {
                room,
                reason,
                board,
            } => {
                out.push(0x2C);
                out.extend_from_slice(&room.to_le_bytes());
                put_string(&mut out, reason);
                board.put(&mut out);
            }
            Self::Report {
                room,
                part,
                parts,
                bytes,
            } => {
                out.push(0x2D);
                out.extend_from_slice(&room.to_le_bytes());
                out.extend_from_slice(&part.to_le_bytes());
                out.extend_from_slice(&parts.to_le_bytes());
                put_bytes(&mut out, bytes);
            }
            Self::InputShown {
                room,
                seat,
                tick,
                datagram,
            } => {
                out.push(0x2E);
                out.extend_from_slice(&room.to_le_bytes());
                out.push(*seat);
                out.extend_from_slice(&tick.to_le_bytes());
                put_bytes(&mut out, datagram);
            }
            Self::ShowInput { room, seat, tick } => {
                out.push(0x37);
                out.extend_from_slice(&room.to_le_bytes());
                out.push(*seat);
                out.extend_from_slice(&tick.to_le_bytes());
            }
            Self::Launch { room, job } => {
                out.push(0x36);
                out.extend_from_slice(&room.to_le_bytes());
                out.extend_from_slice(&job.encode());
            }
            Self::Welcome {
                token,
                name,
                titles,
            } => {
                out.push(0x30);
                put_string(&mut out, token);
                put_string(&mut out, name);
                put_strings(&mut out, titles);
            }
            Self::Rooms(rooms) => {
                out.push(0x31);
                out.extend_from_slice(
                    &u16::try_from(rooms.len()).unwrap_or(u16::MAX).to_le_bytes(),
                );
                for room in rooms.iter().take(usize::from(u16::MAX)) {
                    out.extend_from_slice(&room.id.to_le_bytes());
                    put_string(&mut out, &room.owner);
                    put_settings(&mut out, &room.settings);
                    out.push(room.members);
                    out.push(u8::from(room.joinable));
                    out.push(u8::from(room.player_hosted));
                    crate::race_mods::put(&mut out, &room.missing);
                    crate::race_mods::put(&mut out, &room.differing);
                    put_string(&mut out, &room.family);
                    put_string(&mut out, &room.circuit);
                }
            }
            Self::Room(room) => {
                out.push(0x32);
                out.extend_from_slice(&room.id.to_le_bytes());
                put_settings(&mut out, &room.settings);
                out.push(u8::try_from(room.members.len()).unwrap_or(u8::MAX));
                for member in room.members.iter().take(usize::from(u8::MAX)) {
                    put_string(&mut out, &member.name);
                    put_string(&mut out, &member.team);
                    out.push(u8::from(member.ready));
                    out.push(u8::from(member.owner));
                }
                put_phase(&mut out, room.phase);
                put_string(&mut out, &room.note);
                room.board.put(&mut out);
                out.push(u8::from(room.rematch));
                out.push(u8::from(room.player_hosted));
                put_string(&mut out, &room.family);
                put_string(&mut out, &room.circuit);
                out.push(room.leg);
                super::put_craft(&mut out, &room.flies);
            }
            Self::Left { reason } => {
                out.push(0x33);
                put_string(&mut out, reason);
            }
            Self::Handoff {
                host,
                port,
                cert_hash,
                token,
                name,
                params,
                host_key,
                punched,
            } => {
                out.push(0x34);
                put_string(&mut out, host);
                out.extend_from_slice(&port.to_le_bytes());
                out.extend_from_slice(cert_hash);
                put_string(&mut out, token);
                put_string(&mut out, name);
                out.extend_from_slice(params);
                out.extend_from_slice(host_key);
                out.push(u8::from(*punched));
            }
            Self::RoomMods {
                absent,
                differing,
                left_out,
            } => {
                out.push(0x38);
                crate::race_mods::put(&mut out, absent);
                crate::race_mods::put(&mut out, differing);
                crate::race_mods::put(&mut out, left_out);
            }
            Self::OpenPath { ticket } => {
                out.push(0x39);
                put_string(&mut out, ticket);
            }
            Self::TryPath { ticket } => {
                out.push(0x3A);
                put_string(&mut out, ticket);
            }
            Self::PathTried { ticket, reached } => {
                out.push(0x2F);
                put_string(&mut out, ticket);
                out.push(u8::from(*reached));
            }
            Self::Rejected { code, text } => {
                out.push(0x35);
                out.push(code.byte());
                put_string(&mut out, text);
            }
        }
        out
    }

    /// Parses one message.
    ///
    /// # Errors
    ///
    /// [`Malformed`] for a truncated or unknown message, a hello without the magic, or
    /// bytes left over.
    pub fn decode(bytes: &[u8]) -> Result<Self, Malformed> {
        let mut r = Reader::new(bytes);
        let message = match r.u8()? {
            0x20 => {
                if r.take(4)? != MAGIC {
                    return Err(Malformed("lobby hello without the OAGL magic"));
                }
                Self::Hello {
                    protocol: r.u16()?,
                    name: r.string()?,
                    titles: take_editions(&mut r)?,
                    token: r.string()?,
                    key: take_key(&mut r)?,
                    proof: take_signature(&mut r)?,
                }
            }
            0x21 => Self::ListRooms,
            0x22 => Self::CreateRoom(take_settings(&mut r)?),
            0x23 => Self::JoinRoom { room: r.u32()? },
            0x24 => Self::Edit(take_settings(&mut r)?),
            0x25 => Self::Ready {
                team: r.string()?,
                livery: super::livery_name(r.string()?),
                ready: r.u8()? != 0,
                assist: r.u8()?,
            },
            0x26 => Self::Start,
            0x27 => Self::Leave,
            0x28 => Self::Rematch,
            0x29 => Self::Kick { name: r.string()? },
            0x2A => Self::HostRoom {
                settings: take_settings(&mut r)?,
                offer: HostOffer::take(&mut r)?,
                punch: r.u8()? != 0,
            },
            0x2B => Self::HostUp { room: r.u32()? },
            0x2C => Self::HostOver {
                room: r.u32()?,
                reason: r.string()?,
                board: Board::take(&mut r)?,
            },
            0x2D => Self::Report {
                room: r.u32()?,
                part: r.u16()?,
                parts: r.u16()?,
                bytes: take_bytes(&mut r)?,
            },
            0x2E => Self::InputShown {
                room: r.u32()?,
                seat: r.u8()?,
                tick: r.u32()?,
                datagram: take_bytes(&mut r)?,
            },
            0x37 => Self::ShowInput {
                room: r.u32()?,
                seat: r.u8()?,
                tick: r.u32()?,
            },
            0x36 => Self::Launch {
                room: r.u32()?,
                job: RaceJob::take(&mut r)?,
            },
            0x30 => Self::Welcome {
                token: r.string()?,
                name: r.string()?,
                titles: take_strings(&mut r)?,
            },
            0x31 => {
                let count = r.u16()?;
                let mut rooms = Vec::new();
                for _ in 0..count {
                    rooms.push(RoomInfo {
                        id: r.u32()?,
                        owner: r.string()?,
                        settings: take_settings(&mut r)?,
                        members: r.u8()?,
                        joinable: r.u8()? != 0,
                        player_hosted: r.u8()? != 0,
                        missing: crate::race_mods::take(&mut r)?,
                        differing: crate::race_mods::take(&mut r)?,
                        family: r.string()?,
                        circuit: r.string()?,
                    });
                }
                Self::Rooms(rooms)
            }
            0x32 => {
                let id = r.u32()?;
                let settings = take_settings(&mut r)?;
                let count = r.u8()?;
                let mut members = Vec::new();
                for _ in 0..count {
                    members.push(Member {
                        name: r.string()?,
                        team: r.string()?,
                        ready: r.u8()? != 0,
                        owner: r.u8()? != 0,
                    });
                }
                Self::Room(Snapshot {
                    id,
                    settings,
                    members,
                    phase: take_phase(&mut r)?,
                    note: r.string()?,
                    board: Board::take(&mut r)?,
                    rematch: r.u8()? != 0,
                    player_hosted: r.u8()? != 0,
                    family: r.string()?,
                    circuit: r.string()?,
                    leg: r.u8()?,
                    flies: super::take_craft(&mut r)?,
                })
            }
            0x33 => Self::Left {
                reason: r.string()?,
            },
            0x34 => {
                let host = r.string()?;
                let port = r.u16()?;
                let mut cert_hash = [0; 32];
                cert_hash.copy_from_slice(r.take(32)?);
                Self::Handoff {
                    host,
                    port,
                    cert_hash,
                    token: r.string()?,
                    name: r.string()?,
                    params: take_key(&mut r)?,
                    host_key: take_key(&mut r)?,
                    punched: r.u8()? != 0,
                }
            }
            0x38 => Self::RoomMods {
                absent: crate::race_mods::take(&mut r)?,
                differing: crate::race_mods::take(&mut r)?,
                left_out: crate::race_mods::take(&mut r)?,
            },
            0x39 => Self::OpenPath {
                ticket: r.string()?,
            },
            0x3A => Self::TryPath {
                ticket: r.string()?,
            },
            0x2F => Self::PathTried {
                ticket: r.string()?,
                reached: r.u8()? != 0,
            },
            0x35 => Self::Rejected {
                code: Refusal::from_byte(r.u8()?)?,
                text: r.string()?,
            },
            _ => return Err(Malformed("unknown lobby message")),
        };
        r.end()?;
        Ok(message)
    }

    /// The hello a client opens with.
    #[must_use]
    pub fn hello(
        name: &str,
        titles: &[Edition],
        token: &str,
        key: [u8; 32],
        proof: [u8; 64],
    ) -> Self {
        Self::Hello {
            protocol: PROTOCOL,
            name: name.to_string(),
            titles: titles.to_vec(),
            token: token.to_string(),
            key,
            proof,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> RoomSettings {
        RoomSettings {
            legs: Vec::new(),
            title: "Wipeout Pulse".into(),
            track: "01_Track".into(),
            class: "VENOM".into(),
            mode: "single_race".into(),
            max_players: 4,
            opponents: true,
            laps: 3,
            no_barrel_rolls: true,
            pilot_assist: true,
            weapons: true,
            zone_target: 30,
            eliminator_rules: "fury".into(),
            eliminator_score_target: 400,
            eliminator_kill_target: 15,
        }
    }

    #[test]
    fn every_lobby_message_round_trips() {
        let messages = [
            Message::hello(
                "ann",
                &[
                    Edition {
                        flies: Vec::new(),
                        family: String::new(),
                        mods: Vec::new(),
                        installed: Vec::new(),
                        runs_code: vec![[6; 32]],
                        title: "Wipeout Pulse".into(),
                        platform: "PSP".into(),
                        content: 0xABCD,
                        build: "0.1.0 (abc1234)".into(),
                    },
                    Edition::default(),
                ],
                "tok",
                [0x5A; 32],
                [0x3C; 64],
            ),
            Message::Report {
                room: 4,
                part: 1,
                parts: 3,
                bytes: vec![1, 2, 3],
            },
            Message::InputShown {
                room: 4,
                seat: 1,
                tick: 300,
                datagram: vec![0x12, 9],
            },
            Message::ShowInput {
                room: 4,
                seat: 1,
                tick: 300,
            },
            Message::ListRooms,
            Message::RoomMods {
                absent: vec![oag_replay::RaceMod {
                    id: "a".into(),
                    ..oag_replay::RaceMod::default()
                }],
                differing: Vec::new(),
                left_out: Vec::new(),
            },
            Message::CreateRoom(settings()),
            Message::JoinRoom { room: 9 },
            Message::Edit(settings()),
            Message::Ready {
                livery: String::new(),
                team: "Feisar".into(),
                ready: true,
                assist: 0,
            },
            Message::Start,
            Message::Leave,
            Message::Rematch,
            Message::Kick { name: "bob".into() },
            Message::Welcome {
                token: "abc".into(),
                name: "ann".into(),
                titles: vec!["Wipeout Pulse".into()],
            },
            Message::Rooms(vec![RoomInfo {
                family: String::new(),
                circuit: String::new(),
                id: 3,
                owner: "bob".into(),
                settings: settings(),
                members: 2,
                joinable: false,
                player_hosted: true,
                differing: Vec::new(),
                missing: vec![oag_replay::RaceMod {
                    hash: [7; 32],
                    id: "test.mod".into(),
                    name: "Test".into(),
                    version: "1.0.0".into(),
                    ..oag_replay::RaceMod::default()
                }],
            }]),
            Message::Room(Snapshot {
                flies: Vec::new(),
                family: String::new(),
                circuit: String::new(),
                leg: 0,
                id: 3,
                settings: settings(),
                members: vec![Member {
                    name: "bob".into(),
                    team: String::new(),
                    ready: false,
                    owner: true,
                }],
                phase: Phase::Queued { position: 2 },
                note: "bob is the owner".into(),
                board: Board {
                    rows: vec![crate::wire::board::BoardRow {
                        leg_points: 0,
                        total_points: 0,
                        place: 1,
                        slot: 0,
                        name: "bob".into(),
                        laps: 3,
                        finish_ticks: Some(100),
                        best_lap_ticks: None,
                        eliminations: 1,
                    }],
                },
                rematch: true,
                player_hosted: true,
            }),
            Message::HostRoom {
                settings: settings(),
                offer: HostOffer {
                    port: 4435,
                    cert_hash: [3; 32],
                    key: [4; 32],
                    signature: [5; 64],
                },
                punch: true,
            },
            Message::OpenPath { ticket: "t".into() },
            Message::TryPath { ticket: "t".into() },
            Message::PathTried {
                ticket: "t".into(),
                reached: true,
            },
            Message::HostUp { room: 3 },
            Message::HostOver {
                room: 3,
                reason: "the host left".into(),
                board: Board::default(),
            },
            Message::Left {
                reason: "race over".into(),
            },
            Message::Handoff {
                host: "192.0.2.7".into(),
                port: 60001,
                cert_hash: [7; 32],
                token: "seat".into(),
                name: "ann".into(),
                params: [8; 32],
                host_key: [9; 32],
                punched: true,
            },
        ];
        for message in messages {
            assert_eq!(Message::decode(&message.encode()), Ok(message));
        }
        for phase in [
            Phase::Open,
            Phase::Countdown { millis: 3000 },
            Phase::Racing,
        ] {
            let room = Message::Room(Snapshot {
                flies: Vec::new(),
                family: String::new(),
                circuit: String::new(),
                leg: 0,
                id: 1,
                settings: settings(),
                members: Vec::new(),
                phase,
                note: String::new(),
                board: Board::default(),
                rematch: false,
                player_hosted: false,
            });
            assert_eq!(Message::decode(&room.encode()), Ok(room));
        }
        for code in Refusal::ALL {
            let message = Message::Rejected {
                code,
                text: "no".into(),
            };
            assert_eq!(Message::decode(&message.encode()), Ok(message));
        }
    }

    /// A hello made by hand: the counts a client may claim, past what any list here holds.
    #[test]
    fn a_hello_claiming_an_oversized_mod_list_is_refused_by_name() {
        let edition = |mods: u8, code: u8| {
            let mut out = vec![0x20];
            out.extend_from_slice(&MAGIC);
            out.extend_from_slice(&PROTOCOL.to_le_bytes());
            put_string(&mut out, "x");
            out.push(1);
            put_string(&mut out, "Wipeout Pulse");
            put_string(&mut out, "PSP");
            out.extend_from_slice(&0u64.to_le_bytes());
            put_string(&mut out, "b");
            put_string(&mut out, "");
            crate::wire::put_craft(&mut out, &[]);
            out.push(mods);
            if mods == 0 {
                out.push(0);
                out.push(code);
            }
            out
        };
        for hello in [edition(u8::MAX, 0), edition(0, u8::MAX)] {
            assert_eq!(
                Message::decode(&hello),
                Err(Malformed("too many race mods"))
            );
        }
    }

    #[test]
    fn a_race_job_round_trips_through_its_stdin_line() {
        let job = RaceJob {
            params: RaceParams {
                series: None,
                family: String::new(),
                liveries: Vec::new(),
                mods: Vec::new(),
                title: "Wipeout Pulse".into(),
                track: "01_Track".into(),
                team: "Feisar".into(),
                teams: vec!["Feisar".into(), "Qirex".into()],
                class: "VENOM".into(),
                mode: "single_race".into(),
                difficulty: "elite".into(),
                scheme: "veteran".into(),
                seed: 0xFEED_0000_0000_0001,
                people: 2,
                opponents: false,
                weapons: false,
                laps: 3,
                no_barrel_rolls: true,
                assists: vec![0, 2],
                zone_target: 30,
                eliminator_rules: String::new(),
                eliminator_score_target: 0,
                eliminator_kill_target: 0,
            },
            seats: vec![("ann".into(), "t0".into()), ("bob".into(), "t1".into())],
            keys: vec![[1; 32], [0; 32]],
        };
        assert_eq!(RaceJob::from_line(&job.to_line()), Ok(job));
        assert!(RaceJob::from_line("zz").is_err());
        assert!(RaceJob::from_line("abc").is_err());
    }

    #[test]
    fn a_race_message_and_a_lobby_message_never_parse_as_each_other() {
        let lobby = Message::ListRooms.encode();
        assert!(super::super::Control::decode(&lobby).is_err());
        let race = super::super::Control::Start { lead_ticks: 1 }.encode();
        assert!(Message::decode(&race).is_err());
    }

    #[test]
    fn a_truncated_or_unmagicked_hello_is_refused_by_name() {
        let hello = Message::hello("x", &[], "", [0; 32], [0; 64]).encode();
        assert_eq!(
            Message::decode(&hello[..hello.len() - 1]),
            Err(Malformed("truncated"))
        );
        let mut wrong = hello;
        wrong[1] = b'X';
        assert!(Message::decode(&wrong).is_err());
    }
}
