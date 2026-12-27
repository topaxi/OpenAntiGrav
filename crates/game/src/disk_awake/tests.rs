use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

static BEATS: AtomicUsize = AtomicUsize::new(0);
static UNWANTED_BEATS: AtomicUsize = AtomicUsize::new(0);

fn counting_beat() -> Box<dyn FnMut() + Send> {
    Box::new(|| {
        BEATS.fetch_add(1, Ordering::SeqCst);
    })
}

fn unwanted_beat() -> Box<dyn FnMut() + Send> {
    Box::new(|| {
        UNWANTED_BEATS.fetch_add(1, Ordering::SeqCst);
    })
}

fn awake_every_few_milliseconds() -> DiskAwake {
    DiskAwake {
        on: false,
        enabled: true,
        period: Duration::from_millis(5),
        beat: counting_beat,
    }
}

fn beats_within_ten_seconds(more_than: usize) -> usize {
    let end = Instant::now() + Duration::from_secs(10);
    while BEATS.load(Ordering::SeqCst) <= more_than && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(1));
    }
    BEATS.load(Ordering::SeqCst)
}

/// The worker has taken every message sent before this call.
fn worker_has_caught_up() {
    let mut task = worker().run(|| ());
    task.join();
}

#[test]
fn a_running_race_has_the_worker_read_and_a_paused_one_does_not() {
    let mut awake = awake_every_few_milliseconds();
    assert!(!awake.reading());
    awake.update(true);
    assert!(awake.reading());
    let started = beats_within_ten_seconds(2);
    assert!(started > 2, "the worker called the beat every period");

    awake.update(false);
    assert!(!awake.reading());
    worker_has_caught_up();
    let stopped = BEATS.load(Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(
        BEATS.load(Ordering::SeqCst),
        stopped,
        "no read once the race is paused"
    );

    awake.update(true);
    assert!(
        beats_within_ten_seconds(stopped) > stopped,
        "and again when it resumes"
    );
}

#[test]
fn a_switched_off_game_never_reads() {
    let mut awake = awake_every_few_milliseconds();
    awake.enabled = false;
    awake.beat = unwanted_beat;
    awake.update(true);
    worker_has_caught_up();
    std::thread::sleep(Duration::from_millis(50));
    assert!(!awake.reading());
    assert_eq!(UNWANTED_BEATS.load(Ordering::SeqCst), 0);
}

/// The bytes this process has had the storage layer read, which a read past the page cache adds
/// to and a cached one does not.
#[cfg(target_os = "linux")]
fn storage_read_bytes() -> Option<u64> {
    let io = std::fs::read_to_string("/proc/self/io").ok()?;
    io.lines()
        .find_map(|line| line.strip_prefix("read_bytes: ")?.trim().parse().ok())
}

#[cfg(target_os = "linux")]
#[test]
fn a_read_goes_to_the_drive_and_not_to_the_page_cache() {
    let Some(before) = storage_read_bytes() else {
        eprintln!("no /proc/self/io: skipped");
        return;
    };
    let mut pinger = Pinger::default();
    for _ in 0..8 {
        pinger.beat();
    }
    if !matches!(pinger.state, State::Open(..)) {
        // A file system that has no direct reads (tmpfs, an overlay): the game stays off there.
        eprintln!("the test binary cannot be read directly here: skipped");
        return;
    }
    let read = storage_read_bytes().expect("read before") - before;
    assert!(
        read >= 7 * BLOCK as u64,
        "eight beats asked the storage layer for {read} bytes"
    );
}
