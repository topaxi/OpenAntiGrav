//! What the dev overlay's `VIDEO` row says about the movie on screen beyond its decoder's name:
//! the stream's codec and size, and what a picture costs to decode.
//!
//! The row's caller names the decoder; the movie that is on screen publishes its [`Stream`] here
//! ([`show`]), as a loading thread lists itself in [`super::load`]. No picture is timed unless
//! the last overlay drawn was [`super::Overlay::Dev`] ([`wanted`]).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// How many decoded pictures the mean is over: about a second of a 30 Hz movie.
const WINDOW: usize = 30;

static WANTED: AtomicBool = AtomicBool::new(false);
static SHOWN: Mutex<Option<Arc<Stream>>> = Mutex::new(None);

/// One movie's stream and its recent decode times. A field a decoder cannot know is `None` and
/// left off the row.
#[derive(Debug)]
pub struct Stream {
    codec: Option<&'static str>,
    size: (u32, u32),
    times: Mutex<VecDeque<Duration>>,
}

impl Stream {
    #[must_use]
    pub fn new(codec: Option<&'static str>, size: (u32, u32)) -> Self {
        Self {
            codec,
            size,
            times: Mutex::new(VecDeque::new()),
        }
    }

    /// What one picture took to decode.
    pub fn record(&self, took: Duration) {
        let mut times = self.times.lock().unwrap_or_else(PoisonError::into_inner);
        if times.len() == WINDOW {
            times.pop_front();
        }
        times.push_back(took);
    }

    /// The mean of the recent decode times, `None` before the first.
    #[must_use]
    pub fn mean(&self) -> Option<Duration> {
        let times = self.times.lock().unwrap_or_else(PoisonError::into_inner);
        let count = u32::try_from(times.len()).ok().filter(|&n| n > 0)?;
        Some(times.iter().sum::<Duration>() / count)
    }

    fn details(&self) -> String {
        let mut out = String::new();
        if let Some(codec) = self.codec {
            out = format!(" {codec}");
        }
        let (width, height) = self.size;
        out = format!("{out} {width}x{height}");
        if let Some(mean) = self.mean() {
            out = format!("{out} {:.1} MS", mean.as_secs_f64() * 1000.0);
        }
        out
    }
}

/// Whether anyone reads decode times: the dev overlay is up.
#[must_use]
pub fn wanted() -> bool {
    WANTED.load(Ordering::Relaxed)
}

/// Set by [`super::draw_list`] from the overlay it draws.
pub fn set_wanted(wanted: bool) {
    WANTED.store(wanted, Ordering::Relaxed);
}

/// `stream` is the movie on screen now.
pub fn show(stream: &Arc<Stream>) {
    *SHOWN.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(stream));
}

/// The `VIDEO` row for the decoder `label`, with whatever the movie on screen published.
pub(super) fn row(label: &str) -> String {
    let shown = SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let details = shown.as_deref().map_or_else(String::new, Stream::details);
    format!("VIDEO {label}{details}")
}

#[cfg(test)]
mod tests;
