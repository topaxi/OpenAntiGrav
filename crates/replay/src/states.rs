//! [`StateTrack`]: what a mixed room's client needs beside the inputs to play its race again
//! (`docs/architecture/adr/0131-a-mixed-races-replay-carries-the-servers-states.md`).
//!
//! Such a client re-runs the inputs on another title's copy of the circuit and then takes the
//! server's state. The track holds, for each tick it took one, the difference between that state
//! and what this copy's own re-run of the tick arrived at, so playback re-runs the tick and
//! applies the difference. This crate only stores the bytes: what they mean, and whether they are
//! a state at all, is the caller's to check.

use std::io::{Read as _, Write as _};

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use oag_bytes::Reader;

use crate::codec::{Truncated, put_varint};

/// The most bytes one tick's record may hold. A state of the largest field is under 2 KiB.
pub const MOST_RECORD: usize = 64 * 1024;

/// The most bytes all records together may inflate to: an hour of the largest states measured.
pub const MOST_BYTES: usize = 320 * 1024 * 1024;

/// Records by the tick index they follow, ascending.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StateTrack {
    /// `(tick, end of the record in bytes)`: a record starts where the one before ends.
    records: Vec<(u32, u32)>,
    bytes: Vec<u8>,
}

impl StateTrack {
    /// Whether no tick has a record.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// How many ticks have one.
    #[must_use]
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// The bytes held, before compression.
    #[must_use]
    pub fn held_bytes(&self) -> usize {
        self.bytes.len()
    }

    /// The last tick with a record.
    #[must_use]
    pub fn last_tick(&self) -> Option<u64> {
        self.records.last().map(|&(tick, _)| u64::from(tick))
    }

    /// Adds the record of `tick`. One at or before the last is dropped, as is one past the
    /// bounds a file is read with.
    pub fn push(&mut self, tick: u64, record: &[u8]) {
        let Ok(tick) = u32::try_from(tick) else {
            return;
        };
        if self.records.last().is_some_and(|&(last, _)| tick <= last)
            || record.len() > MOST_RECORD
            || self.bytes.len() + record.len() > MOST_BYTES
        {
            return;
        }
        self.bytes.extend_from_slice(record);
        let end = u32::try_from(self.bytes.len()).unwrap_or(u32::MAX);
        self.records.push((tick, end));
    }

    /// The record of `tick`, if it has one.
    #[must_use]
    pub fn get(&self, tick: u64) -> Option<&[u8]> {
        let tick = u32::try_from(tick).ok()?;
        let at = self
            .records
            .binary_search_by_key(&tick, |&(at, _)| at)
            .ok()?;
        let start = at.checked_sub(1).map_or(0, |before| self.records[before].1);
        self.bytes.get(start as usize..self.records[at].1 as usize)
    }

    /// Drops the records of tick `ticks` and after.
    pub fn truncate(&mut self, ticks: u64) {
        let keep = self
            .records
            .partition_point(|&(tick, _)| u64::from(tick) < ticks);
        self.records.truncate(keep);
        let end = self.records.last().map_or(0, |&(_, end)| end as usize);
        self.bytes.truncate(end);
    }

    /// The chunk payload: raw deflate of a count, each record's gap and length, then the bytes.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut plain = Vec::with_capacity(self.bytes.len() + self.records.len() * 4 + 8);
        put_varint(&mut plain, self.records.len() as u64);
        let (mut next, mut start) = (0u64, 0u32);
        for &(tick, end) in &self.records {
            put_varint(&mut plain, u64::from(tick) - next);
            put_varint(&mut plain, u64::from(end - start));
            (next, start) = (u64::from(tick) + 1, end);
        }
        plain.extend_from_slice(&self.bytes);
        let mut deflate = DeflateEncoder::new(Vec::new(), Compression::default());
        deflate
            .write_all(&plain)
            .expect("deflating into memory cannot fail");
        deflate.finish().expect("deflating into memory cannot fail")
    }

    /// Reads a payload [`Self::encode`] wrote.
    ///
    /// # Errors
    ///
    /// [`Truncated`] for a damaged stream, one that inflates past [`MOST_BYTES`], a record past
    /// [`MOST_RECORD`], a tick past a word, or lengths that do not add up to the bytes held.
    pub fn decode(payload: &[u8]) -> Result<Self, Truncated> {
        let mut plain = Vec::new();
        DeflateDecoder::new(payload)
            .take(MOST_BYTES as u64 + 1)
            .read_to_end(&mut plain)
            .map_err(|_| Truncated(0))?;
        if plain.len() > MOST_BYTES {
            return Err(Truncated(MOST_BYTES));
        }
        let mut from = Reader::le(&plain);
        let count = usize::try_from(from.varint()?).map_err(|_| Truncated(0))?;
        // Each record takes two bytes of the table at the least.
        if count > plain.len() / 2 {
            return Err(Truncated(from.position()));
        }
        let mut records = Vec::with_capacity(count);
        let (mut next, mut end) = (0u64, 0usize);
        for _ in 0..count {
            let tick = next
                .checked_add(from.varint()?)
                .and_then(|tick| u32::try_from(tick).ok())
                .ok_or(Truncated(from.position()))?;
            let len = usize::try_from(from.varint()?)
                .ok()
                .filter(|&len| len <= MOST_RECORD)
                .ok_or(Truncated(from.position()))?;
            end = end.saturating_add(len);
            if end > plain.len() {
                return Err(Truncated(from.position()));
            }
            records.push((tick, u32::try_from(end).map_err(|_| Truncated(0))?));
            next = u64::from(tick) + 1;
        }
        let bytes = plain.split_off(from.position());
        if bytes.len() != end {
            return Err(Truncated(end));
        }
        Ok(Self { records, bytes })
    }
}

#[cfg(test)]
mod tests;
