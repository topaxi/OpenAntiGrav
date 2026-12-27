//! Where a sound's samples are freed. The test binary's allocator notes which thread frees the
//! blocks the tests watch, found by their sizes, so the claim is read off the free itself.

#![allow(unsafe_code)]

use super::super::Sound;
use super::give_back_in_steps;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Sample counts no other block in the test binary has the byte size of.
const SONG_SAMPLES: usize = 1_572_866;
const SHARED_SAMPLES: usize = 1_572_882;
const EFFECT_SAMPLES: usize = 4_098;
const STEPPED_SAMPLES: usize = 1_572_898;

thread_local! {
    static ME: Cell<u64> = const { Cell::new(0) };
    /// How many times this thread shrank a block of a megabyte or more.
    static SHRINKS: Cell<u32> = const { Cell::new(0) };
}
static NEXT_THREAD: AtomicU64 = AtomicU64::new(1);
static SONG_FREED_BY: AtomicU64 = AtomicU64::new(0);
static SHARED_FREED_BY: AtomicU64 = AtomicU64::new(0);
static EFFECT_FREED_BY: AtomicU64 = AtomicU64::new(0);

/// A number for the calling thread, from 1, taken without allocating.
fn this_thread() -> u64 {
    ME.with(|me| {
        if me.get() == 0 {
            me.set(NEXT_THREAD.fetch_add(1, Ordering::Relaxed));
        }
        me.get()
    })
}

struct Watching;

// SAFETY: every call is passed to `System` unchanged; the only addition is an atomic store.
unsafe impl GlobalAlloc for Watching {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's contract for `alloc`.
        unsafe { System.alloc(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if layout.size() >= 1 << 20 && new_size < layout.size() {
            SHRINKS.with(|shrinks| shrinks.set(shrinks.get() + 1));
            if let Some(freed_by) = Self::watched(layout.size()) {
                freed_by.store(this_thread(), Ordering::SeqCst);
            }
        }
        // SAFETY: the caller's contract for `realloc`.
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        let freed_by = Self::watched(layout.size());
        if let Some(freed_by) = freed_by {
            freed_by.store(this_thread(), Ordering::SeqCst);
        }
        // SAFETY: the caller's contract for `dealloc`.
        unsafe { System.dealloc(ptr, layout) }
    }
}

impl Watching {
    /// Where the thread that lets go of a block of this size is noted.
    fn watched(size: usize) -> Option<&'static AtomicU64> {
        match size {
            n if n == SONG_SAMPLES * 2 => Some(&SONG_FREED_BY),
            n if n == SHARED_SAMPLES * 2 => Some(&SHARED_FREED_BY),
            n if n == EFFECT_SAMPLES * 2 => Some(&EFFECT_FREED_BY),
            _ => None,
        }
    }
}

#[global_allocator]
static ALLOCATOR: Watching = Watching;

fn freed_within_ten_seconds(freed_by: &AtomicU64) -> u64 {
    let end = Instant::now() + Duration::from_secs(10);
    while freed_by.load(Ordering::SeqCst) == 0 && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(1));
    }
    freed_by.load(Ordering::SeqCst)
}

#[test]
fn a_song_is_freed_by_a_thread_that_is_not_the_one_that_dropped_it() {
    let song = Sound::new(vec![0; SONG_SAMPLES], 2, 48_000).expect("a whole number of frames");
    let held_by_a_voice = song.clone();
    drop(song);
    assert_eq!(
        SONG_FREED_BY.load(Ordering::SeqCst),
        0,
        "a sound still held by another owner keeps its samples"
    );
    drop(held_by_a_voice);
    let freed_by = freed_within_ten_seconds(&SONG_FREED_BY);
    assert_ne!(freed_by, 0, "the samples were freed");
    assert_ne!(
        freed_by,
        this_thread(),
        "and not by the thread that dropped them"
    );
}

#[test]
fn an_effect_is_freed_where_it_is_dropped() {
    let effect = Sound::new(vec![0; EFFECT_SAMPLES], 2, 48_000).expect("a whole number of frames");
    drop(effect);
    assert_eq!(EFFECT_FREED_BY.load(Ordering::SeqCst), this_thread());
}

#[test]
fn sounds_that_share_a_waveform_free_it_once_with_the_last_of_them() {
    let samples = Arc::new(vec![0; SHARED_SAMPLES]);
    let a = Sound::shared(Arc::clone(&samples), 2, 48_000).expect("a whole number of frames");
    let b = Sound::shared(samples, 2, 44_100).expect("a whole number of frames");
    drop(a);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(SHARED_FREED_BY.load(Ordering::SeqCst), 0);
    drop(b);
    assert_ne!(freed_within_ten_seconds(&SHARED_FREED_BY), 0);
}

#[test]
fn a_song_is_given_back_a_piece_at_a_time() {
    let before = SHRINKS.with(Cell::get);
    // Out of the optimiser's sight, which would otherwise remove an allocation nobody reads.
    give_back_in_steps(std::hint::black_box(vec![0; STEPPED_SAMPLES]));
    let steps = SHRINKS.with(Cell::get) - before;
    // Three megabytes are twelve steps of a quarter megabyte, of which the nine that begin on a
    // block of a megabyte or more are counted; one unmap of the whole is not even one more.
    assert!(
        steps >= 8,
        "a song of three megabytes went back in {steps} steps"
    );
}
