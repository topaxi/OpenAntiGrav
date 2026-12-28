//! Where a sound's samples are freed.
//!
//! Freeing a big buffer returns its pages to the kernel: 4.9 ms for a 29 MiB song, on
//! whichever thread held the last reference
//! (`docs/architecture/music-threads.md`, "The song that ends is freed elsewhere"). A sound this big
//! hands its samples to the background worker instead, which gives them back a piece at a time: one
//! unmap of the whole song holds the process's memory map against every other thread's map change for
//! as long as the kernel takes to release the pages.

use super::Sound;
use std::sync::Arc;

/// A sound whose samples are at least this many bytes is freed on the background worker. A song is
/// tens of MiB and no effect is near one. **The size is chosen, not measured.**
const FREE_ELSEWHERE_BYTES: usize = 1 << 20;

impl Drop for Sound {
    fn drop(&mut self) {
        if self.samples.len() * std::mem::size_of::<i16>() < FREE_ELSEWHERE_BYTES {
            return;
        }
        // The last owner of a waveform several cues share gets the vector; the others only let go.
        if let Some(samples) = Arc::into_inner(std::mem::take(&mut self.samples)) {
            free_elsewhere(samples);
        }
    }
}

/// How many bytes one step of a free gives back. **Chosen, not measured.**
#[cfg(not(any(
    target_arch = "wasm32",
    target_os = "android",
    target_os = "horizon",
    target_os = "psp"
)))]
const GIVE_BACK_STEP_BYTES: usize = 256 * 1024;

/// Hands `samples` to the process's background worker, which is not waited for: a thread started
/// here would be a thread started in the middle of a race (`docs/architecture/music-threads.md`,
/// "A song change starts no thread"). A worker that cannot take them frees them where they stand;
/// in the browser a worker costs more than the free, so they do too. A New 3DS and a PSP return no
/// pages to a kernel, so there a free is cheap where it stands and a worker is a stack for nothing.
/// Android's allocator copies a block to shrink it, so there the worker frees the song whole.
fn free_elsewhere(samples: Vec<i16>) {
    #[cfg(not(any(
        target_arch = "wasm32",
        target_os = "android",
        target_os = "horizon",
        target_os = "psp"
    )))]
    oag_thread::background().detach(move || give_back_in_steps(samples));
    #[cfg(target_os = "android")]
    oag_thread::background().detach(move || drop(samples));
    #[cfg(any(target_arch = "wasm32", target_os = "horizon", target_os = "psp"))]
    drop(samples);
}

/// Gives `samples` back [`GIVE_BACK_STEP_BYTES`] at a time, the tail first, with a yield between
/// the steps. A shrink of a mapped allocation unmaps just that tail, so no step holds the memory
/// map for longer than a piece takes.
#[cfg(not(any(
    target_arch = "wasm32",
    target_os = "android",
    target_os = "horizon",
    target_os = "psp"
)))]
fn give_back_in_steps(mut samples: Vec<i16>) {
    let step = GIVE_BACK_STEP_BYTES / std::mem::size_of::<i16>();
    while samples.len() > step {
        samples.truncate(samples.len() - step);
        samples.shrink_to_fit();
        std::thread::yield_now();
    }
}

#[cfg(test)]
mod tests;
