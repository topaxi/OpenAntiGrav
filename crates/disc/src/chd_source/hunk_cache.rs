//! Bounded shared cache of decompressed CHD hunks, keyed by `(file identity, hunk index)`.
//!
//! Each `ChdSource` keeps its single most recent hunk lock-free. On a PSP CHD (2 KiB hunks),
//! alternating between ISO 9660 directory sectors, `UMD_DATA.BIN`, and WAD headers/entries
//! across opens otherwise re-decompresses the same hunks repeatedly. This cache sits behind
//! the per-handle slot using a Clock (second-chance) eviction policy under a fixed byte budget.

use std::collections::HashMap;
use std::sync::Mutex;

use super::pool::Identity;

/// Maximum bytes of decompressed hunks retained across all open images.
const BUDGET: usize = 32 << 20;

type Key = (Identity, u32);

struct Slot {
    key: Key,
    data: Vec<u8>,
    used: bool,
}

struct Cache {
    slots: Vec<Slot>,
    index: HashMap<Key, usize>,
    bytes: usize,
    hand: usize,
    budget: usize,
}

#[allow(clippy::clone_on_copy)]
impl Cache {
    fn new(budget: usize) -> Self {
        Self {
            slots: Vec::new(),
            index: HashMap::new(),
            bytes: 0,
            hand: 0,
            budget,
        }
    }

    fn get(&mut self, id: &Identity, hunk: u32, out: &mut [u8]) -> bool {
        let Some(&at) = self.index.get(&(id.clone(), hunk)) else {
            return false;
        };
        let slot = &mut self.slots[at];
        if slot.data.len() != out.len() {
            return false;
        }
        slot.used = true;
        out.copy_from_slice(&slot.data);
        true
    }

    fn put(&mut self, id: Identity, hunk: u32, data: &[u8]) {
        if data.is_empty() || data.len() > self.budget {
            return;
        }
        let key = (id, hunk);
        if let Some(&at) = self.index.get(&key) {
            self.slots[at].used = true;
            return;
        }
        // Evict with Clock until the new entry fits. Reuse a single evicted slot's buffer
        // directly when possible to avoid unnecessary allocation churn.
        let mut reused: Option<usize> = None;
        while self.bytes + data.len() > self.budget && !self.slots.is_empty() {
            if self.hand >= self.slots.len() {
                self.hand = 0;
            }
            if self.slots[self.hand].used {
                self.slots[self.hand].used = false;
                self.hand += 1;
                continue;
            }
            let at = self.hand;
            if reused.is_none() && self.slots[at].data.len() == data.len() {
                let removed = self.slots[at].key.clone();
                self.index.remove(&removed);
                self.bytes -= self.slots[at].data.len();
                reused = Some(at);
                self.hand += 1;
                if self.bytes + data.len() <= self.budget {
                    break;
                }
                continue;
            }
            let evicted = self.slots.swap_remove(at);
            self.index.remove(&evicted.key);
            self.bytes -= evicted.data.len();
            if let Some(r) = &mut reused
                && *r == self.slots.len()
            {
                *r = at;
            }
            if at < self.slots.len() {
                let moved_key = self.slots[at].key.clone();
                self.index.insert(moved_key, at);
            }
        }
        if let Some(at) = reused {
            let slot = &mut self.slots[at];
            slot.key = key.clone();
            slot.data.copy_from_slice(data);
            slot.used = true;
            self.index.insert(key, at);
            self.bytes += data.len();
        } else {
            let at = self.slots.len();
            self.slots.push(Slot {
                key: key.clone(),
                data: data.to_vec(),
                used: true,
            });
            self.index.insert(key, at);
            self.bytes += data.len();
        }
    }
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

fn with_cache<R>(f: impl FnOnce(&mut Cache) -> R) -> R {
    let mut guard = oag_thread::lock(&CACHE).unwrap_or_else(std::sync::PoisonError::into_inner);
    f(guard.get_or_insert_with(|| Cache::new(BUDGET)))
}

pub(super) fn get(id: &Identity, hunk: u32, out: &mut [u8]) -> bool {
    let mut guard = oag_thread::lock(&CACHE).unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.as_mut().is_some_and(|cache| cache.get(id, hunk, out))
}

pub(super) fn put(id: Identity, hunk: u32, data: &[u8]) {
    with_cache(|cache| cache.put(id, hunk, data));
}

#[cfg(test)]
#[allow(clippy::clone_on_copy)]
mod tests {
    use super::*;
    use std::path::Path;

    fn id(tag: u8) -> Identity {
        let dir = oag_testdata::scratch::dir(&format!("hunk-cache-{tag}"));
        let path = dir.join("img.chd");
        std::fs::write(&path, [tag]).unwrap();
        let file = crate::mount::open(&path).unwrap();
        Identity::of(&file, Path::new(&path)).unwrap()
    }

    #[test]
    fn hits_misses_and_distinct_identities() {
        let a = id(1);
        let b = id(2);
        let mut cache = Cache::new(64);
        let mut buf = [0u8; 8];
        assert!(!cache.get(&a, 0, &mut buf));

        cache.put(a.clone(), 0, &[10; 8]);
        assert!(cache.get(&a, 0, &mut buf));
        assert_eq!(buf, [10; 8]);
        assert!(!cache.get(&b, 0, &mut buf));
        assert!(!cache.get(&a, 1, &mut buf));

        let mut wrong_len = [0u8; 4];
        assert!(!cache.get(&a, 0, &mut wrong_len));
    }

    #[test]
    fn evicts_under_budget_and_keeps_index_consistent_with_mixed_sizes() {
        let a = id(3);
        let mut cache = Cache::new(16);
        let mut buf8 = [0u8; 8];
        let mut buf12 = [0u8; 12];

        cache.put(a.clone(), 1, &[1; 8]);
        cache.put(a.clone(), 2, &[2; 8]);
        assert_eq!(cache.bytes, 16);
        assert_eq!(cache.index.len(), cache.slots.len());

        // Inserting a 12-byte hunk must evict both 8-byte hunks.
        cache.put(a.clone(), 3, &[3; 12]);
        assert!(cache.bytes <= 16);
        assert_eq!(cache.index.len(), cache.slots.len());
        assert!(!cache.get(&a, 1, &mut buf8));
        assert!(!cache.get(&a, 2, &mut buf8));
        assert!(cache.get(&a, 3, &mut buf12));
        assert_eq!(buf12, [3; 12]);

        // Entry larger than the budget is ignored without evicting existing entries.
        cache.put(a.clone(), 4, &[4; 32]);
        assert!(cache.get(&a, 3, &mut buf12));
        assert_eq!(cache.bytes, 12);
    }

    #[test]
    fn clock_eviction_prefers_unreferenced_slot() {
        let a = id(4);
        let mut cache = Cache::new(16);
        let mut buf = [0u8; 8];
        cache.put(a.clone(), 1, &[1; 8]);
        cache.put(a.clone(), 2, &[2; 8]);
        // Clear used bits via one sweep trigger? Actually just insert 3: both used=true,
        // hand starts at 0 so sweep clears 0 and 1, then evicts 0.
        cache.put(a.clone(), 3, &[3; 8]);
        assert_eq!(cache.bytes, 16);
        assert_eq!(cache.index.len(), cache.slots.len());
        assert!(cache.get(&a, 3, &mut buf));
        assert_eq!(buf, [3; 8]);
        // One of 1 or 2 remains.
        assert!(cache.get(&a, 1, &mut buf) ^ cache.get(&a, 2, &mut buf));
    }
}
