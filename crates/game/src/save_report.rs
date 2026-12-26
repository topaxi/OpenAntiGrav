//! What each writer says to the save notice: which sources are being written, and which failed,
//! with what a retry needs (`docs/ui/save-notice.md`).
//!
//! A writer holds a [`Pending`] from the moment it is asked until it ends, whether or not it
//! found anything left to write, so an overtaken writer leaves nothing behind.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use oag_replay::Replay;
use oag_ui::save_notice::{Source, Sources};

/// What it takes to write again what was not written.
#[derive(Debug)]
pub enum Retry {
    /// The records, from the session's own copy.
    Records,
    /// The settings, from the session's own copy.
    Settings,
    /// This ghost.
    Ghost {
        path: PathBuf,
        key: oag_records::Key,
        replay: Box<Replay>,
    },
    /// This finished race's replay.
    Replay {
        root: PathBuf,
        target: PathBuf,
        replay: Arc<Replay>,
    },
    /// Where the race music stood.
    Music {
        path: PathBuf,
        title: String,
        state: oag_sound::RaceMusicState,
    },
    /// An AI pilot's file.
    Pilot {
        dir: PathBuf,
        name: String,
        text: String,
    },
    /// The replay the player asked to keep.
    Keep(Box<crate::replays::Entry>),
}

impl Retry {
    /// Writes again what a writer on its own thread was given, or hands back what only the
    /// running game can write.
    #[must_use]
    pub fn write_again(self) -> Option<Self> {
        match self {
            Self::Ghost { path, key, replay } => {
                crate::ghosts::save_in_background_to(path, key, *replay);
            }
            Self::Replay {
                root,
                target,
                replay,
            } => crate::replays::write_auto_in_background(root, target, replay),
            Self::Music { path, title, state } => {
                crate::music_state::write_in_background(path, title, state);
            }
            other => return Some(other),
        }
        None
    }

    fn source(&self) -> Source {
        match self {
            Self::Records => Source::Records,
            Self::Settings => Source::Settings,
            Self::Ghost { .. } => Source::Ghost,
            Self::Replay { .. } => Source::Replay,
            Self::Music { .. } => Source::Music,
            Self::Pilot { .. } => Source::Pilot,
            Self::Keep(_) => Source::Keep,
        }
    }
}

static PENDING: [AtomicUsize; Source::ALL.len()] =
    [const { AtomicUsize::new(0) }; Source::ALL.len()];
static FAILED: Mutex<[Option<Retry>; Source::ALL.len()]> =
    Mutex::new([const { None }; Source::ALL.len()]);

fn failures() -> MutexGuard<'static, [Option<Retry>; Source::ALL.len()]> {
    FAILED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// One write under way.
#[derive(Debug)]
pub struct Pending(Source);

/// Counts a write of `source` until the result is dropped.
#[must_use]
pub fn pending(source: Source) -> Pending {
    PENDING[source.index()].fetch_add(1, Ordering::SeqCst);
    Pending(source)
}

impl Drop for Pending {
    fn drop(&mut self) {
        PENDING[self.0.index()].fetch_sub(1, Ordering::SeqCst);
    }
}

/// A write failed; the player may ask for `retry`.
pub fn failed(retry: Retry) {
    let slot = retry.source().index();
    failures()[slot] = Some(retry);
}

/// A write of a whole file ended well, so an earlier failure of it is moot. Only for sources
/// whose every write holds all the source's state.
pub fn succeeded(source: Source) {
    failures()[source.index()] = None;
}

/// Takes what a retry of `source` needs, which also answers the failure.
pub fn take(source: Source) -> Option<Retry> {
    failures()[source.index()].take()
}

/// The sources being written and those whose failure is unanswered.
#[must_use]
pub fn snapshot() -> (Sources, Sources) {
    let failures = failures();
    Source::ALL.into_iter().fold(
        (Sources::NONE, Sources::NONE),
        |(mut pending, mut failed), source| {
            if PENDING[source.index()].load(Ordering::SeqCst) > 0 || testing::stuck(source) {
                pending = pending.with(source);
            }
            if failures[source.index()].is_some() {
                failed = failed.with(source);
            }
            (pending, failed)
        },
    )
}

/// Debug builds only, for a test or a picture of the notice: `OAG_TEST_SAVE_STUCK` names a
/// source that reads as being written for good, `OAG_TEST_SAVE_DELAY_MS` delays every writer
/// and `OAG_TEST_SAVE_FAIL` names a source whose first write fails.
pub mod testing {
    use oag_ui::save_notice::Source;

    #[cfg(debug_assertions)]
    fn named(variable: &str, source: Source) -> bool {
        std::env::var(variable).is_ok_and(|names| {
            let name = format!("{source:?}").to_lowercase();
            names.split(',').any(|one| one.trim() == name)
        })
    }

    pub(super) fn stuck(source: Source) -> bool {
        #[cfg(debug_assertions)]
        {
            named("OAG_TEST_SAVE_STUCK", source)
        }
        #[cfg(not(debug_assertions))]
        {
            let _ = source;
            false
        }
    }

    /// Called by a writer before it writes: the delay, then the failure asked for.
    ///
    /// # Errors
    /// The first write of a source named in `OAG_TEST_SAVE_FAIL`.
    pub fn check(source: Source) -> anyhow::Result<()> {
        #[cfg(debug_assertions)]
        {
            use std::sync::atomic::{AtomicU8, Ordering};
            static FAILED_ONCE: AtomicU8 = AtomicU8::new(0);
            if let Some(ms) = std::env::var("OAG_TEST_SAVE_DELAY_MS")
                .ok()
                .and_then(|ms| ms.parse().ok())
            {
                std::thread::sleep(std::time::Duration::from_millis(ms));
            }
            let bit = 1 << source.index();
            if named("OAG_TEST_SAVE_FAIL", source)
                && FAILED_ONCE.fetch_or(bit, Ordering::SeqCst) & bit == 0
            {
                anyhow::bail!("a failure asked for by OAG_TEST_SAVE_FAIL");
            }
        }
        let _ = source;
        Ok(())
    }
}
