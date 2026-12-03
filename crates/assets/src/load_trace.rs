//! Where a race load's wall clock goes, read off the log.
//!
//! One [`begin`] per load, a [`join`] on each thread that works for it, [`phase`]s and
//! [`span`]s where the work is, and one [`finish`] that prints the table. Each stage logs a
//! `debug` line as it closes; the table follows as one more. With no load open every call is a
//! thread-local read and nothing else, and a stage that closes with `debug` off logs nothing.
//!
//! A stage's reads (count, stored and inflated bytes, time in the disc source) are the
//! thread's own totals between its start and its end, noted by [`crate::Archives`] and the
//! container reader, so a call site names a stage and nothing more.
//!
//! The load is one clock, so the table says what share of it a stage was running for: the
//! union of the top-level stages' intervals on every thread that is not [`join_concurrent`]
//! (music, speed plans), over the wall clock from [`begin`] to [`finish`]. What is left is
//! printed as "unaccounted". See `docs/architecture/load-time.md`, "Reading a load from the log".
//!
//! A thread started by the load itself takes its trace with it ([`handoff`]), and the table
//! is printed once the load has finished and every such thread has ended.
//!
//! [`live`] is the other half for the dev overlay: the stages open now, per thread. It needs no
//! trace and no `debug` log, only [`live::set`].

use std::cell::{Cell, RefCell};
use std::fmt::Write as _;
use std::marker::PhantomData;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use web_time::Instant;

pub mod live;

/// The load being traced, if any: the one [`begin`] opened.
static CURRENT: Mutex<Option<Arc<Shared>>> = Mutex::new(None);

#[derive(Debug)]
struct Shared {
    label: String,
    began: Instant,
    done: Mutex<Vec<Done>>,
    pending: Mutex<Pending>,
}

/// What the table waits for.
#[derive(Debug, Default)]
struct Pending {
    /// The [`Held`]s alive.
    held: usize,
    /// The wall clock, set by [`finish`] and taken by whoever prints the table.
    wall: Option<Duration>,
}

impl Shared {
    /// Logs the table, once the load has finished and no [`Held`] is left.
    fn print_if_due(&self) {
        let wall = {
            let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
            if pending.held > 0 {
                return;
            }
            pending.wall.take()
        };
        let Some(wall) = wall else {
            return;
        };
        let mut done = self
            .done
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        done.sort_by_key(|stage| (stage.start, stage.depth));
        log::debug!("{}", Summary::of(&self.label, &done, wall).table());
    }
}

/// A claim on a trace that holds its table back until dropped.
#[derive(Debug)]
struct Held(Arc<Shared>);

impl Held {
    fn new(shared: Arc<Shared>) -> Self {
        shared
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .held += 1;
        Self(shared)
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.0
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .held -= 1;
        self.0.print_if_due();
    }
}

/// What a thread has read since it started, summed. A stage reports the difference.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reads {
    /// Reads asked of an archive (memo hits excluded).
    pub count: u32,
    /// Bytes taken from the disc source, compressed where an entry is.
    pub stored: u64,
    /// Bytes handed back to the caller.
    pub inflated: u64,
    /// Time inside the disc source's `read`, which on a CHD includes its hunk decode.
    pub io: Duration,
}

impl Reads {
    fn since(self, earlier: Self) -> Self {
        Self {
            count: self.count - earlier.count,
            stored: self.stored - earlier.stored,
            inflated: self.inflated - earlier.inflated,
            io: self.io.saturating_sub(earlier.io),
        }
    }
}

/// One closed stage.
#[derive(Debug, Clone, PartialEq)]
pub struct Done {
    /// What the stage did.
    pub name: &'static str,
    /// The thread it ran on.
    pub thread: String,
    /// How many stages of the same thread were open around it.
    pub depth: usize,
    /// Whether its thread runs beside the load rather than on its critical path.
    pub concurrent: bool,
    /// When it started, from [`begin`].
    pub start: Duration,
    /// How long it ran.
    pub took: Duration,
    /// What it read.
    pub reads: Reads,
}

#[derive(Debug)]
struct Open {
    name: &'static str,
    at: Instant,
    reads: Reads,
    depth: usize,
    /// The token of this stage in the thread's [`live`] slot.
    live: Option<u64>,
}

struct Local {
    /// The trace the thread works for; `None` for a thread that joined for the live view alone.
    shared: Option<Arc<Shared>>,
    slot: Option<Arc<live::Slot>>,
    thread: String,
    concurrent: bool,
    /// The [`Span`]s open on this thread.
    spans: usize,
    phase: Option<Open>,
}

thread_local! {
    static LOCAL: RefCell<Option<Local>> = const { RefCell::new(None) };
    static READS: Cell<Reads> = const { Cell::new(Reads { count: 0, stored: 0, inflated: 0, io: Duration::ZERO }) };
}

/// This thread's reads so far.
#[must_use]
pub fn reads() -> Reads {
    READS.with(Cell::get)
}

/// Notes `stored` bytes taken from the disc source in `io`.
pub(crate) fn note_source_read(stored: u64, io: Duration) {
    READS.with(|reads| {
        let mut total = reads.get();
        total.count += 1;
        total.stored += stored;
        total.io += io;
        reads.set(total);
    });
    live::note_stored(stored);
}

/// Notes `inflated` bytes handed to the caller of a read.
pub(crate) fn note_inflated(inflated: u64) {
    READS.with(|reads| {
        let mut total = reads.get();
        total.inflated += inflated;
        reads.set(total);
    });
}

/// Opens the trace of a load, replacing one nobody finished. Opens nothing with `debug` off.
pub fn begin(label: &str) {
    begin_if(label, log::log_enabled!(log::Level::Debug));
}

fn begin_if(label: &str, enabled: bool) {
    let shared = enabled.then(|| {
        Arc::new(Shared {
            label: label.to_string(),
            began: Instant::now(),
            done: Mutex::new(Vec::new()),
            pending: Mutex::default(),
        })
    });
    *CURRENT.lock().unwrap_or_else(PoisonError::into_inner) = shared;
}

/// Whether a trace is open.
#[must_use]
pub fn is_open() -> bool {
    CURRENT
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .is_some()
}

/// Ends this thread's part in the trace when dropped. Closes the open phase.
#[derive(Debug)]
#[must_use = "the thread leaves the trace when this drops"]
pub struct Scope {
    attached: bool,
    /// Dropped after the thread has closed its stages, so the table has them.
    held: Option<Held>,
    _not_send: PhantomData<*const ()>,
}

/// The trace open when [`handoff`] was called, for a thread about to be started. The thread's
/// stages are in that trace's table however late it gets to run, which a thread calling
/// [`join_concurrent`] itself is not: the load may have finished by then.
#[derive(Debug)]
#[must_use = "the table waits for this to be joined or dropped"]
pub struct Handoff(Option<Held>);

/// Takes the open trace, if there is one, for a thread this one is about to start.
pub fn handoff() -> Handoff {
    Handoff(open_trace().map(Held::new))
}

impl Handoff {
    /// [`join_concurrent`] on the new thread, to the trace [`handoff`] took.
    pub fn join(self) -> Scope {
        let shared = self.0.as_ref().map(|held| Arc::clone(&held.0));
        let mut scope = attach(true, shared);
        scope.held = self.0;
        scope
    }
}

/// Puts the calling thread to work for the open trace, if there is one.
pub fn join() -> Scope {
    attach(false, open_trace())
}

/// [`join`] for a thread that runs beside the load (race music): its stages are listed apart
/// and do not count towards the share of the wall clock the load explains.
pub fn join_concurrent() -> Scope {
    attach(true, open_trace())
}

/// [`join`] for the live view alone: the thread's stages show on the dev overlay and are never
/// part of a trace, for work that has no load to belong to (the menus' background workers).
pub fn watch() -> Scope {
    attach(true, None)
}

fn open_trace() -> Option<Arc<Shared>> {
    CURRENT
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

fn attach(concurrent: bool, shared: Option<Arc<Shared>>) -> Scope {
    let inert = Scope {
        attached: false,
        held: None,
        _not_send: PhantomData,
    };
    if LOCAL.with(|local| local.borrow().is_some()) {
        return inert;
    }
    let watched = live::enabled();
    if shared.is_none() && !watched {
        return inert;
    }
    let thread = std::thread::current()
        .name()
        .unwrap_or("unnamed")
        .to_string();
    let slot = watched.then(|| live::Slot::attach(&thread));
    LOCAL.with(|local| {
        *local.borrow_mut() = Some(Local {
            shared,
            slot,
            thread,
            concurrent,
            spans: 0,
            phase: None,
        });
    });
    Scope {
        attached: true,
        held: None,
        _not_send: PhantomData,
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        if self.attached {
            end_phase();
            let gone = LOCAL.with(|local| local.borrow_mut().take());
            if let Some(slot) = gone.and_then(|local| local.slot) {
                slot.detach();
            }
        }
    }
}

fn open_here(name: &'static str, local: &Local) -> Open {
    let at = Instant::now();
    Open {
        name,
        at,
        reads: reads(),
        depth: local.spans + usize::from(local.phase.is_some()),
        live: local.slot.as_ref().map(|slot| slot.open(name, at)),
    }
}

fn close(open: &Open, local: &Local) {
    if let (Some(slot), Some(token)) = (&local.slot, open.live) {
        slot.close(token);
    }
    let Some(shared) = &local.shared else {
        return;
    };
    let took = open.at.elapsed();
    let done = Done {
        name: open.name,
        thread: local.thread.clone(),
        depth: open.depth,
        concurrent: local.concurrent,
        start: open.at.saturating_duration_since(shared.began),
        took,
        reads: reads().since(open.reads),
    };
    log::debug!("load stage: {}", line(&done));
    shared
        .done
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(done);
}

/// Starts the thread's next top-level stage, ending the one before it.
pub fn phase(name: &'static str) {
    LOCAL.with(|local| {
        let mut local = local.borrow_mut();
        let Some(local) = local.as_mut() else {
            return;
        };
        if let Some(open) = local.phase.take() {
            close(&open, local);
        }
        let mut open = open_here(name, local);
        open.depth = local.spans;
        local.phase = Some(open);
    });
}

/// Ends the thread's open phase.
pub fn end_phase() {
    LOCAL.with(|local| {
        if let Some(local) = local.borrow_mut().as_mut()
            && let Some(open) = local.phase.take()
        {
            close(&open, local);
        }
    });
}

/// A stage that ends when it drops, nested in the phase and spans open around it.
#[derive(Debug)]
#[must_use = "the stage ends when this drops"]
pub struct Span {
    open: Option<Open>,
    _not_send: PhantomData<*const ()>,
}

/// Starts a stage on this thread. Does nothing on a thread that did not [`join`].
pub fn span(name: &'static str) -> Span {
    let open = LOCAL.with(|local| {
        let mut local = local.borrow_mut();
        local.as_mut().map(|local| {
            let open = open_here(name, local);
            local.spans += 1;
            open
        })
    });
    Span {
        open,
        _not_send: PhantomData,
    }
}

impl Drop for Span {
    fn drop(&mut self) {
        let Some(open) = self.open.take() else {
            return;
        };
        LOCAL.with(|local| {
            if let Some(local) = local.borrow_mut().as_mut() {
                local.spans -= 1;
                close(&open, local);
            }
        });
    }
}

/// Closes the trace and logs its table at `debug`, once every thread a [`handoff`] gave it to
/// has ended; the wall clock stops here whenever that is. Nothing when none is open.
pub fn finish() {
    let Some(shared) = CURRENT
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
    else {
        return;
    };
    shared
        .pending
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .wall = Some(shared.began.elapsed());
    shared.print_if_due();
}

/// A load's stages against its wall clock.
#[derive(Debug, Clone, PartialEq)]
pub struct Summary<'a> {
    label: &'a str,
    stages: &'a [Done],
    wall: Duration,
    /// The part of `wall` some top-level stage was running for.
    pub accounted: Duration,
}

impl<'a> Summary<'a> {
    /// `stages` (sorted by start) over `wall`. Only top-level stages of threads that are not
    /// concurrent count, and their overlaps once: two threads busy at the same moment explain
    /// that moment once.
    #[must_use]
    pub fn of(label: &'a str, stages: &'a [Done], wall: Duration) -> Self {
        let mut spans: Vec<(Duration, Duration)> = stages
            .iter()
            .filter(|stage| stage.depth == 0 && !stage.concurrent)
            .map(|stage| (stage.start.min(wall), (stage.start + stage.took).min(wall)))
            .collect();
        spans.sort();
        let mut accounted = Duration::ZERO;
        let mut reach = Duration::ZERO;
        for (from, to) in spans {
            let from = from.max(reach);
            if to > from {
                accounted += to - from;
                reach = to;
            }
        }
        Self {
            label,
            stages,
            wall,
            accounted,
        }
    }

    /// What no top-level stage was running for.
    #[must_use]
    pub fn unaccounted(&self) -> Duration {
        self.wall - self.accounted
    }

    /// The share of the wall clock the stages explain, in percent.
    #[must_use]
    pub fn accounted_percent(&self) -> f64 {
        if self.wall.is_zero() {
            return 100.0;
        }
        100.0 * self.accounted.as_secs_f64() / self.wall.as_secs_f64()
    }

    /// The table: a header, one row per stage in start order (nested ones indented), the
    /// concurrent threads' rows after, and the unaccounted remainder.
    #[must_use]
    pub fn table(&self) -> String {
        let mut out = format!(
            "{}: {} wall, {} in stages ({:.1} %)\n  {:>8} {:>8}  {:<14} {:>5} {:>9} {:>8}  stage\n",
            self.label,
            ms(self.wall),
            ms(self.accounted),
            self.accounted_percent(),
            "start",
            "took",
            "thread",
            "reads",
            "stored",
            "io",
        );
        for concurrent in [false, true] {
            if concurrent && self.stages.iter().any(|stage| stage.concurrent) {
                out.push_str("  concurrent with the load, not counted above:\n");
            }
            for stage in self.stages.iter().filter(|s| s.concurrent == concurrent) {
                let indent = "  ".repeat(stage.depth);
                let _ = writeln!(
                    out,
                    "  {:>8} {:>8}  {:<14} {:>5} {:>9} {:>8}  {indent}{}",
                    ms(stage.start),
                    ms(stage.took),
                    stage.thread,
                    stage.reads.count,
                    kib(stage.reads.stored),
                    ms(stage.reads.io),
                    stage.name,
                );
            }
        }
        let _ = write!(out, "  unaccounted: {}", ms(self.unaccounted()));
        out
    }
}

fn ms(duration: Duration) -> String {
    format!("{:.1}", duration.as_secs_f64() * 1000.0)
}

fn kib(bytes: u64) -> String {
    format!("{} KiB", bytes / 1024)
}

fn line(done: &Done) -> String {
    let mut out = format!("{} on {}: {} ms", done.name, done.thread, ms(done.took));
    if done.reads.count > 0 {
        let _ = write!(
            out,
            ", {} read(s), {} stored, {} inflated, {} ms in the source",
            done.reads.count,
            kib(done.reads.stored),
            kib(done.reads.inflated),
            ms(done.reads.io),
        );
    }
    out
}

/// One archive read's `trace` line, from [`EntryRead::start`] to [`EntryRead::done`].
pub(crate) struct EntryRead {
    at: Option<(Instant, Reads)>,
}

impl EntryRead {
    /// Starts timing a read, when `trace` is on.
    pub(crate) fn start() -> Self {
        Self {
            at: log::log_enabled!(log::Level::Trace).then(|| (Instant::now(), reads())),
        }
    }

    /// Whether this read will be logged, so a caller looks up the archive's name only then.
    pub(crate) fn on(&self) -> bool {
        self.at.is_some()
    }

    /// A read the memo answered.
    pub(crate) fn hit(self, archive: &str, name: &str, bytes: usize) {
        if self.on() {
            log::trace!(
                "load read: {} {name}: {bytes} B, memo hit",
                file_name(archive)
            );
        }
    }

    /// A read the read-ahead store answered, which the disc never saw.
    pub(crate) fn kept(self, archive: &str, name: &str, bytes: usize) {
        if self.on() {
            log::trace!(
                "load read: {} {name}: {bytes} B, kept from an earlier load",
                file_name(archive)
            );
        }
    }

    pub(crate) fn ahead(self, archive: &str, name: &str, bytes: usize) {
        if self.on() {
            log::trace!(
                "load read: {} {name}: {bytes} B, read ahead",
                file_name(archive)
            );
        }
    }

    /// A read that went to `archive`: the disc source's share of it and the rest, which is
    /// decoding. A source read on a CHD includes the CHD's own hunk decode. `memoised` says
    /// whether the archives keep a memo at all.
    pub(crate) fn done(self, archive: &str, name: &str, bytes: usize, memoised: bool) {
        let Some((at, before)) = self.at else {
            return;
        };
        let read = reads().since(before);
        let total = at.elapsed();
        log::trace!(
            "load read: {} {name}: {} B stored, {bytes} B inflated, source {} ms, decode {} ms, {}",
            file_name(archive),
            read.stored,
            ms(read.io),
            ms(total.saturating_sub(read.io)),
            if memoised { "memo miss" } else { "no memo" },
        );
    }
}

fn file_name(archive: &str) -> &str {
    archive.rsplit(['/', '\\']).next().unwrap_or(archive)
}

#[cfg(test)]
mod tests;
