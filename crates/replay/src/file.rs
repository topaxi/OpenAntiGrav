//! [`Replay`] and its file: a magic, a version, and tagged chunks.
//!
//! ```text
//! "OAGR"  u16 version  u16 reserved (0)
//! chunk*: [u8; 4] tag, u32 length, payload
//!   HEAD  the Header, as TOML text, its first line the `toml-schema` header
//!   INPT  one per recorded slot: u8 slot, then the codec's input stream
//!   HASH  u64 initial hash, varint count, count x u64
//!   EVNT  optional: varint count, then per event varint tick, u8 seat, u8 kind, varint value
//!   GHST  optional: the ghost lap's pose track
//!   POSE  optional: every craft's pose track (`track.rs`)
//!   STAT  optional: a mixed race's server states (`states.rs`)
//!   END_  u64: FNV-1a over every byte before this chunk
//! ```
//!
//! `HEAD` carries the recording's start and end time, which [`Replay::read`] checks against its
//! length ([`Read::times`]).
//!
//! All integers little-endian. **A chunk this version does not know is
//! skipped**, which is how a later version adds a section without making an
//! older build refuse the whole file. The trailing checksum is there for the
//! one failure a state hash cannot see: a file cut short by a crash while it
//! was being written, whose header and first minutes still parse. Writers
//! should still write to a temporary name and rename.

use oag_core::StateHasher;
use oag_gameplay::{InputSnapshot, PlayerInputs};

use crate::codec::{Truncated, decode_inputs, encode_inputs, put_varint};
use crate::event::Event;
use crate::header::{Header, SCHEMA_KIND, SCHEMA_MAJOR};
use crate::pose::GhostLap;
use crate::states::StateTrack;
use crate::times::Times;
use crate::track::PoseTrack;
use oag_bytes::Reader;

/// The version this build writes, and the only one it reads.
///
/// Bumped when a chunk this version *does* know changes meaning. Adding a
/// chunk or a `#[serde(default)]` header field is not a bump.
pub const FORMAT_VERSION: u16 = 1;

/// The first four bytes of a replay file.
pub const MAGIC: &[u8; 4] = b"OAGR";

/// Why a file could not be read.
#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    /// Not a replay at all.
    #[error("not a replay file (bad magic)")]
    BadMagic,
    /// A replay from a format this build does not read.
    #[error("replay format version {0}, this build reads {FORMAT_VERSION}")]
    Version(u16),
    /// Cut short or corrupted.
    #[error(transparent)]
    Truncated(#[from] Truncated),
    /// The checksum does not match: a partial write, or a changed byte.
    #[error("replay checksum mismatch - the file is damaged")]
    Checksum,
    /// The header is not valid TOML for a [`Header`].
    #[error("replay header: {0}")]
    Header(String),
    /// The header's `toml-schema` line names another kind or a major this build does not read.
    #[error("replay header: {0}")]
    Schema(oag_schema::Error),
    /// The chunks parse but disagree with each other.
    #[error("replay is inconsistent: {0}")]
    Inconsistent(String),
}

impl From<oag_bytes::Truncated> for ReadError {
    fn from(err: oag_bytes::Truncated) -> Self {
        Self::Truncated(err.into())
    }
}

/// A recorded run: its header, its inputs, its hashes, and its ghost.
#[derive(Debug, Clone, PartialEq)]
pub struct Replay {
    /// What the run was of.
    pub header: Header,
    /// One stream per entry of [`Header::slots`], in that order, one snapshot
    /// per tick. All the same length.
    pub inputs: Vec<Vec<InputSnapshot>>,
    /// The race's state hash before the first tick.
    ///
    /// **Checked before anything is stepped**, so a replay handed the wrong
    /// track or the wrong class is refused at tick zero rather than a second
    /// in.
    pub initial_hash: u64,
    /// `hashes[i]` is the state hash after tick `(i + 1) * hash_interval`.
    pub hashes: Vec<u64>,
    /// The lap a ghost is drawn from, if this file carries one.
    pub ghost: Option<GhostLap>,
    /// Every craft on the grid, a pose a tick, if the run recorded them (ADR-0087, decision 4).
    /// A picture of the race on the build that recorded it: it plays when the inputs no longer
    /// reproduce the run, and it never starts anything.
    pub pose_track: Option<PoseTrack>,
    /// The changes made to the race between ticks, in the order they were made; each applies
    /// before the tick it names (see [`Event`]).
    pub events: Vec<Event>,
    /// A mixed room's client only: what it takes after re-running a tick, without which its
    /// inputs play another race ([`StateTrack`]). Empty for every other recording.
    pub states: StateTrack,
}

/// A file read by [`Replay::read`], and what the read noticed.
#[derive(Debug, Clone, PartialEq)]
pub struct Read {
    /// The recording.
    pub replay: Replay,
    /// Whether the header carried its `toml-schema` line. A file written before the line existed
    /// loads without it; the caller logs that at `debug`, nobody edits a machine-written chunk.
    pub schema_header: bool,
    /// Whether the header's start and end time fit the recorded ticks. Informational: the file
    /// reads and plays whatever it says.
    pub times: Times,
}

impl Replay {
    /// How many ticks the run recorded.
    #[must_use]
    pub fn ticks(&self) -> u64 {
        self.inputs.first().map_or(0, |stream| stream.len() as u64)
    }

    /// What the tick that advanced the world from `tick` to `tick + 1` was
    /// handed: the recorded slots' snapshots, and nothing in the rest.
    #[must_use]
    pub fn inputs_at(&self, tick: u64) -> PlayerInputs {
        let mut inputs = PlayerInputs::none();
        let Ok(index) = usize::try_from(tick) else {
            return inputs;
        };
        for (&slot, stream) in self.header.slots.iter().zip(&self.inputs) {
            if let Some(snapshot) = stream.get(index) {
                inputs.set(usize::from(slot), *snapshot);
            }
        }
        inputs
    }

    /// The events that apply before tick `tick` runs.
    #[must_use]
    pub fn events_at(&self, tick: u64) -> &[Event] {
        let from = self.events.partition_point(|event| event.tick < tick);
        let to = self.events.partition_point(|event| event.tick <= tick);
        &self.events[from..to]
    }

    /// Drops everything after `ticks`: the inputs, the events of ticks that
    /// no longer run, and the hashes of ticks that are no longer recorded.
    ///
    /// What a ghost file is cut to - a Speed Lap session runs for as many laps
    /// as the player likes, and only the ones up to the end of the ghost's lap
    /// are needed to reproduce it.
    pub fn truncate(&mut self, ticks: u64) {
        let keep = usize::try_from(ticks).unwrap_or(usize::MAX);
        for stream in &mut self.inputs {
            stream.truncate(keep);
        }
        let interval = u64::from(self.header.hash_interval.max(1));
        let hashes = usize::try_from(ticks / interval).unwrap_or(usize::MAX);
        self.hashes.truncate(hashes);
        self.events.retain(|event| event.tick < ticks);
        self.states.truncate(ticks);
        // The start and end time are the whole run's, not the cut's.
        self.header.started_unix_ms = None;
        self.header.ended_unix_ms = None;
        self.header.stopped_ms = 0;
        self.pose_track = self.pose_track.take().map(|track| track.truncated(ticks));
    }

    /// The file's bytes.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());

        let header = toml::to_string(&self.header).expect("a Header always serialises");
        let header = format!(
            "{}\n{header}",
            oag_schema::inline(SCHEMA_KIND, SCHEMA_MAJOR)
        );
        chunk(&mut out, *b"HEAD", header.as_bytes());
        for (&slot, stream) in self.header.slots.iter().zip(&self.inputs) {
            let mut payload = vec![slot];
            payload.extend(encode_inputs(stream));
            chunk(&mut out, *b"INPT", &payload);
        }
        let mut hashes = Vec::with_capacity(16 + self.hashes.len() * 8);
        hashes.extend_from_slice(&self.initial_hash.to_le_bytes());
        put_varint(&mut hashes, self.hashes.len() as u64);
        for hash in &self.hashes {
            hashes.extend_from_slice(&hash.to_le_bytes());
        }
        chunk(&mut out, *b"HASH", &hashes);
        if !self.events.is_empty() {
            let mut events = Vec::new();
            put_varint(&mut events, self.events.len() as u64);
            for event in &self.events {
                put_varint(&mut events, event.tick);
                events.push(event.seat);
                events.push(event.kind);
                put_varint(&mut events, u64::from(event.value));
            }
            chunk(&mut out, *b"EVNT", &events);
        }
        if let Some(ghost) = &self.ghost {
            chunk(&mut out, *b"GHST", &ghost.encode());
        }
        if let Some(track) = &self.pose_track {
            chunk(&mut out, *b"POSE", &track.encode());
        }
        if !self.states.is_empty() {
            chunk(&mut out, *b"STAT", &self.states.encode());
        }
        let checksum = checksum(&out);
        chunk(&mut out, *b"END_", &checksum.to_le_bytes());
        out
    }

    /// Reads a file [`Self::to_bytes`] wrote.
    ///
    /// # Errors
    ///
    /// [`ReadError`] for anything that is not a complete, self-consistent
    /// replay of [`FORMAT_VERSION`].
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ReadError> {
        Self::read(bytes).map(|read| read.replay)
    }

    /// [`Self::from_bytes`], and whether the header named its schema.
    ///
    /// # Errors
    ///
    /// As [`Self::from_bytes`]; a header naming another kind or a later major is
    /// [`ReadError::Schema`], by name.
    pub fn read(bytes: &[u8]) -> Result<Read, ReadError> {
        let mut cursor = Reader::le(bytes);
        if cursor.take(4).map_err(|_| ReadError::BadMagic)? != MAGIC {
            return Err(ReadError::BadMagic);
        }
        let version = cursor.u16()?;
        if version != FORMAT_VERSION {
            return Err(ReadError::Version(version));
        }
        let _reserved = cursor.u16()?;

        let mut header = None;
        let mut inputs = Vec::new();
        let mut hashes = None;
        let mut ghost = None;
        let mut pose_track = None;
        let mut events = Vec::new();
        let mut states = StateTrack::default();
        let mut schema_header = true;
        let mut ended = false;
        while !cursor.is_empty() {
            let start = cursor.position();
            let tag = cursor.take(4)?;
            let len = cursor.u32()? as usize;
            let payload = cursor.take(len)?;
            match tag {
                b"HEAD" => {
                    let text = std::str::from_utf8(payload)
                        .map_err(|e| ReadError::Header(e.to_string()))?;
                    let (read, named) = parse_header(text)?;
                    header = Some(read);
                    schema_header = named;
                }
                b"EVNT" => {
                    let mut chunk = Reader::le(payload);
                    let count = usize::try_from(chunk.varint().map_err(Truncated::from)?)
                        .map_err(|_| Truncated(start))?;
                    for _ in 0..count.min(payload.len()) {
                        events.push(Event {
                            tick: chunk.varint().map_err(Truncated::from)?,
                            seat: chunk.u8()?,
                            kind: chunk.u8()?,
                            value: u32::try_from(chunk.varint().map_err(Truncated::from)?)
                                .map_err(|_| Truncated(start))?,
                        });
                    }
                    if events.len() != count || !chunk.is_empty() {
                        return Err(Truncated(start).into());
                    }
                }
                b"INPT" => {
                    let (&slot, stream) =
                        payload.split_first().ok_or(Truncated(cursor.position()))?;
                    inputs.push((slot, decode_inputs(stream)?));
                }
                b"HASH" => {
                    let mut chunk = Reader::le(payload);
                    let initial = chunk.u64()?;
                    let count = usize::try_from(chunk.varint().map_err(Truncated::from)?)
                        .map_err(|_| Truncated(start))?;
                    let list = (0..count.min(payload.len() / 8))
                        .map(|_| chunk.u64())
                        .collect::<Result<Vec<_>, _>>()?;
                    if list.len() != count || !chunk.is_empty() {
                        return Err(Truncated(start).into());
                    }
                    hashes = Some((initial, list));
                }
                b"GHST" => ghost = Some(GhostLap::decode(payload)?),
                b"POSE" => pose_track = Some(PoseTrack::decode(payload)?),
                b"STAT" => states = StateTrack::decode(payload)?,
                b"END_" => {
                    let stored = Reader::le(payload).u64()?;
                    if stored != checksum(&bytes[..start]) {
                        return Err(ReadError::Checksum);
                    }
                    ended = true;
                    break;
                }
                _ => {}
            }
        }
        if !ended || !cursor.is_empty() {
            return Err(ReadError::Checksum);
        }

        let header = header.ok_or_else(|| ReadError::Inconsistent("no header".into()))?;
        let (initial_hash, hashes) =
            hashes.ok_or_else(|| ReadError::Inconsistent("no hash track".into()))?;
        let mut streams = Vec::with_capacity(header.slots.len());
        for &slot in &header.slots {
            let stream = inputs
                .iter()
                .position(|(s, _)| *s == slot)
                .map(|at| inputs.swap_remove(at).1)
                .ok_or_else(|| {
                    ReadError::Inconsistent(format!("no input stream for slot {slot}"))
                })?;
            streams.push(stream);
        }
        let replay = Self {
            header,
            inputs: streams,
            initial_hash,
            hashes,
            ghost,
            pose_track,
            events,
            states,
        };
        replay.check()?;
        let times = replay.header.check_times(replay.ticks());
        Ok(Read {
            replay,
            schema_header,
            times,
        })
    }

    /// Only the header of a file: the first chunk, and not the checksum or anything after it.
    ///
    /// What the list of replays reads, a few hundred bytes of a file that may be hundreds of
    /// kilobytes. A file whose header parses is listed even if its body is damaged; opening it
    /// is what finds that out.
    ///
    /// # Errors
    ///
    /// [`ReadError`]: not a replay, another format version, a first chunk that is not the header,
    /// or a header that does not parse; one naming another kind or a later major is
    /// [`ReadError::Schema`].
    pub fn read_head(bytes: &[u8]) -> Result<Header, ReadError> {
        let mut cursor = Reader::le(bytes);
        if cursor.take(4).map_err(|_| ReadError::BadMagic)? != MAGIC {
            return Err(ReadError::BadMagic);
        }
        let version = cursor.u16()?;
        if version != FORMAT_VERSION {
            return Err(ReadError::Version(version));
        }
        let _reserved = cursor.u16()?;
        let tag = cursor.take(4)?;
        let len = cursor.u32()? as usize;
        let payload = cursor.take(len)?;
        if tag != b"HEAD" {
            return Err(ReadError::Inconsistent(
                "the first chunk is not the header".into(),
            ));
        }
        let text = std::str::from_utf8(payload).map_err(|e| ReadError::Header(e.to_string()))?;
        parse_header(text).map(|(header, _)| header)
    }

    /// The cross-chunk invariants: equal stream lengths, and no more hashes
    /// than the recorded ticks can have produced.
    fn check(&self) -> Result<(), ReadError> {
        let ticks = self.ticks();
        if self
            .inputs
            .iter()
            .any(|stream| stream.len() as u64 != ticks)
        {
            return Err(ReadError::Inconsistent(
                "input streams differ in length".into(),
            ));
        }
        if self
            .events
            .windows(2)
            .any(|pair| pair[1].tick < pair[0].tick)
        {
            return Err(ReadError::Inconsistent("events out of order".into()));
        }
        if self
            .pose_track
            .as_ref()
            .is_some_and(|track| track.last_tick() > ticks)
        {
            return Err(ReadError::Inconsistent(
                "pose track longer than the recorded ticks".into(),
            ));
        }
        if self.states.last_tick().is_some_and(|last| last >= ticks) {
            return Err(ReadError::Inconsistent(
                "state track longer than the recorded ticks".into(),
            ));
        }
        if self.header.hash_interval == 0 {
            return Err(ReadError::Inconsistent("hash interval of zero".into()));
        }
        if self.hashes.len() as u64 > ticks / u64::from(self.header.hash_interval) {
            return Err(ReadError::Inconsistent(
                "more hashes than recorded ticks".into(),
            ));
        }
        Ok(())
    }
}

/// The `HEAD` text as a [`Header`], and whether it named its schema.
///
/// The `toml-schema` line is read apart from the fields, so [`Header`] does not carry it: it is
/// the writer's to put first and the reader's to check, once.
fn parse_header(text: &str) -> Result<(Header, bool), ReadError> {
    let bad = |e: toml::de::Error| ReadError::Header(e.to_string());
    let mut table: toml::Table = text.parse().map_err(bad)?;
    let named = table
        .remove(oag_schema::TABLE)
        .map(toml::Value::try_into::<oag_schema::Header>)
        .transpose()
        .map_err(bad)?;
    let named = match oag_schema::check(named.as_ref(), SCHEMA_KIND, SCHEMA_MAJOR) {
        Ok(()) => true,
        Err(oag_schema::Error::Missing { .. }) => false,
        Err(e) => return Err(ReadError::Schema(e)),
    };
    Ok((table.try_into().map_err(bad)?, named))
}

fn chunk(out: &mut Vec<u8>, tag: [u8; 4], payload: &[u8]) {
    out.extend_from_slice(&tag);
    let len = u32::try_from(payload.len()).expect("a replay chunk under 4 GiB");
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(payload);
}

fn checksum(bytes: &[u8]) -> u64 {
    let mut hasher = StateHasher::new();
    hasher.write(bytes);
    hasher.finish()
}

#[cfg(test)]
mod tests;
