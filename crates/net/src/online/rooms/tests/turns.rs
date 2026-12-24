use super::*;
use crate::online::rooms::AFTER_RACE_WAIT_MS;
use crate::wire::board::BoardRow;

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
fn an_address_that_just_raced_waits_behind_the_others() {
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
fn any_ended_race_costs_a_wait_that_runs_out() {
    for (reason, waits_at, first_again) in [
        (UNLOADED, 60_000, false),
        (UNLOADED, 60_000 + AFTER_RACE_WAIT_MS, true),
        ("the race ended", 60_000, false),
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

#[test]
fn a_countdown_called_off_costs_nothing() {
    let mut rooms = lobby();
    let first = starts(&mut rooms, 1, 1);
    rooms.tick(0);
    let ready = |ready| Message::Ready {
        livery: String::new(),
        team: "Feisar".into(),
        ready,
        assist: 0,
    };
    // Below two ready people the start is called off and the slot is free again.
    rooms.handle(2, Message::Leave);
    rooms.handle(1, ready(false));
    let again = starts(&mut rooms, 3, 1);
    let _other = starts(&mut rooms, 5, 2);
    assert_eq!(launched(&mut rooms, 500), [again], "not {first}'s penalty");
}

#[test]
fn a_tournaments_next_leg_keeps_its_turn() {
    let hd = oag_source::title::ALL
        .into_iter()
        .find(|title| title.network_tournament)
        .expect("a title with a network Tournament")
        .name;
    let mut rooms = Rooms::new(Config {
        titles: vec![edition(PULSE), edition(hd)],
        countdown_ms: 1_000,
        kin: oag_source::title::ALL.to_vec(),
        ..Config::default()
    });
    for id in [1, 2] {
        person(&mut rooms, id, &format!("p{id}"), &[hd]);
        rooms.lives_at(id, address(1));
    }
    let mut tournament = settings(hd);
    tournament.mode = "tournament".into();
    tournament.legs = vec!["02_Track".into()];
    rooms.handle(1, Message::CreateRoom(tournament));
    let series = snapshot(last(&mut rooms, 1)).id;
    rooms.handle(2, Message::JoinRoom { room: series });
    let ready = |rooms: &mut Rooms| {
        for (id, team) in [(1, "Feisar"), (2, "Qirex")] {
            rooms.handle(
                id,
                Message::Ready {
                    livery: String::new(),
                    team: team.into(),
                    ready: true,
                    assist: 0,
                },
            );
        }
    };
    ready(&mut rooms);
    rooms.handle(1, Message::Start);
    assert_eq!(launched(&mut rooms, 0), [series]);
    let board = Board {
        rows: (0..2)
            .map(|slot| BoardRow {
                place: slot + 1,
                slot,
                name: format!("p{}", slot + 1),
                laps: 1,
                finish_ticks: Some(1000 + u32::from(slot)),
                best_lap_ticks: Some(1000),
                eliminations: 0,
                leg_points: 0,
                total_points: 0,
            })
            .collect(),
    };
    rooms.race_over(series, "every person has finished", board);
    // Somebody else holds the slot while the next leg comes due and takes its place in line.
    let holder = starts(&mut rooms, 3, 3);
    assert_eq!(launched(&mut rooms, 2_000), [holder]);
    rooms.tick(100_000);
    let later = starts(&mut rooms, 5, 2);
    rooms.race_over(holder, "the race ended", Board::default());
    assert_eq!(launched(&mut rooms, 101_000), [series], "not {later}");
}

#[test]
fn a_race_the_server_could_not_start_costs_nothing() {
    let mut rooms = lobby();
    let first = starts(&mut rooms, 1, 1);
    assert_eq!(launched(&mut rooms, 0), [first]);
    rooms.launch_failed(first);
    let again = starts(&mut rooms, 3, 1);
    let _other = starts(&mut rooms, 5, 2);
    assert_eq!(launched(&mut rooms, 60_000), [again]);
}

#[test]
fn a_tournaments_first_leg_tried_again_is_the_same_leg() {
    let hd = oag_source::title::ALL
        .into_iter()
        .find(|title| title.network_tournament)
        .expect("a title with a network Tournament")
        .name;
    let mut rooms = Rooms::new(Config {
        titles: vec![edition(hd)],
        countdown_ms: 1_000,
        kin: oag_source::title::ALL.to_vec(),
        ..Config::default()
    });
    for id in [1, 2] {
        person(&mut rooms, id, &format!("p{id}"), &[hd]);
    }
    let mut tournament = settings(hd);
    tournament.mode = "tournament".into();
    tournament.legs = vec!["02_Track".into()];
    rooms.handle(1, Message::CreateRoom(tournament));
    let room = snapshot(last(&mut rooms, 1)).id;
    rooms.handle(2, Message::JoinRoom { room });
    for (id, team) in [(1, "Feisar"), (2, "Qirex")] {
        rooms.handle(
            id,
            Message::Ready {
                livery: String::new(),
                team: team.into(),
                ready: true,
                assist: 1,
            },
        );
    }
    rooms.handle(1, Message::Start);
    rooms.tick(0);
    rooms.tick(1_000);
    let first = rooms.take_launch().expect("the countdown ran out");
    assert!(rooms.start_again(room));
    rooms.tick(3_000);
    let again = rooms.take_launch().expect("tried again");
    assert_eq!(again, first);
}
