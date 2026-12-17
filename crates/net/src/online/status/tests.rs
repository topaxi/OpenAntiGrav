use super::*;

fn status(written: SystemTime) -> Status {
    Status {
        format: FORMAT,
        state: State::Running,
        version: "0.1 (abc)".into(),
        written: oag_log::stamp::format(written),
        every_seconds: 5.0,
        uptime_seconds: 61,
        people: 2,
        rooms: 1,
        races: 1,
        player_hosted_races: 0,
        slots: vec![Slot {
            slot: 0,
            racing: true,
            title: Some("Wipeout Test".into()),
            for_seconds: Some(12),
        }],
        certificate_ends: Some("2027-01-02T00:00:00.000Z".into()),
    }
}

#[test]
fn the_file_reads_back_and_another_format_is_refused() {
    let written = status(SystemTime::now());
    assert_eq!(Status::from_json(&written.to_json()), Ok(written.clone()));
    let other = written.to_json().replace("\"format\": 1", "\"format\": 2");
    let why = Status::from_json(&other).expect_err("another format");
    assert!(why.contains("format 2"), "{why}");
    assert!(Status::from_json("{").is_err());
    assert!(Status::from_json("").is_err());
}

#[test]
fn a_file_three_intervals_old_is_stale_and_a_stopped_one_never_is() {
    let now = SystemTime::now();
    let mut old = status(now - Duration::from_secs(14));
    assert!(!old.stale(now), "two missed writes");
    old = status(now - Duration::from_secs(16));
    assert!(old.stale(now));
    old.state = State::Stopped;
    assert!(!old.stale(now));
    let mut broken = status(now);
    broken.written = "yesterday".into();
    assert!(broken.stale(now));
}

#[test]
fn time_passing_is_no_change_and_a_person_arriving_is_one() {
    let first = status(SystemTime::now());
    let mut later = first.clone();
    later.uptime_seconds += 5;
    later.written = "2027-01-01T00:00:00.000Z".into();
    later.slots[0].for_seconds = Some(17);
    assert!(!later.changed_from(&first));
    later.people += 1;
    assert!(later.changed_from(&first));
}
