//! The stages open right now, for the dev overlay.
//!
//! [`super`] publishes a stage when it closes. A screen that shows what is loading needs the
//! other half: per thread, the innermost stage still open, how long it has been open and how many
//! bytes the thread has taken from the disc source since. Each thread that joined while
//! [`set`] was on registers a slot here; the render thread reads them all through [`rows`].
//!
//! With live off nothing registers and nothing is written. With it on but no thread attached,
//! [`rows`] returns before taking a lock.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use web_time::Instant;

static ENABLED: AtomicBool = AtomicBool::new(false);
/// How many slots [`SLOTS`] holds, so an idle frame reads one atomic.
static ATTACHED: AtomicUsize = AtomicUsize::new(0);
static SLOTS: Mutex<Vec<Arc<Slot>>> = Mutex::new(Vec::new());

thread_local! {
    static SLOT: RefCell<Option<Arc<Slot>>> = const { RefCell::new(None) };
}

/// Turns the live view on or off. Threads that join while it is off are never shown.
pub fn set(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub(super) fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// One open stage of a thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The thread's name.
    pub thread: String,
    /// The innermost stage open on it.
    pub stage: &'static str,
    /// How long that stage has been open.
    pub running: Duration,
    /// Bytes the thread took from the disc source since the stage opened.
    pub stored: u64,
}

struct Frame {
    seq: u64,
    name: &'static str,
    at: Instant,
    stored_before: u64,
}

/// What one attached thread publishes.
pub(super) struct Slot {
    thread: String,
    /// Bytes this thread has taken from the disc source since it attached.
    stored: AtomicU64,
    next: AtomicU64,
    stack: Mutex<Vec<Frame>>,
}

impl Slot {
    /// Registers the calling thread. Its source reads are counted from now on.
    pub(super) fn attach(thread: &str) -> Arc<Self> {
        let slot = Arc::new(Self {
            thread: thread.to_string(),
            stored: AtomicU64::new(0),
            next: AtomicU64::new(0),
            stack: Mutex::new(Vec::new()),
        });
        let mut slots = SLOTS.lock().unwrap_or_else(PoisonError::into_inner);
        slots.push(Arc::clone(&slot));
        ATTACHED.store(slots.len(), Ordering::Relaxed);
        drop(slots);
        SLOT.with(|here| *here.borrow_mut() = Some(Arc::clone(&slot)));
        slot
    }

    /// Takes the calling thread out again; its rows disappear.
    pub(super) fn detach(self: &Arc<Self>) {
        let mut slots = SLOTS.lock().unwrap_or_else(PoisonError::into_inner);
        slots.retain(|slot| !Arc::ptr_eq(slot, self));
        ATTACHED.store(slots.len(), Ordering::Relaxed);
        drop(slots);
        SLOT.with(|here| *here.borrow_mut() = None);
    }

    /// A stage opens at `at`; the token ends it.
    pub(super) fn open(&self, name: &'static str, at: Instant) -> u64 {
        let seq = self.next.fetch_add(1, Ordering::Relaxed);
        let frame = Frame {
            seq,
            name,
            at,
            stored_before: self.stored.load(Ordering::Relaxed),
        };
        self.stack
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(frame);
        seq
    }

    pub(super) fn close(&self, seq: u64) {
        self.stack
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|frame| frame.seq != seq);
    }
}

/// Counts `bytes` taken from the disc source against the calling thread's slot, if it has one.
pub(super) fn note_stored(bytes: u64) {
    SLOT.with(|here| {
        if let Some(slot) = here.borrow().as_ref() {
            slot.stored.fetch_add(bytes, Ordering::Relaxed);
        }
    });
}

/// How many threads are registered.
#[cfg(test)]
pub(super) fn attached() -> usize {
    SLOTS.lock().unwrap_or_else(PoisonError::into_inner).len()
}

/// One row per attached thread with a stage open, in the order the threads attached. Empty with
/// the live view off.
#[must_use]
pub fn rows() -> Vec<Row> {
    if !enabled() || ATTACHED.load(Ordering::Relaxed) == 0 {
        return Vec::new();
    }
    let now = Instant::now();
    let slots = SLOTS.lock().unwrap_or_else(PoisonError::into_inner);
    slots
        .iter()
        .filter_map(|slot| {
            let stack = slot.stack.lock().unwrap_or_else(PoisonError::into_inner);
            let frame = stack.last()?;
            Some(Row {
                thread: slot.thread.clone(),
                stage: frame.name,
                running: now.saturating_duration_since(frame.at),
                stored: slot
                    .stored
                    .load(Ordering::Relaxed)
                    .saturating_sub(frame.stored_before),
            })
        })
        .collect()
}
