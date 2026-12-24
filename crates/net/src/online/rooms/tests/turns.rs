use super::*;
use crate::online::rooms::UNLOADED_WAIT_MS;

const UNLOADED: &str = "timed out after 60s waiting for ann, bob";

fn address(last: u8) -> std::net::IpAddr {
    std::net::IpAddr::from([192, 0, 2, last])
}

/// A ready room of two people who live at `at`, its owner pressing START.
fn starts(rooms: &mut Rooms, owner: ClientId, at: u8) -> u32 {
    for id in [owner, owner + 1] {
        person(rooms, id, &format!("p{id}"), &[PULSE]);
        rooms.lives_at(id, address(at));
    }
    let room = ready_room(rooms, owner, owner + 1, PULSE);
    rooms.handle(owner, Message::Start);
    room
}

/// The rooms whose races were brought up by `now`.
fn launched(rooms: &mut Rooms, now: u64) -> Vec<u32> {
    // One tick hands the slot out, a countdown later one brings the race up.
    rooms.tick(now);
    rooms.tick(now + 1_000);
    std::iter::from_fn(|| rooms.take_launch())
        .map(|launch| launch.room)
        .collect()
}

#[test]
fn an_address_whose_race_nobody_loaded_waits_behind_the_others() {
    let mut rooms = lobby();
    let first = starts(&mut rooms, 1, 1);
    let again = starts(&mut rooms, 3, 1);
    let third = starts(&mut rooms, 5, 1);
    assert_eq!(launched(&mut rooms, 0), [first]);
    rooms.take_outbox();
    let honest = starts(&mut rooms, 7, 2);
    // It is told its real place, ahead of the two that pressed START before it.
    assert_eq!(
        snapshot(last(&mut rooms, 7)).phase,
        Phase::Queued { position: 1 }
    );
    rooms.race_over(first, UNLOADED, Board::default());
    assert_eq!(launched(&mut rooms, 60_000), [honest], "after one timeout");
    // Nobody else waits now: it is not refused.
    rooms.race_over(honest, "the race ended", Board::default());
    assert_eq!(launched(&mut rooms, 70_000), [again]);
    rooms.race_over(again, UNLOADED, Board::default());
    assert_eq!(launched(&mut rooms, 80_000), [third]);
}

#[test]
fn the_wait_runs_out_and_a_race_that_ran_costs_nothing() {
    for (reason, waits_at, first_again) in [
        (UNLOADED, 60_000, false),
        (UNLOADED, 60_000 + UNLOADED_WAIT_MS, true),
        ("the race ended", 60_000, true),
    ] {
        let mut rooms = lobby();
        let first = starts(&mut rooms, 1, 1);
        assert_eq!(launched(&mut rooms, 0), [first]);
        rooms.race_over(first, reason, Board::default());
        let again = starts(&mut rooms, 3, 1);
        let other = starts(&mut rooms, 5, 2);
        let next = if first_again { again } else { other };
        assert_eq!(
            launched(&mut rooms, waits_at),
            [next],
            "{reason} {waits_at}"
        );
    }
}

#[test]
fn an_address_with_a_race_up_waits_behind_the_others_for_a_second_slot() {
    let mut rooms = Rooms::new(Config {
        titles: vec![edition(PULSE)],
        countdown_ms: 1_000,
        race_slots: 2,
        ..Config::default()
    });
    let first = starts(&mut rooms, 1, 1);
    assert_eq!(launched(&mut rooms, 0), [first]);
    let _again = starts(&mut rooms, 3, 1);
    let other = starts(&mut rooms, 5, 2);
    assert_eq!(launched(&mut rooms, 2_000), [other]);
}

#[test]
fn two_rooms_of_one_address_both_race_when_nobody_else_waits() {
    let mut rooms = Rooms::new(Config {
        titles: vec![edition(PULSE)],
        countdown_ms: 1_000,
        race_slots: 2,
        ..Config::default()
    });
    let first = starts(&mut rooms, 1, 1);
    assert_eq!(launched(&mut rooms, 0), [first]);
    // In the back row, its first race still up, and the second slot is its at once.
    let second = starts(&mut rooms, 3, 1);
    assert_eq!(launched(&mut rooms, 2_000), [second]);
}

#[test]
fn a_room_is_counted_as_whoever_owned_it_when_it_joined_the_line() {
    let mut rooms = lobby();
    let first = starts(&mut rooms, 1, 1);
    assert_eq!(launched(&mut rooms, 0), [first]);
    // Three people, so the room stays in line when its owner leaves.
    for (id, at) in [(3, 1), (4, 2), (5, 2)] {
        person(&mut rooms, id, &format!("p{id}"), &[PULSE]);
        rooms.lives_at(id, address(at));
    }
    let handed_on = ready_room(&mut rooms, 3, 4, PULSE);
    rooms.handle(5, Message::JoinRoom { room: handed_on });
    rooms.handle(
        5,
        Message::Ready {
            livery: String::new(),
            team: "Feisar".into(),
            ready: true,
            assist: 0,
        },
    );
    rooms.handle(3, Message::Start);
    rooms.handle(3, Message::Leave);
    let other = starts(&mut rooms, 7, 3);
    rooms.race_over(first, UNLOADED, Board::default());
    assert_eq!(launched(&mut rooms, 60_000), [other]);
}
