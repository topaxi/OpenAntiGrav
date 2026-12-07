//! The climb from the grid, and a wall met on it before the craft is up to speed.
//!
//! [`super::SpeedPlan::lower`] writes each sample of a failure's lookback down to what
//! the craft did there. On the standing lap at full throttle from the grid
//! those speeds are the climb from rest, nothing the craft chose and slower
//! than any flying lap drives them. Two answers follow (`docs/gameplay/ai.md`,
//! "The climb from the grid"); both are **chosen, not measured**:
//!
//! - **A wall met before the craft is one place ([`SITE`]) from the grid**
//!   lowers nothing and does not fail a verification. A grid that stands its
//!   front rows aimed at a wall is the grid's geometry, which a player meets
//!   too, not a corner taken too fast; the website's figure-eight, gridded at a
//!   lobe's tip, met the wall 45 ticks in at 68.7 u/s, and every flying lap
//!   then braked to 12-24 u/s there. The flying lap, arriving at racing speed,
//!   says whether the spot needs a ceiling.
//! - **Any other wall on the climb** steps each sample once
//!   ([`super::lower::Step::PerSample`]), not once per tick.

use super::{SITE, Trace};

/// Whether a run is still on its climb from the grid: no tick since the grid
/// has had the plan ask for less than full throttle, and no rescue has put
/// the craft back. Kept tick by tick, because a learning pass's trace is
/// trimmed to its last few lookbacks.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Climb {
    /// The first tick the plan let off, or `Some(0)` after a rescue.
    let_off: Option<u32>,
}

impl Climb {
    /// Counts a tick of the run.
    pub(super) fn see(&mut self, trace: &Trace) {
        if !trace.full && self.let_off.is_none() {
            self.let_off = Some(trace.tick);
        }
    }

    /// The run went back to tick `tick`: a let-off after it has not happened.
    pub(super) fn rewind(&mut self, tick: u32) {
        if self.let_off.is_some_and(|at| at > tick) {
            self.let_off = None;
        }
    }

    /// The run was put back on the line: the climb is over.
    pub(super) fn rescued(&mut self) {
        self.let_off = Some(0);
    }

    /// Whether the run is on the climb, `standing` saying whether it is still
    /// on the standing lap.
    pub(super) fn on(self, standing: bool) -> bool {
        standing && self.let_off.is_none()
    }
}

/// Whether a wall met `progress` samples from the grid, while `climbing`, is
/// met on the launch: inside one [`SITE`], the learner's own width for one
/// place on the line. **Chosen, not measured**: a reach in samples, so it is
/// further on a coarse line (about 400 units on the fixture oval, 55 on a
/// Pulse circuit); no Pulse plan meets a wall that near its grid (the nearest,
/// 154 samples out, `docs/gameplay/ai.md`).
pub(super) fn on_the_launch(progress: i64, climbing: bool) -> bool {
    climbing && progress < i64::from(SITE)
}
