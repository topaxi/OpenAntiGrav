//! Which thread draws frames, and in debug builds what it reads.
//!
//! The host marks the thread once ([`mark_frame_thread`]) and says when it has started drawing
//! ([`frame_began`]). From then on a disc, archive or file read on it, reported through
//! [`note_read`] by the reader that does it, is logged once per call site. A thread the frame
//! thread waits for ([`crate::on_big_stack`], [`crate::par_map`]) carries the mark, since the
//! frame pays for its reads too. `note_read` and the counting compile to nothing in release and
//! in the browser, where every read is on the page's thread
//! (`docs/architecture/frame-thread-reads.md`).

use std::cell::Cell;
use std::fmt;

thread_local! {
    static FRAME: Cell<bool> = const { Cell::new(false) };
    static DRAWING: Cell<bool> = const { Cell::new(false) };
    static READS: Cell<u64> = const { Cell::new(0) };
}

/// Marks the calling thread as the one that draws frames.
pub fn mark_frame_thread() {
    FRAME.with(|frame| frame.set(true));
}

/// Whether the calling thread is the one that draws frames, or one it is waiting for.
#[must_use]
pub fn is_frame_thread() -> bool {
    FRAME.with(Cell::get)
}

/// The calling thread has started drawing frames: reads on it from now on are reported. What a
/// boot reads before the first frame stalls none.
#[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
pub fn frame_began() {
    if !DRAWING.with(|drawing| drawing.replace(true)) {
        mark_frame_thread();
        log::debug!("frame-thread reads are reported from here");
    }
}

/// Release and browser builds report nothing.
#[cfg(not(all(debug_assertions, not(target_arch = "wasm32"))))]
#[inline(always)]
pub fn frame_began() {}

/// The reads [`note_read`] reported on the calling thread.
#[must_use]
pub fn reads() -> u64 {
    READS.with(Cell::get)
}

/// The calling thread's mark, to hand to a thread it waits for.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Mark {
    frame: bool,
    drawing: bool,
}

impl Mark {
    pub(crate) fn current() -> Self {
        Self {
            frame: FRAME.with(Cell::get),
            drawing: DRAWING.with(Cell::get),
        }
    }

    pub(crate) fn apply(self) {
        FRAME.with(|frame| frame.set(self.frame));
        DRAWING.with(|drawing| drawing.set(self.drawing));
    }
}

/// Reports one read of `what`: `kind` is `"disc open"`, `"archive read"` and the like. A no-op
/// except on the frame thread of a debug build.
#[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
pub fn note_read(kind: &'static str, what: fmt::Arguments<'_>) {
    if !DRAWING.with(Cell::get) || !is_frame_thread() {
        return;
    }
    let count = READS.with(|reads| {
        let count = reads.get() + 1;
        reads.set(count);
        count
    });
    report::read(kind, what, count);
}

/// Release and browser builds report nothing.
#[cfg(not(all(debug_assertions, not(target_arch = "wasm32"))))]
#[inline(always)]
pub fn note_read(_kind: &'static str, _what: fmt::Arguments<'_>) {}

/// Waits until every read reported so far is logged. The host calls it before it exits.
pub fn flush() {
    #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
    report::flush();
}

#[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
mod report {
    use std::backtrace::Backtrace;
    use std::collections::BTreeSet;
    use std::fmt;
    use std::sync::LazyLock;
    use std::sync::mpsc::{self, Receiver, Sender};

    /// Past this many reads on one thread no more call sites are looked for: each costs a
    /// captured backtrace and, on the reporter, its symbols.
    const ATTRIBUTED: u64 = 2000;

    /// The crates that do reading on someone's behalf, the title packages' openers among them: a
    /// call site is the first frame outside them.
    const PLUMBING: [&str; 9] = [
        "crates/thread/",
        "crates/disc/",
        "crates/assets/",
        "crates/source/",
        "crates/pulse/",
        "crates/pure/",
        "crates/hd/",
        "crates/omega/",
        "crates/2048/",
    ];

    enum Message {
        Read {
            kind: &'static str,
            what: String,
            backtrace: Backtrace,
        },
        Flush(Sender<()>),
    }

    /// The thread that turns backtraces into call sites: symbolising one takes up to hundreds
    /// of milliseconds, which the frame thread must not pay. Started by the first read; `None`
    /// if it would not start.
    static REPORTER: LazyLock<Option<Sender<Message>>> = LazyLock::new(|| {
        let (send, receive) = mpsc::channel();
        std::thread::Builder::new()
            .name("frame-read-report".to_string())
            .spawn(move || report_from(&receive))
            .map_err(|why| log::error!("frame-read-report: could not start a thread: {why}"))
            .ok()
            .map(|_| send)
    });

    fn report_from(messages: &Receiver<Message>) {
        let mut seen = BTreeSet::new();
        for message in messages {
            match message {
                Message::Read {
                    kind,
                    what,
                    backtrace,
                } => {
                    let site = site(&backtrace.to_string());
                    if seen.insert((kind, site.clone())) {
                        log::warn!("frame-thread read: {kind} at {site} ({what})");
                    }
                }
                Message::Flush(done) => {
                    let _ = done.send(());
                }
            }
        }
    }

    pub(super) fn read(kind: &'static str, what: fmt::Arguments<'_>, count: u64) {
        if count > ATTRIBUTED {
            if count == ATTRIBUTED + 1 {
                log::warn!(
                    "frame-thread read: {ATTRIBUTED} reads, call sites are no longer looked for"
                );
            }
            return;
        }
        if let Some(reporter) = REPORTER.as_ref() {
            let _ = reporter.send(Message::Read {
                kind,
                what: what.to_string(),
                // Unresolved: `Display` symbolises, on the reporter.
                backtrace: Backtrace::force_capture(),
            });
        }
    }

    pub(super) fn flush() {
        let Some(reporter) = REPORTER.as_ref() else {
            return;
        };
        let (done, finished) = mpsc::channel();
        if reporter.send(Message::Flush(done)).is_ok() {
            let _ = finished.recv();
        }
    }

    /// The innermost frame of ours that is not plumbing, and the game frame that led to it.
    pub(super) fn site(backtrace: &str) -> String {
        let ours: Vec<&str> = backtrace
            .lines()
            .filter_map(|line| line.trim().strip_prefix("at "))
            .filter(|at| !at.contains("/rustc/") && !at.contains("/registry/"))
            .filter_map(|at| at.find("crates/").map(|from| &at[from..]))
            .filter(|at| PLUMBING.iter().all(|plumbing| !at.starts_with(plumbing)))
            // `file:line:column`, without the column.
            .filter_map(|at| at.rsplit_once(':').map(|(line, _)| line))
            .collect();
        let Some((&first, rest)) = ours.split_first() else {
            return "an unknown site".to_string();
        };
        let in_session = |at: &&&str| at.starts_with("crates/game/src/app/");
        match rest.iter().find(in_session) {
            Some(from) if !in_session(&&first) => format!("{first}, from {from}"),
            _ => first.to_string(),
        }
    }
}

#[cfg(test)]
mod tests;
