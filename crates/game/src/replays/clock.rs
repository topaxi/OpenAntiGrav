//! The wall-clock start and end of a race being recorded, for the replay header
//! (`docs/formats/replay-file.md`, "Start and end time").
//!
//! Observed once a frame from what the recording has grown by, so the pause menu, photo mode, a
//! lost focus, a suspend and time the frame loop dropped are all the same thing here: wall time
//! with no ticks to show for it. It is kept apart as stopped time, and the start and end stay
//! when they were.

/// A gap between two ticks longer than this has time in it that the race did not run. The frame loop's tick
/// clock runs at most eight ticks for one frame (`oag_core::tick::TickClock`) and drops the rest.
const LONGEST_FRAME_MS: u64 = 133;

/// The start, the last tick and the stopped time of one recording.
#[derive(Debug, Clone, Default)]
pub struct RecordingClock {
    started_ms: u64,
    ended_ms: u64,
    ticks: u64,
    stopped_ms: i64,
}

impl RecordingClock {
    /// The recording holds `ticks` ticks at `now_ms` (Unix milliseconds), at `tick_rate` a second.
    /// A call with no new tick changes nothing.
    pub fn observe(&mut self, now_ms: u64, ticks: u64, tick_rate: u32) {
        if ticks <= self.ticks || tick_rate == 0 {
            return;
        }
        let ran_ms = (ticks - self.ticks).saturating_mul(1_000) / u64::from(tick_rate);
        if self.ticks == 0 {
            self.started_ms = now_ms.saturating_sub(ran_ms);
        } else {
            let gap_ms = now_ms.saturating_sub(self.ended_ms);
            // Both ways: a batch of ticks arriving at once (a network race's confirmed run)
            // gives back what the wait before it was counted as.
            let extra_ms = i64::try_from(gap_ms).unwrap_or(i64::MAX)
                - i64::try_from(ran_ms).unwrap_or(i64::MAX);
            if gap_ms > LONGEST_FRAME_MS || extra_ms < -(LONGEST_FRAME_MS as i64) {
                self.stopped_ms = self.stopped_ms.saturating_add(extra_ms);
            }
        }
        self.ended_ms = now_ms;
        self.ticks = ticks;
    }

    /// Writes the three header keys; nothing when no tick was ever observed.
    pub fn stamp(&self, header: &mut oag_replay::Header) {
        if self.ticks == 0 {
            return;
        }
        header.started_unix_ms = Some(self.started_ms);
        header.ended_unix_ms = Some(self.ended_ms);
        header.stopped_ms = u64::try_from(self.stopped_ms).unwrap_or(0);
    }
}

/// Now, as Unix milliseconds. `web_time`, since `std::time::SystemTime::now` panics on the web.
#[must_use]
pub fn now_ms() -> u64 {
    web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

#[cfg(test)]
mod tests;
