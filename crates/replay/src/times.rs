//! A recording's start and end time, checked against its length (`docs/formats/replay-file.md`,
//! "Start and end time").
//!
//! The three header keys are the composition root's to write. This crate reads no clock: it only
//! compares the numbers it is handed.

use crate::header::Header;

/// What a span may differ from the recording's length by, before the length's own share.
pub const TOLERANCE_MS: u64 = 2_000;

/// The share of the length added to [`TOLERANCE_MS`], as one part in this many.
pub const TOLERANCE_PER: u64 = 100;

/// Whether a header's start and end time fit the recording's length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Times {
    /// The file carries none.
    Absent,
    /// They fit.
    Agrees,
    /// They do not.
    Disagrees(Fault),
}

/// Why a header's times do not fit its recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Fault {
    /// A start without an end, or an end without a start.
    #[error("only one of the start and end time is there")]
    OneMissing,
    /// The end is earlier than the start.
    #[error("the end time is before the start time")]
    EndsBeforeStart,
    /// The time between them, less the stopped time, is not the recording's length.
    #[error("{ran_ms} ms passed for a recording {length_ms} ms long")]
    Length {
        /// End less start, less the stopped time.
        ran_ms: u64,
        /// The ticks at the header's tick rate.
        length_ms: u64,
    },
}

impl Header {
    /// Checks the start and end time against a recording of `ticks` ticks. A header with no length
    /// to compare against (no ticks, no tick rate) reads as carrying none.
    #[must_use]
    pub fn check_times(&self, ticks: u64) -> Times {
        let (start, end) = match (self.started_unix_ms, self.ended_unix_ms) {
            (None, None) => return Times::Absent,
            (Some(start), Some(end)) => (start, end),
            _ => return Times::Disagrees(Fault::OneMissing),
        };
        let Some(span) = end.checked_sub(start) else {
            return Times::Disagrees(Fault::EndsBeforeStart);
        };
        if ticks == 0 || self.tick_rate == 0 {
            return Times::Absent;
        }
        let ran_ms = span.saturating_sub(self.stopped_ms);
        let length_ms = ticks.saturating_mul(1_000) / u64::from(self.tick_rate);
        if ran_ms.abs_diff(length_ms) > TOLERANCE_MS + length_ms / TOLERANCE_PER {
            return Times::Disagrees(Fault::Length { ran_ms, length_ms });
        }
        Times::Agrees
    }
}

#[cfg(test)]
mod tests;
