use super::*;

/// A header for a 60 s recording at 60 Hz that ran `ran_ms` with `stopped_ms` of it stopped.
fn header(start: Option<u64>, end: Option<u64>, stopped_ms: u64) -> Header {
    let mut header = Header::new("t", "track", "time_trial", "venom", "feisar", 1);
    header.started_unix_ms = start;
    header.ended_unix_ms = end;
    header.stopped_ms = stopped_ms;
    header
}

const START: u64 = 1_800_000_000_000;
const TICKS: u64 = 3_600;

fn check(end_after_ms: u64, stopped_ms: u64) -> Times {
    header(Some(START), Some(START + end_after_ms), stopped_ms).check_times(TICKS)
}

#[test]
fn a_header_with_neither_time_carries_none() {
    assert_eq!(header(None, None, 0).check_times(TICKS), Times::Absent);
}

#[test]
fn a_span_near_the_length_agrees_and_stopped_time_comes_off_it() {
    assert_eq!(check(60_000, 0), Times::Agrees);
    assert_eq!(check(62_600, 0), Times::Agrees);
    assert_eq!(check(57_400, 0), Times::Agrees);
    assert_eq!(check(660_000, 600_000), Times::Agrees);
}

#[test]
fn a_span_far_from_the_length_disagrees_either_way() {
    let fault = |ran_ms| {
        Times::Disagrees(Fault::Length {
            ran_ms,
            length_ms: 60_000,
        })
    };
    assert_eq!(check(62_601, 0), fault(62_601));
    assert_eq!(check(57_399, 0), fault(57_399));
    assert_eq!(check(660_000, 0), fault(660_000));
}

#[test]
fn an_end_before_the_start_and_a_lone_time_disagree() {
    assert_eq!(
        header(Some(START), Some(START - 1), 0).check_times(TICKS),
        Times::Disagrees(Fault::EndsBeforeStart)
    );
    for lone in [(Some(START), None), (None, Some(START))] {
        assert_eq!(
            header(lone.0, lone.1, 0).check_times(TICKS),
            Times::Disagrees(Fault::OneMissing)
        );
    }
}
