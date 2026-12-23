//! A 64-bit counter shared between threads, on targets with and without a 64-bit atomic.
//!
//! ARMv6K has no `AtomicU64`, and a byte count does not fit a `usize` there: a disc image or
//! an indexing pass runs past 4 GiB. Where the atomic is missing the count sits under a lock.

#[cfg(target_has_atomic = "64")]
pub use atomic::Counter64;
#[cfg(not(target_has_atomic = "64"))]
pub use locked::Counter64;

#[cfg(target_has_atomic = "64")]
mod atomic {
    use std::sync::atomic::{AtomicU64, Ordering};

    /// A shared count. Every operation is relaxed: it orders nothing but itself.
    #[derive(Debug, Default)]
    pub struct Counter64(AtomicU64);

    impl Counter64 {
        /// A count starting at `value`.
        #[must_use]
        pub const fn new(value: u64) -> Self {
            Self(AtomicU64::new(value))
        }

        /// Adds `by` and returns the count before it.
        pub fn add(&self, by: u64) -> u64 {
            self.0.fetch_add(by, Ordering::Relaxed)
        }

        /// The count now.
        #[must_use]
        pub fn get(&self) -> u64 {
            self.0.load(Ordering::Relaxed)
        }
    }
}

// Built under `test` too, so the host exercises the form no host compiles otherwise.
#[cfg(any(test, not(target_has_atomic = "64")))]
mod locked {
    use std::sync::{Mutex, PoisonError};

    /// A shared count. Every operation is relaxed: it orders nothing but itself.
    #[derive(Debug, Default)]
    pub struct Counter64(Mutex<u64>);

    impl Counter64 {
        /// A count starting at `value`.
        #[must_use]
        pub const fn new(value: u64) -> Self {
            Self(Mutex::new(value))
        }

        /// Adds `by` and returns the count before it.
        pub fn add(&self, by: u64) -> u64 {
            let mut count = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            let before = *count;
            *count = before.wrapping_add(by);
            before
        }

        /// The count now.
        #[must_use]
        pub fn get(&self) -> u64 {
            *self.0.lock().unwrap_or_else(PoisonError::into_inner)
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn both_forms_count_past_four_gigabytes() {
        let past = u64::from(u32::MAX) + 7;
        let plain = super::Counter64::new(0);
        let under_lock = super::locked::Counter64::new(0);
        assert_eq!(plain.add(past), 0);
        assert_eq!(under_lock.add(past), 0);
        assert_eq!(plain.add(1), past);
        assert_eq!(under_lock.add(1), past);
        assert_eq!((plain.get(), under_lock.get()), (past + 1, past + 1));
    }
}
