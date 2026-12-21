use oag_replay::{Header, Times};

use super::*;

const START: u64 = 1_800_000_000_000;

/// Feeds one tick every `frame_ms` from `at`, `ticks` times over, and returns the last time.
fn run(clock: &mut RecordingClock, at: u64, ticks: std::ops::Range<u64>, frame_ms: u64) -> u64 {
    let mut now = at;
    for tick in ticks {
        now += frame_ms;
        clock.observe(now, tick + 1, 60);
    }
    now
}

fn stamped(clock: &RecordingClock, ticks: u64) -> (Header, Times) {
    let mut header = Header::new("t", "track", "time_trial", "venom", "feisar", 1);
    clock.stamp(&mut header);
    let times = header.check_times(ticks);
    (header, times)
}

#[test]
fn a_pause_is_stopped_time_and_the_end_is_the_last_tick() {
    let mut clock = RecordingClock::default();
    let paused_at = run(&mut clock, START, 0..600, 17);
    // Ten minutes under the pause menu, then on.
    let finished = run(&mut clock, paused_at + 600_000, 600..1_200, 17);
    // A long look at the results table: frames with no new tick.
    clock.observe(finished + 90_000, 1_200, 60);

    let (header, times) = stamped(&clock, 1_200);
    assert_eq!(times, Times::Agrees, "{header:?}");
    assert_eq!(header.started_unix_ms, Some(START + 1));
    assert_eq!(header.ended_unix_ms, Some(finished));
    assert!(
        header.stopped_ms.abs_diff(600_000) < 100,
        "{}",
        header.stopped_ms
    );
}

#[test]
fn a_slow_machine_that_drops_ticks_still_agrees() {
    let mut clock = RecordingClock::default();
    // Five frames a second: eight ticks a frame, the rest of the 200 ms dropped.
    for frame in 1..=200 {
        clock.observe(START + frame * 200, frame * 8, 60);
    }
    let (header, times) = stamped(&clock, 1_600);
    assert_eq!(times, Times::Agrees, "{header:?}");
    assert!(header.stopped_ms > 10_000, "{}", header.stopped_ms);
}

#[test]
fn ticks_arriving_in_bursts_still_agree() {
    let mut clock = RecordingClock::default();
    for burst in 1..=60 {
        clock.observe(START + burst * 1_000, burst * 60, 60);
        clock.observe(START + burst * 1_000 + 1, burst * 60, 60);
    }
    let (header, times) = stamped(&clock, 3_600);
    assert_eq!(times, Times::Agrees, "{header:?}");
}

#[test]
fn a_clock_that_saw_no_tick_stamps_nothing() {
    let mut clock = RecordingClock::default();
    clock.observe(START, 0, 60);
    let (header, times) = stamped(&clock, 600);
    assert_eq!(header.started_unix_ms, None);
    assert_eq!(times, Times::Absent);
}
