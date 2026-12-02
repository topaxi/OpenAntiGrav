//! Archive entries kept across race loads, least recently used dropped first, under a byte
//! budget the caller sets (`docs/architecture/load-time.md`, "Twelfth round").
//!
//! A race load reads its circuit, its liveries, its effects and its HUD again on every launch,
//! and on HD Fury a third of the load is inflating them. [`crate::Archives::read_name`] asks
//! here before it reads an archive, once a load memoises its reads
//! ([`crate::Archives::memoising_reads`]), and leaves here what it read. Only an entry whose
//! read costs a decode is kept (an inflate, an LZSS stream, a CHD hunk:
//! [`crate::container::Container::costs_decode`]); an entry stored as-is in a plain file is as
//! cheap to read again as to copy out of memory. A layer's entry (an override, a mod, the
//! fallback) is never kept: a loose file can change between races.
//!
//! **The budget is the caller's** ([`set_budget`]); it starts at 0, which keeps nothing, so a
//! tool or a test that never sets one reads as it always did. Whole entries only, keyed by the
//! archive that holds the entry and its name. Nothing is dropped while a race runs: the store
//! only changes when a load reads or the budget is set again.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

/// The largest entry kept.
pub const MAX_ENTRY: usize = 32 << 20;

#[derive(Debug)]
struct Held {
    blob: std::sync::Arc<[u8]>,
    /// The [`Store::clock`] of the last read that asked for it.
    used: u64,
}

#[derive(Debug, Default)]
struct Store {
    /// By archive label, then entry name.
    entries: HashMap<(String, String), Held>,
    bytes: usize,
    budget: usize,
    clock: u64,
    hits: u64,
    hit_bytes: u64,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    let mut slot = STORE.lock().unwrap_or_else(PoisonError::into_inner);
    f(slot.get_or_insert_with(Store::default))
}

impl Store {
    /// Drops least recently used entries until `room` more bytes fit the budget.
    fn evict_for(&mut self, room: usize) {
        while self.bytes + room > self.budget {
            let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, held)| held.used)
                .map(|(key, _)| key.clone())
            else {
                return;
            };
            if let Some(held) = self.entries.remove(&oldest) {
                self.bytes -= held.blob.len();
            }
        }
    }
}

/// Sets the byte budget, dropping least recently used entries until what is held fits it. `0`
/// empties the store.
pub fn set_budget(bytes: usize) {
    with(|store| {
        store.budget = bytes;
        store.evict_for(0);
    });
}

/// What the store holds now, in bytes and entries, and its budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Stats {
    pub held_bytes: usize,
    pub entries: usize,
    pub budget: usize,
    /// Reads answered from the store since the process started, and their bytes.
    pub hits: u64,
    pub hit_bytes: u64,
}

#[must_use]
pub fn stats() -> Stats {
    with(|store| Stats {
        held_bytes: store.bytes,
        entries: store.entries.len(),
        budget: store.budget,
        hits: store.hits,
        hit_bytes: store.hit_bytes,
    })
}

/// A copy of `name` as `archive` holds it, if it is kept.
#[must_use]
pub fn get(archive: &str, name: &str) -> Option<Vec<u8>> {
    let blob = with(|store| {
        if store.entries.is_empty() {
            return None;
        }
        store.clock += 1;
        let clock = store.clock;
        let held = store
            .entries
            .get_mut(&(archive.to_string(), name.to_string()))?;
        held.used = clock;
        store.hits += 1;
        store.hit_bytes += held.blob.len() as u64;
        Some(held.blob.clone())
    })?;
    // Copied outside the lock: another load thread's lookups do not wait on a 30 MB copy.
    Some(blob.to_vec())
}

/// Keeps `blob` as `name` in `archive`, if it fits the budget once older entries are dropped.
pub fn put(archive: &str, name: &str, blob: &[u8]) {
    let (fits, unknown) = with(|store| {
        let key_known = store
            .entries
            .contains_key(&(archive.to_string(), name.to_string()));
        (
            blob.len() <= MAX_ENTRY && blob.len() <= store.budget,
            !key_known,
        )
    });
    if !fits || !unknown {
        return;
    }
    let copy: std::sync::Arc<[u8]> = blob.into();
    with(|store| {
        // The budget may have moved while the copy was made.
        if copy.len() > store.budget {
            return;
        }
        let key = (archive.to_string(), name.to_string());
        if store.entries.contains_key(&key) {
            return;
        }
        store.evict_for(copy.len());
        store.clock += 1;
        store.bytes += copy.len();
        store.entries.insert(
            key,
            Held {
                blob: copy,
                used: store.clock,
            },
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One test, because the store is the process's: nextest runs it alone in its process.
    #[test]
    fn the_store_keeps_whole_entries_under_its_budget_and_drops_the_least_recently_used() {
        put("a.wad", "x", b"1234");
        assert_eq!(get("a.wad", "x"), None, "a budget of 0 keeps nothing");

        set_budget(10);
        put("a.wad", "x", b"1234");
        put("a.wad", "y", b"5678");
        assert_eq!(get("a.wad", "x").as_deref(), Some(&b"1234"[..]));
        assert_eq!(get("b.wad", "x"), None, "keyed by the archive too");
        put("a.wad", "z", b"9abc");
        assert_eq!(get("a.wad", "y"), None, "y was used least recently");
        assert_eq!(get("a.wad", "x").as_deref(), Some(&b"1234"[..]));
        assert_eq!(stats().held_bytes, 8);

        put("a.wad", "big", &[0; 11]);
        assert_eq!(
            get("a.wad", "big"),
            None,
            "an entry over the budget is never kept"
        );
        assert_eq!(stats().entries, 2, "and drops nothing");

        set_budget(4);
        assert_eq!(stats().held_bytes, 4, "a smaller budget trims at once");
        assert_eq!(get("a.wad", "x").as_deref(), Some(&b"1234"[..]));
        set_budget(0);
        assert_eq!(
            stats(),
            Stats {
                hits: stats().hits,
                hit_bytes: stats().hit_bytes,
                ..Stats::default()
            }
        );
    }
}
