//! Entries read before the load that wants them, held for it to take.
//!
//! A race load starts when LAUNCH RACE is pressed, but the circuit is known earlier, on the
//! picker. A thread on a disc image of its own reads what the circuit fixes while the player
//! is still choosing a ship ([`crate::Archives::filling_read_ahead`]) and leaves each entry
//! here; the load's handle ([`crate::Archives::taking_read_ahead`]) answers a read from it
//! instead of the disc, once, then keeps it as its own memo would
//! (`docs/architecture/load-time.md`, "Tenth round").
//!
//! **What makes a taken entry the entry the load would have read** is the archive it came
//! out of: the store answers a name only for the archive that held it, and never for a name a
//! layer (an override, a mod, the fallback) answers on either side, so a source, pack or layer
//! that changed in between is a miss and the load reads the disc as it always did. A miss
//! costs nothing but the read it would have made anyway.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// The bytes every live store holds, for the dev overlay's memory line ([`held_bytes`]).
static HELD: AtomicUsize = AtomicUsize::new(0);

/// What every read-ahead store alive in the process holds now.
#[must_use]
pub fn held_bytes() -> usize {
    HELD.load(Ordering::Relaxed)
}
use std::sync::{Arc, Mutex, PoisonError};

/// The largest entry held: a circuit's model container is the biggest thing a circuit fixes
/// (HD's is 19 MiB inflated).
pub const MAX_ENTRY: usize = 32 << 20;

/// The most bytes held in all. What is taken leaves, so the peak is what the reader got ahead
/// by, never more.
pub const BUDGET: usize = 48 << 20;

/// The largest taken entry the load's memo holds for its own repeat reads beyond its own cap
/// ([`crate::read_memo::ReadMemo::keep_taken`]); a larger one is handed over and let go, as the
/// memo's cap always did.
pub const KEEP_ENTRY: usize = 8 << 20;

#[derive(Debug)]
struct Held {
    archive: String,
    blob: Vec<u8>,
}

#[derive(Debug, Default)]
struct State {
    entries: HashMap<String, Held>,
    bytes: usize,
    taken: usize,
    taken_bytes: usize,
}

/// What a [`ReadAhead`] holds and has handed over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    /// Entries held now.
    pub held: usize,
    /// Bytes held now.
    pub held_bytes: usize,
    /// Reads the load's handle answered from the store.
    pub taken: usize,
    /// Bytes of those.
    pub taken_bytes: usize,
}

/// The shared store: filled by one handle, taken from by another, stopped by anyone.
#[derive(Debug, Default)]
pub struct ReadAhead {
    state: Mutex<State>,
    stopped: AtomicBool,
}

impl ReadAhead {
    /// An empty store.
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Tells the reader to read no more. What is held stays for the load to take.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    /// Whether [`Self::stop`] was called, checked by the reader between its reads.
    #[must_use]
    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }

    /// Holds a copy of `blob` as `name`, read out of `archive`, if it fits.
    pub fn put(&self, name: &str, archive: &str, blob: &[u8]) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if blob.len() > MAX_ENTRY
            || state.bytes + blob.len() > BUDGET
            || state.entries.contains_key(name)
        {
            return;
        }
        state.bytes += blob.len();
        HELD.fetch_add(blob.len(), Ordering::Relaxed);
        state.entries.insert(
            name.to_string(),
            Held {
                archive: archive.to_string(),
                blob: blob.to_vec(),
            },
        );
    }

    /// Hands over `name` if it was read out of `archive`. The entry leaves the store: its
    /// bytes are the caller's, so they are never held twice.
    #[must_use]
    pub fn take(&self, name: &str, archive: &str) -> Option<Vec<u8>> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.entries.get(name)?.archive != archive {
            return None;
        }
        let held = state.entries.remove(name)?;
        state.bytes -= held.blob.len();
        HELD.fetch_sub(held.blob.len(), Ordering::Relaxed);
        state.taken += 1;
        state.taken_bytes += held.blob.len();
        Some(held.blob)
    }

    /// Bytes still free under [`BUDGET`]: a reader that reads in priority order stops when what it
    /// is about to read no longer fits.
    #[must_use]
    pub fn room(&self) -> usize {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        BUDGET.saturating_sub(state.bytes)
    }

    /// What it holds and has handed over, for a `debug` line.
    #[must_use]
    pub fn stats(&self) -> Stats {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        Stats {
            held: state.entries.len(),
            held_bytes: state.bytes,
            taken: state.taken,
            taken_bytes: state.taken_bytes,
        }
    }
}

impl Drop for State {
    fn drop(&mut self) {
        HELD.fetch_sub(self.bytes, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_is_taken_once_and_only_from_the_archive_it_was_read_out_of() {
        let ahead = ReadAhead::new();
        ahead.put("a", "Data.wad", b"bytes");
        assert_eq!(ahead.take("a", "Other.wad"), None);
        assert_eq!(ahead.take("a", "Data.wad").as_deref(), Some(&b"bytes"[..]));
        assert_eq!(ahead.take("a", "Data.wad"), None);
        let stats = ahead.stats();
        assert_eq!((stats.held, stats.held_bytes, stats.taken), (0, 0, 1));
    }

    #[test]
    fn the_caps_bound_what_is_held() {
        let ahead = ReadAhead::new();
        ahead.put("big", "a", &vec![0; MAX_ENTRY + 1]);
        assert_eq!(ahead.stats().held, 0);
        for n in 0..(BUDGET / MAX_ENTRY + 2) {
            ahead.put(&n.to_string(), "a", &vec![0; MAX_ENTRY]);
        }
        assert_eq!(ahead.stats().held_bytes, BUDGET / MAX_ENTRY * MAX_ENTRY);
    }

    #[test]
    fn room_is_what_the_budget_leaves() {
        let ahead = ReadAhead::new();
        assert_eq!(ahead.room(), BUDGET);
        ahead.put("a", "x", &[0; 1000]);
        assert_eq!(ahead.room(), BUDGET - 1000);
        let _ = ahead.take("a", "x");
        assert_eq!(ahead.room(), BUDGET);
    }

    #[test]
    fn stopping_keeps_what_is_held() {
        let ahead = ReadAhead::new();
        ahead.put("a", "x", b"1");
        assert!(!ahead.is_stopped());
        ahead.stop();
        assert!(ahead.is_stopped());
        assert!(ahead.take("a", "x").is_some());
    }
}
