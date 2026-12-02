//! Giving the freed heap back to the operating system after a race.
//!
//! A race load decodes and parses a few hundred megabytes of short-lived data on several
//! threads, and glibc's allocator keeps what is freed in the middle of an arena resident: it
//! only returns the top of a heap by itself. Measured with `mallinfo2` over four Race Box races
//! in one process, the bytes in use stayed at 140 to 180 MB while the arenas grew from 0.86 to
//! 1.8 GB, all of the growth sitting in free chunks. `malloc_trim(0)` hands those pages back
//! (`docs/architecture/memory.md`, "A second race in one session").
//!
//! [`release_freed`] is that call. It takes each arena's lock in turn, so it runs on the thread
//! that has just finished the work that freed the memory (the race build and the race drop),
//! never on the frame thread. A third call at the race hand-off, for what the loading stage's swap
//! frees, moved no number and was dropped (`docs/architecture/memory.md`).
//!
//! [`pin_mmap_threshold`] is the other half: glibc raises its mmap threshold whenever a mapped
//! chunk is freed, so one large buffer freed on a load thread sends every later large buffer to
//! the arenas, where it stays resident (`docs/architecture/memory.md`, "The mmap threshold").

use std::sync::atomic::{AtomicU64, Ordering};

static RELEASES: AtomicU64 = AtomicU64::new(0);

/// How many times [`release_freed`] has run in this process, on every platform (a test that
/// checks the call is made does not depend on the allocator).
#[must_use]
pub fn releases() -> u64 {
    RELEASES.load(Ordering::Relaxed)
}

/// Returns the pages the allocator holds free to the operating system. Costs a pass over every
/// arena, so call it where a large amount was just freed, not per frame.
pub fn release_freed() {
    RELEASES.fetch_add(1, Ordering::Relaxed);
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        let start = web_time::Instant::now();
        trim();
        log::debug!("returned freed heap to the system in {:?}", start.elapsed());
    }
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[allow(unsafe_code)]
fn trim() {
    // SAFETY: `malloc_trim` takes only a pad size, may be called from any thread at any time
    // and touches nothing the program owns; it only returns free pages to the kernel.
    unsafe {
        libc::malloc_trim(0);
    }
}

/// The size from which glibc serves an allocation with its own mapping, which goes back to the
/// kernel when freed (`docs/architecture/memory.md`, "The mmap threshold").
pub const MMAP_THRESHOLD: usize = 4 * 1024 * 1024;

/// What [`pin_mmap_threshold`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pin {
    /// The threshold is fixed at this many bytes (and glibc no longer adjusts it).
    Set(usize),
    /// `MALLOC_MMAP_THRESHOLD_` or `GLIBC_TUNABLES` sets it in the environment: glibc applied it
    /// at start-up and it stays.
    EnvironmentKept,
    /// This allocator has no such threshold.
    NotGlibc,
}

/// Fixes glibc's mmap threshold at [`MMAP_THRESHOLD`] for the whole process, once, before any
/// load thread runs. A user's `MALLOC_MMAP_THRESHOLD_`, or a `glibc.malloc.mmap_threshold` in
/// `GLIBC_TUNABLES`, wins. Elsewhere (bionic, musl, macOS,
/// Windows, the web) this does nothing.
pub fn pin_mmap_threshold() -> Pin {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        let environment_set = std::env::var_os("MALLOC_MMAP_THRESHOLD_").is_some()
            || std::env::var("GLIBC_TUNABLES")
                .is_ok_and(|tunables| tunables.contains("glibc.malloc.mmap_threshold"));
        let pin = set_mmap_threshold(environment_set, MMAP_THRESHOLD);
        match pin {
            Pin::Set(bytes) => log::debug!("glibc mmap threshold pinned at {bytes} bytes"),
            Pin::EnvironmentKept => {
                log::debug!("glibc mmap threshold left to the environment");
            }
            Pin::NotGlibc => {}
        }
        pin
    }
    #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
    Pin::NotGlibc
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[allow(unsafe_code)]
fn set_mmap_threshold(environment_set: bool, bytes: usize) -> Pin {
    if environment_set {
        return Pin::EnvironmentKept;
    }
    let Ok(value) = libc::c_int::try_from(bytes) else {
        return Pin::NotGlibc;
    };
    // SAFETY: `mallopt` takes two integers, may be called from any thread at any time and
    // touches nothing the program owns; it only changes the allocator's own tuning.
    let accepted = unsafe { libc::mallopt(libc::M_MMAP_THRESHOLD, value) };
    if accepted == 1 {
        Pin::Set(bytes)
    } else {
        Pin::NotGlibc
    }
}

#[cfg(all(test, target_os = "linux", target_env = "gnu"))]
mod tests {
    use super::*;
    use std::hint::black_box;

    fn mapped_bytes() -> usize {
        // SAFETY: `mallinfo2` only reads the allocator's counters.
        #[allow(unsafe_code)]
        unsafe {
            libc::mallinfo2().hblkhd
        }
    }

    #[test]
    fn an_environment_threshold_is_not_overridden() {
        assert_eq!(
            set_mmap_threshold(true, MMAP_THRESHOLD),
            Pin::EnvironmentKept
        );
    }

    /// Without the pin, freeing the 16 MiB buffer raises glibc's threshold to 16 MiB and the
    /// 5 MiB buffer after it comes out of the arena, not a mapping. One test per process under
    /// nextest, so the process-wide setting does not reach another test.
    #[test]
    fn a_big_free_does_not_move_the_threshold_once_it_is_pinned() {
        assert_eq!(
            set_mmap_threshold(false, MMAP_THRESHOLD),
            Pin::Set(MMAP_THRESHOLD)
        );
        drop(black_box(vec![1_u8; 16 << 20]));
        let before = mapped_bytes();
        let kept = black_box(vec![1_u8; 5 << 20]);
        assert!(
            mapped_bytes() >= before + (5 << 20),
            "a 5 MiB buffer should be its own mapping above a {MMAP_THRESHOLD} byte threshold"
        );
        drop(kept);
    }
}
