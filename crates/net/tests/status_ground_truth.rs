//! The real `oag-server lobby --status-out`, read by the real `oag-server status`, through a
//! lobby's life: idle, a room, a race, closing, stopped, and killed (stale). Linux only:
//! built on `drain_ground_truth`'s harness.

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use oag_net::online::status::{State, Status};
use oag_net::online::visits::Visits;

use crate::drain_ground_truth::Lobby;

/// How long the lobby of these tests leaves its file alone at most, in milliseconds.
const EVERY_MS: &str = "1500";

fn read(file: &Path) -> Option<Status> {
    Status::from_json(&std::fs::read_to_string(file).ok()?).ok()
}

/// Pumps the lobby's people until the file says `wanted`.
fn until(lobby: &mut Lobby, file: &Path, what: &str, wanted: impl Fn(&Status) -> bool) -> Status {
    let started = Instant::now();
    loop {
        for person in &mut lobby.people {
            let _ = person.poll();
        }
        if let Some(status) = read(file).filter(|s| wanted(s)) {
            return status;
        }
        assert!(
            started.elapsed() < Duration::from_secs(120),
            "the file never said {what}: {:?}\n{}",
            read(file),
            lobby.log()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The real `oag-server status`'s exit code.
fn exit_code(file: &Path) -> Option<i32> {
    Command::new(env!("CARGO_BIN_EXE_oag-server"))
        .arg("status")
        .arg(file)
        .output()
        .expect("runs")
        .status
        .code()
}

#[test]
#[ignore = "needs a disc image"]
fn the_status_file_follows_a_real_lobby_from_idle_to_stopped() {
    let dir = oag_testdata::scratch::dir("net-status-life");
    let file = dir.path().join("status.json");
    let out = file.display().to_string();
    let visits = dir.path().join("state/visits.json");
    let kept = visits.display().to_string();
    let Some(mut lobby) = Lobby::start(
        "status-life",
        &[
            "--status-out",
            &out,
            "--status-every",
            EVERY_MS,
            "--visits-file",
            &kept,
        ],
    ) else {
        return;
    };
    let idle = until(&mut lobby, &file, "idle", |s| s.state == State::Running);
    assert_eq!((idle.people, idle.rooms, idle.races), (0, 0, 0));
    assert_eq!(exit_code(&file), Some(0));

    let handoffs = lobby.race_up();
    assert_eq!(handoffs.len(), 2);
    let racing = until(&mut lobby, &file, "the race", |s| s.races == 1);
    assert_eq!((racing.people, racing.rooms), (2, 1));
    assert_eq!(racing.slots[0].title.as_deref(), Some("Wipeout Pulse"));

    lobby.signal("TERM");
    until(&mut lobby, &file, "closing", |s| s.state == State::Closing);
    assert_eq!(exit_code(&file), Some(0));
    lobby.signal("TERM");
    assert_eq!(lobby.exit(Duration::from_secs(30)), Some(1));
    let stopped = read(&file).expect("the last write");
    assert_eq!(stopped.state, State::Stopped);
    assert_eq!((stopped.people, stopped.races), (0, 0));
    assert!(!stopped.slots[0].racing);
    assert_eq!(exit_code(&file), Some(1));

    let counted = Visits::open(visits);
    let [day] = counted.days() else {
        panic!(
            "one day, unless the run crossed midnight: {:?}",
            counted.days()
        );
    };
    assert_eq!((day.connections, day.peak_people), (2, 2));
    assert_eq!((day.rooms_opened, day.races_started), (1, 1));
    assert_eq!(
        (day.races_finished, day.races_cut_by_stop, day.racers),
        (0, 1, 2),
        "cut before it ended"
    );
    assert_eq!(day.races_by_title.get("wipeout-pulse"), Some(&1));
    assert!(lobby.log().contains("lobby: stopping, so far on day "));
}

#[test]
#[ignore = "needs a disc image"]
fn a_killed_lobbys_file_goes_stale_and_a_file_that_cannot_be_written_is_warned_about_once() {
    let dir = oag_testdata::scratch::dir("net-status-killed");
    let file = dir.path().join("status.json");
    let out = file.display().to_string();
    let Some(mut lobby) = Lobby::start(
        "status-killed",
        &["--status-out", &out, "--status-every", EVERY_MS],
    ) else {
        return;
    };
    until(&mut lobby, &file, "idle", |_| true);
    lobby.signal("KILL");
    lobby.exit(Duration::from_secs(10));
    // Past three intervals.
    std::thread::sleep(Duration::from_millis(5_000));
    assert_eq!(read(&file).map(|s| s.state), Some(State::Running));
    assert_eq!(exit_code(&file), Some(1), "stale");

    let nowhere = dir.path().join("no-such-directory/status.json");
    let out = nowhere.display().to_string();
    let Some(mut lobby) = Lobby::start(
        "status-unwritable",
        &["--status-out", &out, "--status-every", EVERY_MS],
    ) else {
        return;
    };
    lobby.wait_for_log("cannot be written");
    // Two more writes fail meanwhile.
    std::thread::sleep(Duration::from_millis(3_500));
    let who = lobby.join("Ada");
    lobby.pump("a welcome from a lobby that cannot write", |p| {
        p[who].welcomed()
    });
    assert_eq!(lobby.log().matches("cannot be written").count(), 1);
}
