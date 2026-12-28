//! Where a tick's time goes, for a port that has no profiler: off unless the `tick-span`
//! feature is on, and then timed by a clock the caller supplies. Nothing here reads a
//! clock of its own or reaches the simulation's state.
//!
//! Time is exclusive: a part entered inside another takes its time out of the outer one.
//! Single-threaded, as the tick is.

/// What a span of a tick is counted as.
#[derive(Debug, Clone, Copy)]
pub enum Part {
    Rest,
    Physics,
    Ai,
    Collision,
    /// The particle stage's advance; [`take_particles`] reads it, not [`take`].
    Particles,
}

/// Ends the span when dropped.
#[derive(Debug)]
pub struct Scope {
    #[cfg(feature = "tick-span")]
    outer: usize,
}

#[cfg(not(feature = "tick-span"))]
#[inline]
#[must_use]
pub fn enter(_part: Part) -> Scope {
    Scope {}
}

#[cfg(feature = "tick-span")]
pub use timed::{count, enter, install, take, take_particles};

#[cfg(feature = "tick-span")]
mod timed {
    use super::{Part, Scope};
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

    static CLOCK: OnceLock<fn() -> u32> = OnceLock::new();
    static TOTALS: [AtomicUsize; 5] = [const { AtomicUsize::new(0) }; 5];
    static CURRENT: AtomicUsize = AtomicUsize::new(0);
    static SINCE: AtomicUsize = AtomicUsize::new(0);
    static COUNTS: AtomicBool = AtomicBool::new(true);

    /// A counter that wraps; differences of it are summed.
    pub fn install(clock: fn() -> u32) {
        let _ = CLOCK.set(clock);
    }

    /// Whether spans are timed from here on. A tick has over a hundred, so where reading the
    /// clock is dear a port times one tick in several. Not to be called inside a span, and
    /// [`take`] follows switching it on.
    pub fn count(on: bool) {
        COUNTS.store(on, Relaxed);
    }

    fn switch(to: usize) -> usize {
        if !COUNTS.load(Relaxed) {
            return 0;
        }
        let Some(clock) = CLOCK.get() else { return 0 };
        let now = clock() as usize;
        let from = CURRENT.swap(to, Relaxed);
        let passed = (now as u32).wrapping_sub(SINCE.swap(now, Relaxed) as u32);
        TOTALS[from].fetch_add(passed as usize, Relaxed);
        from
    }

    #[must_use]
    pub fn enter(part: Part) -> Scope {
        Scope {
            outer: switch(part as usize),
        }
    }

    /// The clock counts of each [`Part`] since the last call, in the order they are declared.
    pub fn take() -> [u32; 4] {
        switch(CURRENT.load(Relaxed));
        std::array::from_fn(|i| TOTALS[i].swap(0, Relaxed) as u32)
    }

    /// The clock counts of [`Part::Particles`] since the last call, which [`take`] leaves.
    pub fn take_particles() -> u32 {
        switch(CURRENT.load(Relaxed));
        TOTALS[Part::Particles as usize].swap(0, Relaxed) as u32
    }

    impl Drop for Scope {
        fn drop(&mut self) {
            switch(self.outer);
        }
    }
}
