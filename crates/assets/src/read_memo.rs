//! A bounded memo of [`crate::Archives::read_name`] results, for one load.
//!
//! A race load asks for the same small entries over and over: every material
//! slot of every model reads its `.rcsmaterial` once per pass that inspects it
//! (skin, roles, water, ice, refraction, light cone, mag wave, ...), and every
//! pad class repeats the lot. On HD Fury's Vineta K that was 13,828 reads of 99
//! distinct materials - 2.6 GB inflated for 5.8 MB of data, measured
//! 2026-10-07 in `docs/architecture/load-time.md`.
//!
//! Off unless asked for ([`crate::Archives::memoising_reads`]), because an
//! [`crate::Archives`] that lives for a whole session would otherwise hold the
//! memo for as long as it does. Only entries up to [`MAX_ENTRY`] bytes are
//! kept, and no more than [`BUDGET`] in all: the entries a load re-reads are
//! the small ones, and a texture or a music track read twice is cheaper to
//! read twice than to pin for the rest of the load.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The bytes every live memo holds, for the dev overlay's memory line ([`held_bytes`]).
static HELD: AtomicUsize = AtomicUsize::new(0);

/// What every memo alive in the process holds now, the entries handed over apart included.
#[must_use]
pub fn held_bytes() -> usize {
    HELD.load(Ordering::Relaxed)
}

/// The largest entry kept. The largest `.rcsmaterial` read by the HD Vineta
/// K, 2048 Altima and Omega default race loads is 0.6 MB; nothing wider was
/// surveyed.
pub const MAX_ENTRY: usize = 1 << 20;

/// The largest neighbour entry kept (a PS2 circuit's texture set, which a
/// load asks for once per pass that builds a model and reads again each time).
pub const MAX_NEIGHBOUR: usize = 16 << 20;

/// The most bytes kept in all, over every entry.
pub const BUDGET: usize = 64 << 20;

/// What has been read, by the name it was asked for.
#[derive(Debug, Default)]
pub struct ReadMemo {
    entries: HashMap<String, Vec<u8>>,
    bytes: usize,
    /// Entries a read-ahead store handed over that the memo's own caps would not keep: held for
    /// the load's repeat reads, answered as a miss and left out of [`Self::summary`], so a load
    /// reports the same whether or not a prefetch finished first.
    ahead: HashMap<String, Vec<u8>>,
    /// Reads answered from the memo.
    pub hits: usize,
    /// Reads that went to an archive.
    pub misses: usize,
}

impl ReadMemo {
    /// A copy of `name`'s bytes if it was read before, counting the ask.
    pub fn get(&mut self, name: &str) -> Option<Vec<u8>> {
        let found = self.entries.get(name).cloned();
        if found.is_some() {
            self.hits += 1;
            return found;
        }
        self.misses += 1;
        self.ahead.get(name).cloned()
    }

    /// What [`Self::keep`] does for a read the disc would have made, and for an entry too large
    /// for it, a copy held apart up to [`crate::read_ahead::KEEP_ENTRY`] (see [`Self::ahead`]).
    pub fn keep_taken(&mut self, name: &str, blob: &[u8]) {
        self.keep(name, blob);
        if blob.len() > MAX_ENTRY && blob.len() <= crate::read_ahead::KEEP_ENTRY {
            HELD.fetch_add(blob.len(), Ordering::Relaxed);
            if let Some(old) = self.ahead.insert(name.to_string(), blob.to_vec()) {
                HELD.fetch_sub(old.len(), Ordering::Relaxed);
            }
        }
    }

    /// Keeps `blob` as `name`'s bytes, if it fits.
    pub fn keep(&mut self, name: &str, blob: &[u8]) {
        self.keep_up_to(name, blob, MAX_ENTRY);
    }

    /// As [`Self::keep`], with `largest` in place of [`MAX_ENTRY`].
    pub fn keep_up_to(&mut self, name: &str, blob: &[u8], largest: usize) {
        if blob.len() > largest || self.bytes + blob.len() > BUDGET {
            return;
        }
        self.bytes += blob.len();
        HELD.fetch_add(blob.len(), Ordering::Relaxed);
        if let Some(old) = self.entries.insert(name.to_string(), blob.to_vec()) {
            self.bytes -= old.len();
            HELD.fetch_sub(old.len(), Ordering::Relaxed);
        }
    }

    /// One line for a load report.
    #[must_use]
    pub fn summary(&self) -> String {
        format!(
            "archive reads: {} of {} answered from the read memo ({} entries, {} KiB kept)",
            self.hits,
            self.hits + self.misses,
            self.entries.len(),
            self.bytes / 1024
        )
    }
}

impl Drop for ReadMemo {
    fn drop(&mut self) {
        let ahead: usize = self.ahead.values().map(Vec::len).sum();
        HELD.fetch_sub(self.bytes + ahead, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_read_is_a_hit_and_an_oversized_entry_is_never_kept() {
        let mut memo = ReadMemo::default();
        assert_eq!(memo.get("a"), None);
        memo.keep("a", b"bytes");
        assert_eq!(memo.get("a").as_deref(), Some(&b"bytes"[..]));
        memo.keep("big", &vec![0; MAX_ENTRY + 1]);
        assert_eq!(memo.get("big"), None);
        assert_eq!((memo.hits, memo.misses), (1, 2));
    }

    #[test]
    fn a_taken_entry_over_the_cap_is_answered_again_but_reported_as_a_disc_read_would_be() {
        let mut memo = ReadMemo::default();
        let big = vec![7; MAX_ENTRY + 1];
        assert_eq!(memo.get("big"), None);
        let before = memo.summary();
        memo.keep_taken("big", &big);
        memo.keep_taken("small", b"abc");
        memo.keep_taken("huge", &vec![0; crate::read_ahead::KEEP_ENTRY + 1]);
        assert_eq!(memo.get("big").as_deref(), Some(&big[..]));
        assert_eq!(memo.get("huge"), None);
        // The repeat read counts as a miss, as it did against the disc, and the summary line
        // names only what the memo's own cap kept: the small entry, counted as a disc read's.
        assert_eq!((memo.hits, memo.misses), (0, 3));
        assert_ne!(memo.summary(), before);
        assert!(
            memo.summary().contains("1 entries, 0 KiB kept"),
            "{}",
            memo.summary()
        );
        assert_eq!(memo.get("small").as_deref(), Some(&b"abc"[..]));
    }

    #[test]
    fn the_budget_bounds_what_is_kept() {
        let mut memo = ReadMemo::default();
        let entry = vec![0; MAX_ENTRY];
        for n in 0..(BUDGET / MAX_ENTRY + 2) {
            memo.keep(&n.to_string(), &entry);
        }
        assert_eq!(memo.bytes, BUDGET);
    }
}
