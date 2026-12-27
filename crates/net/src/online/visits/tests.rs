use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use super::*;

/// 2026-10-25T00:00:00Z, in seconds since the epoch.
const MIDNIGHT: u64 = 1_792_886_400;

fn at(seconds: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(MIDNIGHT.saturating_add_signed(seconds))
}

/// A clock a test sets.
#[derive(Clone)]
struct Hand(Arc<Mutex<SystemTime>>);

impl Hand {
    fn at(seconds: i64) -> Self {
        Self(Arc::new(Mutex::new(at(seconds))))
    }

    fn set(&self, seconds: i64) {
        *self.0.lock().expect("clock") = at(seconds);
    }

    fn open(&self, path: &Path) -> Visits {
        let hand = self.clone();
        Visits::open(path.to_path_buf())
            .with_clock(Box::new(move || *hand.0.lock().expect("clock")))
    }
}

fn played() -> Played {
    Played {
        title: "wipeout-pulse",
        mode: "single_race",
    }
}

fn file(path: &Path) -> Vec<Day> {
    read(&std::fs::read(path).expect("a file"))
        .expect("reads")
        .0
}

#[test]
fn a_day_turns_over_at_utc_midnight_and_a_restart_keeps_both() {
    let dir = oag_testdata::scratch::dir("net-visits-midnight");
    let path = dir.path().join("state/oag").join(FILE_NAME);
    let clock = Hand::at(-1);
    let mut visits = clock.open(&path);
    visits.poll(0);
    visits.connection(1);
    visits.connection(2);
    visits.rooms(2, 1);
    let first_race = visits.race_started(played(), 2, true);
    let second_race = visits.race_started(played(), 3, false);
    clock.set(0);
    visits.poll(1);
    visits.race_ended(first_race, End::Finished);
    let third = visits.race_started(played(), 1, false);
    visits.race_ended(third, End::Crashed);
    visits.stop();

    let [first, second] = &file(&path)[..] else {
        panic!("two days: {:?}", file(&path));
    };
    assert_eq!(
        *first,
        Day {
            day: "2026-10-24".into(),
            connections: 2,
            peak_people: 2,
            rooms_opened: 2,
            rooms_closed_without_race: 1,
            races_started: 2,
            peak_races: 2,
            player_hosted_races: 1,
            racers: 5,
            races_by_title: [("wipeout-pulse".to_string(), 2)].into(),
            races_by_mode: [("single_race".to_string(), 2)].into(),
            ..Day::default()
        }
    );
    // An end counts on the day it happens, and whoever is still connected or racing counts to
    // the new day's peaks. The race still under way at the stop is cut.
    assert_eq!(
        *second,
        Day {
            day: "2026-10-25".into(),
            peak_people: 1,
            peak_races: 2,
            races_started: 1,
            races_finished: 1,
            races_crashed: 1,
            races_cut_by_stop: 1,
            racers: 1,
            race_seconds: 1,
            races_by_title: [("wipeout-pulse".to_string(), 1)].into(),
            races_by_mode: [("single_race".to_string(), 1)].into(),
            ..Day::default()
        }
    );
    let sum = |field: fn(&Day) -> u64| field(first) + field(second);
    assert_eq!(
        sum(|d| d.races_started),
        sum(|d| d.races_finished)
            + sum(|d| d.races_aborted)
            + sum(|d| d.races_crashed)
            + sum(|d| d.races_cut_by_stop)
    );
    drop(second_race);

    clock.set(3600);
    let mut again = clock.open(&path);
    again.poll(0);
    again.connection(1);
    again.stop();
    assert_eq!(file(&path)[1].connections, 1);
    assert_eq!(file(&path)[1].races_finished, 1);
    assert_eq!(file(&path)[1].races_cut_by_stop, 1, "not again");
    assert_eq!(file(&path).len(), 2);

    clock.set(3 * 86_400);
    let mut later = clock.open(&path);
    later.poll(0);
    later.stop();
    let days: Vec<String> = file(&path).into_iter().map(|d| d.day).collect();
    assert_eq!(days, ["2026-10-24", "2026-10-25", "2026-10-28"]);
}

#[test]
fn a_changed_file_is_written_at_most_every_five_seconds() {
    let dir = oag_testdata::scratch::dir("net-visits-throttle");
    let path = dir.path().join(FILE_NAME);
    let clock = Hand::at(10);
    let mut visits = clock.open(&path);
    visits.poll(0);
    assert_eq!(file(&path)[0].connections, 0);
    visits.connection(1);
    clock.set(14);
    visits.poll(1);
    assert_eq!(file(&path)[0].connections, 0, "too soon");
    clock.set(15);
    visits.poll(1);
    assert_eq!(file(&path)[0].connections, 1);
}

#[test]
fn a_clock_gone_backwards_counts_into_that_day_and_keeps_the_later_one() {
    let dir = oag_testdata::scratch::dir("net-visits-backwards");
    let clock = Hand::at(10);
    let mut visits = clock.open(&dir.path().join(FILE_NAME));
    visits.poll(0);
    visits.connection(1);
    clock.set(-10);
    visits.poll(1);
    visits.connection(2);
    let counts: Vec<(&str, u64)> = visits
        .days()
        .iter()
        .map(|d| (d.day.as_str(), d.connections))
        .collect();
    assert_eq!(counts, [("2026-10-24", 1), ("2026-10-25", 1)]);
}

#[test]
fn the_file_keeps_a_month_and_never_drops_the_day_counted_into() {
    let dir = oag_testdata::scratch::dir("net-visits-month");
    let path = dir.path().join(FILE_NAME);
    let clock = Hand::at(0);
    let mut visits = clock.open(&path);
    for day in 0..40 {
        clock.set(day * 86_400);
        visits.poll(0);
    }
    assert_eq!(visits.days().len(), KEEP);
    assert_eq!(visits.days()[0].day, "2026-11-03");
    // Older than every day kept: it takes the oldest one's place.
    clock.set(-86_400);
    visits.poll(0);
    visits.connection(1);
    assert_eq!(visits.days().len(), KEEP);
    assert_eq!(visits.today().map(|d| d.day.as_str()), Some("2026-10-24"));
    assert_eq!(visits.today().map(|d| d.connections), Some(1));
}

#[test]
fn a_file_that_does_not_read_is_kept_aside_and_counting_starts_afresh() {
    for text in ["half a", "{\"format\": 99, \"days\": []}", ""] {
        let dir = oag_testdata::scratch::dir("net-visits-damaged");
        let path = dir.path().join(FILE_NAME);
        std::fs::write(&path, text).expect("writes");
        let mut visits = Hand::at(0).open(&path);
        visits.poll(0);
        visits.connection(1);
        visits.stop();
        assert_eq!(file(&path)[0].connections, 1, "{text:?}");
        let aside = dir.path().join(format!("{FILE_NAME}.damaged"));
        assert_eq!(std::fs::read_to_string(aside).expect("kept"), text);
    }
}

#[test]
fn a_file_that_cannot_be_written_does_not_stop_the_counting() {
    let dir = oag_testdata::scratch::dir("net-visits-unwritable");
    let blocked = dir.path().join("state");
    let path = blocked.join(FILE_NAME);
    let clock = Hand::at(0);
    let mut visits = clock.open(&path);
    std::fs::write(&blocked, "a file where the folder goes").expect("writes");
    visits.poll(0);
    visits.connection(1);
    clock.set(60);
    visits.poll(1);
    assert_eq!(visits.today().map(|d| d.connections), Some(1));

    // Room again: the next due write has everything counted meanwhile.
    std::fs::remove_file(&blocked).expect("removes");
    clock.set(120);
    visits.poll(1);
    assert_eq!(file(&path)[0].connections, 1);
}

#[test]
fn a_write_cut_short_leaves_the_old_counts() {
    let dir = oag_testdata::scratch::dir("net-visits-full");
    let path = dir.path().join(FILE_NAME);
    let clock = Hand::at(0);
    let mut visits = clock.open(&path);
    visits.poll(0);
    visits.connection(1);
    visits.stop();
    visits.connection(2);
    // What a full disk does to a write.
    oag_io::cut_the_next_write_after(4);
    visits.stop();
    assert_eq!(file(&path)[0].connections, 1);
    visits.stop();
    assert_eq!(file(&path)[0].connections, 2);
}

#[test]
fn the_default_file_sits_beside_the_logs_directory() {
    let env = Env {
        xdg_state_home: Some("/state".into()),
        home: Some("/home/a".into()),
        local_app_data: Some("/local".into()),
    };
    let at = |os| default_file(os, &env);
    assert_eq!(at(Os::Linux), Some("/state/oag/lobby-visits.json".into()));
    assert_eq!(at(Os::Windows), Some("/local/oag/lobby-visits.json".into()));
    assert_eq!(
        at(Os::MacOs),
        Some("/home/a/Library/Logs/oag/lobby-visits.json".into())
    );
}

#[test]
fn a_race_a_killed_lobby_left_under_way_is_cut_at_the_next_start() {
    let dir = oag_testdata::scratch::dir("net-visits-killed");
    let path = dir.path().join(FILE_NAME);
    let clock = Hand::at(0);
    let mut killed = clock.open(&path);
    killed.poll(0);
    let ended = killed.race_started(played(), 2, false);
    killed.race_ended(ended, End::Finished);
    let _race = killed.race_started(played(), 2, false);
    clock.set(10);
    killed.poll(2);
    drop(killed);
    assert_eq!(
        file(&path)[0].races_cut_by_stop,
        0,
        "still counted as under way"
    );

    for _ in 0..2 {
        let mut next = clock.open(&path);
        next.poll(0);
        next.stop();
        let day = &file(&path)[0];
        assert_eq!((day.races_cut_by_stop, day.races_crashed), (1, 0));
        assert_eq!(
            day.races_started,
            day.races_finished + day.races_aborted + day.races_crashed + day.races_cut_by_stop
        );
    }
}

#[test]
fn the_queue_is_at_its_longest_and_the_longest_wait_is_from_when_a_room_joined_it() {
    let dir = oag_testdata::scratch::dir("net-visits-queue");
    let clock = Hand::at(0);
    let mut visits = clock.open(&dir.path().join(FILE_NAME));
    visits.poll(0);
    visits.queue([1].into_iter());
    clock.set(60);
    visits.queue([1, 2].into_iter());
    clock.set(90);
    visits.queue([2].into_iter());
    clock.set(100);
    visits.queue(std::iter::empty());
    visits.queue([1].into_iter());
    let day = visits.today().expect("a day");
    assert_eq!((day.peak_queue, day.longest_wait_s), (2, 60));
}

#[test]
fn a_title_or_mode_this_build_does_not_know_is_counted_as_other() {
    for title in oag_source::title::ALL {
        assert_eq!(title_id(title.name), title.slug(), "{}", title.name);
    }
    let known = Played::named("Wipeout Pure", "tournament");
    assert_eq!((known.title, known.mode), ("wipeout-pure", "tournament"));
    let unknown = Played::named("Zebediah's room", "Quillon's mode");
    assert_eq!((unknown.title, unknown.mode), (OTHER, OTHER));
}

#[test]
fn a_file_without_the_later_fields_reads_them_as_zero() {
    let days = read(b"{\"format\":1,\"days\":[{\"day\":\"2026-10-25\",\"connections\":4}]}")
        .expect("reads");
    assert_eq!(
        days,
        (
            vec![Day {
                day: "2026-10-25".into(),
                connections: 4,
                ..Day::default()
            }],
            0
        )
    );
}
