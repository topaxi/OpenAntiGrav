//! The wire messages, version 1, and their byte encoding.
//!
//! Two channel kinds, two message families: [`Control`] goes on the one
//! reliable, ordered stream (join, start, resend, end) and [`Datagram`] on the
//! unreliable datagrams (each tick's input up, each tick's confirmed inputs and
//! state hash down). Every message is little-endian, hand-encoded, and refused by
//! name when it does not parse; an `f32` crosses as its exact bits, so the value a
//! server applies is the value the client predicted with.
//!
//! **The server sends inputs, not state.** A `RaceSim` snapshot is about 28 KiB over a
//! shared track of 1.3 to 5.1 MiB, and a datagram about 1,400 bytes. The simulation is deterministic
//! (ADR-0002), so a client that starts from the same content and seed and applies
//! the same inputs arrives at the same state; the server sends, per tick, the
//! inputs it *applied* to every person's craft (its choice, after its own buffering
//! and repeat-on-empty, which is where its authority lies) and the state hash it
//! arrived at, which the client checks. A hash that disagrees is a determinism bug
//! or different content, never a misprediction. Chosen, not measured.

use oag_bytes::{Le, Reader};
use oag_gameplay::InputSnapshot;
use oag_gameplay::input::Input;

/// The protocol version. A peer speaking another one is refused at the hello, so it goes up once
/// per release whose messages differ from the last one's. Release 0.5 speaks 1.
pub const PROTOCOL: u16 = 2;

/// The first four bytes of a hello, so a stray connection is refused by name.
pub const MAGIC: [u8; 4] = *b"OAGN";

/// One tick of a person's input as it crosses the wire: the held buttons and the
/// four axes. No edges: the server re-derives press and release from the held
/// stream it advances itself (decision 2 of `docs/networking/README.md`), and the
/// client derives its own prediction the same way, through [`Self::snapshot`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Held {
    /// The held button mask.
    pub buttons: u32,
    /// [`InputSnapshot::stick_x`].
    pub stick_x: f32,
    /// [`InputSnapshot::stick_y`].
    pub stick_y: f32,
    /// [`InputSnapshot::airbrake_left`].
    pub airbrake_left: f32,
    /// [`InputSnapshot::airbrake_right`].
    pub airbrake_right: f32,
}

impl Held {
    /// Bytes on the wire.
    pub const BYTES: usize = 20;

    /// What a device's snapshot holds, its axes clamped first.
    #[must_use]
    pub fn of(snapshot: &InputSnapshot) -> Self {
        let snapshot = snapshot.sanitised();
        Self {
            buttons: snapshot.buttons.held_mask(),
            stick_x: snapshot.stick_x,
            stick_y: snapshot.stick_y,
            airbrake_left: snapshot.airbrake_left,
            airbrake_right: snapshot.airbrake_right,
        }
    }

    /// The snapshot this tick applies, its edges advanced from `edges`: the one
    /// derivation both ends use.
    #[must_use]
    pub fn snapshot(self, edges: &mut Input) -> InputSnapshot {
        edges.begin_frame(self.buttons);
        InputSnapshot {
            buttons: *edges,
            stick_x: self.stick_x,
            stick_y: self.stick_y,
            airbrake_left: self.airbrake_left,
            airbrake_right: self.airbrake_right,
        }
        .sanitised()
    }

    pub(crate) fn put(self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.buttons.to_le_bytes());
        for axis in [
            self.stick_x,
            self.stick_y,
            self.airbrake_left,
            self.airbrake_right,
        ] {
            out.extend_from_slice(&axis.to_bits().to_le_bytes());
        }
    }

    pub(crate) fn take(reader: &mut Reader<'_, Le>) -> Result<Self, Malformed> {
        Ok(Self {
            buttons: reader.u32()?,
            stick_x: reader.f32()?,
            stick_y: reader.f32()?,
            airbrake_left: reader.f32()?,
            airbrake_right: reader.f32()?,
        })
    }
}

/// What a client must load to race on this server: the race's options as names,
/// so a client resolves them against its own copy of the title.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RaceParams {
    /// The title the server opened (`oag_title::Title::name`), checked by name.
    pub title: String,
    /// The family of a mixed room, one that seats another title than [`Self::title`]; empty for
    /// every other race. A mixed room races by the family's rules, and its server sends the
    /// race's state every tick ([`Datagram::State`]), which its clients adopt
    /// (`docs/architecture/adr/0130-a-mixed-room-sends-the-servers-state.md`).
    pub family: String,
    /// The circuit as `--track` names it; in a mixed room, as the family names it
    /// (`oag_title::cross_play::CrossPlay::shared_name`).
    pub track: String,
    /// The team a seat flies when [`Self::teams`] names none for it, as `--team` names it.
    pub team: String,
    /// The team each person flies, in seat order (the first is slot 0); an empty or missing
    /// entry is [`Self::team`]. The hosting game fills it from each person's hello.
    pub teams: Vec<String>,
    /// The skin each person picked, in seat order as [`Self::teams`]: a livery folder of their
    /// team's ([`Pick::livery`]), empty for the team's default paint. Looks only, so it takes no
    /// part in the simulation, its hash or the start check, and no machine checks that the
    /// sender has unlocked it.
    pub liveries: Vec<String>,
    /// The speed class, as the title spells it.
    pub class: String,
    /// [`oag_race::Mode::name`].
    pub mode: String,
    /// [`oag_ai::Difficulty::name`].
    pub difficulty: String,
    /// [`oag_gameplay::ControlScheme::name`]: how every snapshot maps to controls.
    /// One per race in this engine (`RaceSim::set_control_scheme`), so a client flies
    /// the server's, whatever its own settings say.
    pub scheme: String,
    /// The world seed.
    pub seed: u64,
    /// How many people race (each in grid slot `0..people`).
    pub people: u8,
    /// Whether the AI fills the rest of the grid.
    pub opponents: bool,
    /// Whether weapons are on: the room's setting. They are predicted simulation (ADR-0071).
    pub weapons: bool,
    /// Laps the race runs, or 0 for the mode's own (`Options::laps_override`). Chosen: only
    /// the modes that end on laps read it.
    pub laps: u8,
    /// Whether barrel rolls are off for every craft (a room's `Barrel rolls` row). A flag that
    /// reads "off" so the default is the originals' race.
    pub no_barrel_rolls: bool,
    /// The Pilot Assist level each seat flies with, in seat order, as the index into
    /// `oag_physics::pilot_assist::Level::ALL` (`0` off); a missing entry is off. The room
    /// fills it only when it allows the assist.
    pub assists: Vec<u8>,
    /// The Zone race's ending, in zones, or `0` for none (the original's Zone never ends but
    /// on destruction). Only a Zone race reads it.
    pub zone_target: u8,
    /// The Eliminator rule set, as `oag_title::eliminator::RuleSet::name`; empty is the
    /// title's own. Only an Eliminator reads it.
    pub eliminator_rules: String,
    /// The score a FURY Eliminator ends on, or `0` for the rule set's own minimum. Only a
    /// FURY Eliminator reads it.
    pub eliminator_score_target: u16,
    /// The kills a kill-count Eliminator ends on, or `0` for the mode's own. Only an
    /// Eliminator under the title's own rules reads it.
    pub eliminator_kill_target: u8,
    /// The race-changing mods this race mounts, and nothing else that changes a race
    /// (`crate::race_mods`): a player host's, or a server room's own (`crate::server_mods`).
    pub mods: Vec<oag_replay::RaceMod>,
    /// What leg of a Tournament this is, `None` for any other race.
    pub series: Option<crate::series::Series>,
}

/// What a person asks to fly, as a hello and a room's ready say it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pick<'a> {
    /// The team, as `--team` spells it; empty for the host's choice.
    pub team: &'a str,
    /// The livery folder (`livery2`), as `--livery` takes it; empty for the team's default.
    pub livery: &'a str,
    /// The title this machine has open (`oag_title::Title::name`); empty says it is the host's.
    pub title: &'a str,
    /// The family this machine can race in (`oag_title::cross_play::Half`), empty for none.
    pub family: &'a str,
    /// Every craft this machine can fly ([`can_fly`]), which a room holds the others' picks to.
    pub flies: &'a [String],
    /// A hello's person picks in the room: a LAN host counts them ready only once their
    /// pick has arrived.
    pub chooses: bool,
}

impl<'a> From<&'a str> for Pick<'a> {
    fn from(team: &'a str) -> Self {
        Self {
            team,
            ..Self::default()
        }
    }
}

/// The longest livery folder name taken off the wire. Chosen: the longest a title ships is under half.
const LIVERY_MAX: usize = 32;

/// The most craft one machine lists. Chosen: the longest roster, 2048 with its packs, is under
/// a third of it.
pub const FLIES_MAX: usize = 256;

/// The longest craft id in such a list. Chosen: the longest a title ships is under half.
pub const CRAFT_MAX: usize = 48;

/// Whether a machine that listed `craft` can fly `team`. An empty list says nothing, and an
/// empty team is nobody's pick.
#[must_use]
pub fn can_fly(craft: &[String], team: &str) -> bool {
    team.is_empty() || craft.is_empty() || craft.iter().any(|own| own.eq_ignore_ascii_case(team))
}

/// The craft every machine that listed any can fly, in the first list's order.
#[must_use]
pub fn common_craft<'a>(lists: impl IntoIterator<Item = &'a [String]>) -> Vec<String> {
    let mut lists = lists.into_iter().filter(|list| !list.is_empty());
    let mut common = lists.next().map(<[String]>::to_vec).unwrap_or_default();
    for list in lists {
        common.retain(|team| can_fly(list, team));
    }
    common
}

/// A craft list off the wire, cut to its bounds.
pub(crate) fn take_craft(reader: &mut Reader<'_, Le>) -> Result<Vec<String>, Malformed> {
    let count = usize::from(reader.u16()?);
    if count > FLIES_MAX {
        return Err(Malformed("more craft than a machine lists"));
    }
    (0..count)
        .map(|_| {
            let id = reader.string()?;
            (id.len() <= CRAFT_MAX)
                .then_some(id)
                .ok_or(Malformed("a craft id too long"))
        })
        .collect()
}

/// [`take_craft`]'s bytes.
pub(crate) fn put_craft(out: &mut Vec<u8>, craft: &[String]) {
    let listed = craft
        .iter()
        .filter(|id| id.len() <= CRAFT_MAX)
        .take(FLIES_MAX);
    out.extend_from_slice(
        &u16::try_from(listed.clone().count())
            .unwrap_or(0)
            .to_le_bytes(),
    );
    for id in listed {
        put_string(out, id);
    }
}

/// `text` as a livery folder name, empty when it is no plain one. The value is a stranger's, so
/// this is the bound on it wherever a message is read; which folders exist is for the race load
/// to say, against its own title's table.
fn livery_name(text: String) -> String {
    let plain =
        text.len() <= LIVERY_MAX && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if plain { text } else { String::new() }
}

/// The reliable, ordered stream's messages.
#[derive(Debug, Clone, PartialEq)]
// A `Welcome` is sent once a seat: boxing its race would cost every reader of it for no
// saving on a message this rare.
#[allow(clippy::large_enum_variant)]
pub enum Control {
    /// Client to server, first: who is asking, in which protocol.
    Hello {
        /// [`PROTOCOL`] as the client speaks it.
        protocol: u16,
        /// A name for the server's log.
        name: String,
        /// The team this person wants to fly (`--team`'s spelling), empty for the host's choice.
        team: String,
        /// The skin this person wants to fly it in ([`Pick::livery`]).
        livery: String,
        /// The title this person has open ([`Pick::title`]).
        title: String,
        /// The family of titles they can race with ([`Pick::family`]).
        family: String,
        /// The seat token a lobby handed this person for this race, empty on a LAN host or
        /// a plain `oag-server`. A server started with seat tokens seats a hello by it.
        token: String,
        /// Every craft this machine can fly ([`Pick::flies`]).
        flies: Vec<String>,
        /// The pick follows in the room ([`Pick::chooses`]).
        chooses: bool,
    },
    /// Server to client: the seat (grid slot) this client flies, the race, and the
    /// state hash at tick 0 after the race starts, which the client must reproduce.
    Welcome {
        /// The grid slot this client's person flies.
        seat: u8,
        /// The race to load.
        params: RaceParams,
        /// `RaceSim::state_hash` at tick 0, every person's slot marked remote.
        fingerprint: u64,
        /// `RaceSim::circuit_hash` of the server's copy. A client whose copy differs follows
        /// the server's state ([`Self::Ready::follows`]).
        circuit: u64,
        /// `RaceSim::rules_hash` at tick 0, which such a client reproduces instead of
        /// `fingerprint`.
        rules: u64,
    },
    /// Server to client: refused, and why. The connection closes after it.
    Reject {
        /// Why.
        reason: String,
    },
    /// Server to client: refused, because this room takes only titles that hold a family's
    /// content and somebody lacks it. The connection closes after it. Apart from
    /// [`Self::Reject`] because the player reads it, in their own language.
    LacksContent {
        /// The family (`oag_title::cross_play::CrossPlay::family`).
        family: String,
    },
    /// Client to server: loaded, and arrived at this tick-0 hash.
    Ready {
        /// The client's own tick-0 hash: of its state, or of its rules when it follows.
        fingerprint: u64,
        /// The client's copy of the circuit differs from the server's: the server sends this
        /// seat the race's state every tick ([`Datagram::State`]).
        follows: bool,
    },
    /// Server to client: the race clock starts. The server runs its tick 0
    /// `lead_ticks` ticks after sending this; a client starts at once, so it runs
    /// ahead of the server by that lead less half a round trip.
    Start {
        /// The head start, in ticks.
        lead_ticks: u16,
    },
    /// Client to server: confirmed ticks from `from` went missing (more datagrams
    /// lost in a row than the redundancy covers); send them on this stream.
    Resend {
        /// The first tick missing.
        from: u32,
    },
    /// Server to client: confirmed ticks, in reply to [`Self::Resend`].
    Ticks(Confirmed),
    /// Host to client, once a second in a player-hosted race: the host's signature over the
    /// running hash of the first `ticks` confirmed records (`crate::fair::Checkpoint`).
    Checkpoint {
        /// How many records the chain covers.
        ticks: u32,
        /// The running hash after them.
        chain: [u8; 32],
        /// The host's player key over the checkpoint statement.
        signature: [u8; 64],
    },
    /// Server to a client that adopts its states (a mixed room's, or one that follows):
    /// [`Datagram::State`] whole, after resent ticks and before the end.
    State(State),
    /// Either way: the race is over or the peer is leaving.
    End {
        /// Why.
        reason: String,
        /// The server's final board when the race ran to a result, else empty.
        board: board::Board,
    },
}

/// A run of consecutive confirmed ticks: what the server applied and arrived at.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Confirmed {
    /// The tick the first record is for: its inputs were applied with the world at
    /// this tick, and its hash is of the world after (at `first + 1`).
    pub first: u32,
    /// One record per tick from `first`.
    pub ticks: Vec<TickRecord>,
}

/// One confirmed tick.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TickRecord {
    /// `RaceSim::state_hash` after the tick.
    pub hash: u64,
    /// The input the server applied to each person's slot, `0..people` in order.
    pub inputs: Vec<Held>,
    /// The seats whose person is away now, one bit a seat (bit 0 is seat 0). From the tick a
    /// bit first appears, both ends hand that craft to the away driver before the tick runs
    /// ([`crate::race::retire`]); from the tick it clears, to its person through the hand-back
    /// countdown ([`crate::race::return_seats`]). Chosen, not measured.
    pub retired: u8,
}

/// The unreliable datagrams' messages.
#[derive(Debug, Clone, PartialEq)]
pub enum Datagram {
    /// Client to server: this seat's inputs for the ticks from `first`, oldest
    /// first. Several ticks in each, so a lost datagram is covered by the next.
    Inputs {
        /// The sender's seat.
        seat: u8,
        /// The tick the first input is for.
        first: u32,
        /// One input per tick from `first`.
        inputs: Vec<Held>,
        /// The sender's player key over `crate::fair::input_statement`, in a player-hosted
        /// race; `None` elsewhere.
        signature: Option<[u8; 64]>,
    },
    /// Server to client: the newest confirmed ticks (several, for the same
    /// reason), and how far ahead of the server this client's input is arriving.
    Confirmed {
        /// The newest input tick the server holds for the receiver's seat, less the
        /// tick the server is about to run: how many ticks of input are buffered.
        /// Negative when the client's input is arriving late.
        lead: i16,
        /// The ticks.
        confirmed: Confirmed,
    },
    /// Server to a client that adopts its states, every tick: a part of the race's state.
    State(State),
}

/// A mixed room's race state, or one part of it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct State {
    /// The tick the world is at: the record of the tick before it led here.
    pub tick: u32,
    /// Which part this is, below [`Self::parts`].
    pub part: u8,
    /// How many parts the state is cut into, at most [`State::MAX_PARTS`].
    pub parts: u8,
    /// `oag_raceplay::RaceSim::server_state`, or its part.
    pub bytes: Vec<u8>,
}

impl State {
    /// The bytes a part's own header takes in a datagram.
    pub const HEADER: usize = 7;
    /// The most parts a state may be cut into: a full field's largest needs two datagrams, and
    /// a stranger's count must not reserve memory. Chosen.
    pub const MAX_PARTS: u8 = 16;

    fn put(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.tick.to_le_bytes());
        out.push(self.part);
        out.push(self.parts);
        out.extend_from_slice(&self.bytes);
    }

    fn take(reader: &mut Reader<'_, Le>) -> Result<Self, Malformed> {
        let state = Self {
            tick: reader.u32()?,
            part: reader.u8()?,
            parts: reader.u8()?,
            bytes: reader.take(reader.remaining())?.to_vec(),
        };
        if state.part >= state.parts || state.parts > Self::MAX_PARTS {
            return Err(Malformed("a state part outside its state"));
        }
        Ok(state)
    }
}

/// A message that would not parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Malformed(pub &'static str);

impl std::fmt::Display for Malformed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "malformed message: {}", self.0)
    }
}

impl std::error::Error for Malformed {}

impl From<oag_bytes::Truncated> for Malformed {
    fn from(_: oag_bytes::Truncated) -> Self {
        Self("truncated")
    }
}

/// What the wire adds to a little-endian [`Reader`].
pub(crate) trait ReaderExt {
    fn string(&mut self) -> Result<String, Malformed>;
    fn end(&self) -> Result<(), Malformed>;
}

impl ReaderExt for Reader<'_, Le> {
    fn string(&mut self) -> Result<String, Malformed> {
        let len = usize::from(self.u16()?);
        String::from_utf8(self.take(len)?.to_vec()).map_err(|_| Malformed("string is not UTF-8"))
    }

    fn end(&self) -> Result<(), Malformed> {
        if self.is_empty() {
            Ok(())
        } else {
            Err(Malformed("trailing bytes"))
        }
    }
}

pub(crate) fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn from_hex(line: &str) -> Result<Vec<u8>, Malformed> {
    let line = line.trim();
    if !line.len().is_multiple_of(2) {
        return Err(Malformed("job line is not whole bytes"));
    }
    (0..line.len() / 2)
        .map(|i| {
            line.get(2 * i..2 * i + 2)
                .and_then(|pair| u8::from_str_radix(pair, 16).ok())
        })
        .collect::<Option<Vec<u8>>>()
        .ok_or(Malformed("job line is not hex"))
}

pub(crate) fn put_string(out: &mut Vec<u8>, text: &str) {
    let bytes = &text.as_bytes()[..text.len().min(usize::from(u16::MAX))];
    out.extend_from_slice(&u16::try_from(bytes.len()).unwrap_or(u16::MAX).to_le_bytes());
    out.extend_from_slice(bytes);
}

impl Confirmed {
    fn put(&self, out: &mut Vec<u8>) {
        let people = self.ticks.first().map_or(0, |t| t.inputs.len());
        out.extend_from_slice(&self.first.to_le_bytes());
        out.push(u8::try_from(people).unwrap_or(u8::MAX));
        out.extend_from_slice(
            &u16::try_from(self.ticks.len())
                .unwrap_or(u16::MAX)
                .to_le_bytes(),
        );
        for tick in &self.ticks {
            out.extend_from_slice(&tick.hash.to_le_bytes());
            out.push(tick.retired);
            for held in tick.inputs.iter().take(people) {
                held.put(out);
            }
        }
    }

    fn take(reader: &mut Reader<'_, Le>) -> Result<Self, Malformed> {
        let first = reader.u32()?;
        let people = usize::from(reader.u8()?);
        let count = usize::from(reader.u16()?);
        let mut ticks = Vec::with_capacity(count);
        for _ in 0..count {
            let hash = reader.u64()?;
            let retired = reader.u8()?;
            let inputs = (0..people)
                .map(|_| Held::take(reader))
                .collect::<Result<_, _>>()?;
            ticks.push(TickRecord {
                hash,
                inputs,
                retired,
            });
        }
        Ok(Self { first, ticks })
    }

    /// The bytes one tick record costs with `people` people.
    #[must_use]
    pub const fn record_bytes(people: usize) -> usize {
        9 + people * Held::BYTES
    }
}

impl RaceParams {
    pub(crate) fn put(&self, out: &mut Vec<u8>) {
        for text in [
            &self.title,
            &self.track,
            &self.team,
            &self.class,
            &self.mode,
            &self.difficulty,
            &self.scheme,
        ] {
            put_string(out, text);
        }
        out.push(u8::try_from(self.teams.len()).unwrap_or(u8::MAX));
        for team in self.teams.iter().take(usize::from(u8::MAX)) {
            put_string(out, team);
        }
        let liveries = self.liveries.iter().take(oag_gameplay::MAX_PLAYERS);
        out.push(u8::try_from(liveries.len()).unwrap_or(u8::MAX));
        for livery in liveries {
            put_string(out, livery);
        }
        put_string(out, &self.family);
        out.extend_from_slice(&self.seed.to_le_bytes());
        out.push(self.people);
        out.push(u8::from(self.opponents));
        out.push(u8::from(self.weapons));
        out.push(self.laps);
        out.push(u8::from(self.no_barrel_rolls));
        out.push(u8::try_from(self.assists.len()).unwrap_or(u8::MAX));
        out.extend(self.assists.iter().take(usize::from(u8::MAX)));
        out.push(self.zone_target);
        put_string(out, &self.eliminator_rules);
        out.extend_from_slice(&self.eliminator_score_target.to_le_bytes());
        out.push(self.eliminator_kill_target);
        crate::race_mods::put(out, &self.mods);
        out.push(u8::from(self.series.is_some()));
        if let Some(series) = &self.series {
            series.put(out);
        }
    }

    fn take(reader: &mut Reader<'_, Le>) -> Result<Self, Malformed> {
        let title = reader.string()?;
        let track = reader.string()?;
        let team = reader.string()?;
        let class = reader.string()?;
        let mode = reader.string()?;
        let difficulty = reader.string()?;
        let scheme = reader.string()?;
        let count = reader.u8()?;
        let teams = (0..count)
            .map(|_| reader.string())
            .collect::<Result<Vec<_>, _>>()?;
        let count = reader.u8()?;
        let mut liveries = (0..count)
            .map(|_| reader.string().map(livery_name))
            .collect::<Result<Vec<_>, _>>()?;
        liveries.truncate(oag_gameplay::MAX_PLAYERS);
        let family = reader.string()?;
        let seed = reader.u64()?;
        let people = reader.u8()?;
        let opponents = reader.u8()? != 0;
        let weapons = reader.u8()? != 0;
        let laps = reader.u8()?;
        let no_barrel_rolls = reader.u8()? != 0;
        let assist_count = reader.u8()?;
        let assists = (0..assist_count)
            .map(|_| reader.u8())
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            title,
            family,
            track,
            team,
            teams,
            liveries,
            class,
            mode,
            difficulty,
            scheme,
            seed,
            people,
            opponents,
            weapons,
            laps,
            no_barrel_rolls,
            assists,
            zone_target: reader.u8()?,
            eliminator_rules: reader.string()?,
            eliminator_score_target: reader.u16()?,
            eliminator_kill_target: reader.u8()?,
            mods: crate::race_mods::take(reader)?,
            series: match reader.u8()? {
                0 => None,
                _ => Some(crate::series::Series::take(reader)?),
            },
        })
    }
}

impl Control {
    /// The message's bytes, without the stream's length prefix.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Self::Hello {
                protocol,
                name,
                team,
                livery,
                title,
                family,
                token,
                flies,
                chooses,
            } => {
                out.push(1);
                out.extend_from_slice(&MAGIC);
                out.extend_from_slice(&protocol.to_le_bytes());
                put_string(&mut out, name);
                put_string(&mut out, team);
                put_string(&mut out, livery);
                put_string(&mut out, title);
                put_string(&mut out, family);
                put_string(&mut out, token);
                put_craft(&mut out, flies);
                out.push(u8::from(*chooses));
            }
            Self::Welcome {
                seat,
                params,
                fingerprint,
                circuit,
                rules,
            } => {
                out.push(2);
                out.push(*seat);
                params.put(&mut out);
                for hash in [fingerprint, circuit, rules] {
                    out.extend_from_slice(&hash.to_le_bytes());
                }
            }
            Self::Reject { reason } => {
                out.push(3);
                put_string(&mut out, reason);
            }
            Self::LacksContent { family } => {
                out.push(11);
                put_string(&mut out, family);
            }
            Self::Ready {
                fingerprint,
                follows,
            } => {
                out.push(4);
                out.extend_from_slice(&fingerprint.to_le_bytes());
                out.push(u8::from(*follows));
            }
            Self::Start { lead_ticks } => {
                out.push(5);
                out.extend_from_slice(&lead_ticks.to_le_bytes());
            }
            Self::Resend { from } => {
                out.push(6);
                out.extend_from_slice(&from.to_le_bytes());
            }
            Self::Ticks(confirmed) => {
                out.push(7);
                confirmed.put(&mut out);
            }
            Self::End { reason, board } => {
                out.push(8);
                put_string(&mut out, reason);
                board.put(&mut out);
            }
            Self::Checkpoint {
                ticks,
                chain,
                signature,
            } => {
                out.push(9);
                out.extend_from_slice(&ticks.to_le_bytes());
                out.extend_from_slice(chain);
                out.extend_from_slice(signature);
            }
            Self::State(state) => {
                out.push(10);
                state.put(&mut out);
            }
        }
        out
    }

    /// Parses one message.
    ///
    /// # Errors
    ///
    /// [`Malformed`] for a truncated or unknown message, a hello without the
    /// magic, or bytes left over.
    pub fn decode(bytes: &[u8]) -> Result<Self, Malformed> {
        let mut reader = Reader::new(bytes);
        let message = match reader.u8()? {
            1 => {
                if reader.take(4)? != MAGIC {
                    return Err(Malformed("hello without the OAGN magic"));
                }
                let protocol = reader.u16()?;
                if protocol != PROTOCOL {
                    // Another version's hello may go on differently: the number is all its
                    // refusal needs.
                    return Ok(Self::Hello {
                        protocol,
                        name: String::new(),
                        team: String::new(),
                        livery: String::new(),
                        title: String::new(),
                        family: String::new(),
                        token: String::new(),
                        flies: Vec::new(),
                        chooses: false,
                    });
                }
                Self::Hello {
                    protocol,
                    name: reader.string()?,
                    team: reader.string()?,
                    livery: livery_name(reader.string()?),
                    title: reader.string()?,
                    family: reader.string()?,
                    token: reader.string()?,
                    flies: take_craft(&mut reader)?,
                    chooses: reader.u8()? != 0,
                }
            }
            2 => Self::Welcome {
                seat: reader.u8()?,
                params: RaceParams::take(&mut reader)?,
                fingerprint: reader.u64()?,
                circuit: reader.u64()?,
                rules: reader.u64()?,
            },
            3 => Self::Reject {
                reason: reader.string()?,
            },
            11 => Self::LacksContent {
                family: reader.string()?,
            },
            4 => Self::Ready {
                fingerprint: reader.u64()?,
                follows: reader.u8()? != 0,
            },
            5 => Self::Start {
                lead_ticks: reader.u16()?,
            },
            6 => Self::Resend {
                from: reader.u32()?,
            },
            7 => Self::Ticks(Confirmed::take(&mut reader)?),
            8 => Self::End {
                reason: reader.string()?,
                board: board::Board::take(&mut reader)?,
            },
            9 => {
                let ticks = reader.u32()?;
                let mut chain = [0; 32];
                chain.copy_from_slice(reader.take(32)?);
                let mut signature = [0; 64];
                signature.copy_from_slice(reader.take(64)?);
                Self::Checkpoint {
                    ticks,
                    chain,
                    signature,
                }
            }
            10 => Self::State(State::take(&mut reader)?),
            _ => return Err(Malformed("unknown control message")),
        };
        reader.end()?;
        Ok(message)
    }
}

impl Datagram {
    /// The datagram's bytes.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Self::Inputs {
                seat,
                first,
                inputs,
                signature,
            } => {
                out.push(if signature.is_some() { 0x12 } else { 0x10 });
                out.push(*seat);
                out.extend_from_slice(&first.to_le_bytes());
                out.push(u8::try_from(inputs.len()).unwrap_or(u8::MAX));
                for held in inputs.iter().take(usize::from(u8::MAX)) {
                    held.put(&mut out);
                }
                if let Some(signature) = signature {
                    out.extend_from_slice(signature);
                }
            }
            Self::Confirmed { lead, confirmed } => {
                out.push(0x11);
                out.extend_from_slice(&lead.to_le_bytes());
                confirmed.put(&mut out);
            }
            Self::State(state) => {
                out.push(0x13);
                state.put(&mut out);
            }
        }
        out
    }

    /// Parses one datagram.
    ///
    /// # Errors
    ///
    /// [`Malformed`] for a truncated or unknown datagram, or bytes left over.
    pub fn decode(bytes: &[u8]) -> Result<Self, Malformed> {
        let mut reader = Reader::new(bytes);
        let message = match reader.u8()? {
            tag @ (0x10 | 0x12) => {
                let seat = reader.u8()?;
                let first = reader.u32()?;
                let count = usize::from(reader.u8()?);
                let inputs = (0..count)
                    .map(|_| Held::take(&mut reader))
                    .collect::<Result<_, _>>()?;
                let signature = if tag == 0x12 {
                    let mut signature = [0; 64];
                    signature.copy_from_slice(reader.take(64)?);
                    Some(signature)
                } else {
                    None
                };
                Self::Inputs {
                    seat,
                    first,
                    inputs,
                    signature,
                }
            }
            0x11 => {
                let lead = i16::from_le_bytes([reader.u8()?, reader.u8()?]);
                Self::Confirmed {
                    lead,
                    confirmed: Confirmed::take(&mut reader)?,
                }
            }
            0x13 => Self::State(State::take(&mut reader)?),
            _ => return Err(Malformed("unknown datagram")),
        };
        reader.end()?;
        Ok(message)
    }
}

pub mod board;
pub mod online;

#[cfg(test)]
mod tests;
