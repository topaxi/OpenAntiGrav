//! Several server races at once: one slot each, the queue only when every slot is taken.

use super::*;

/// A lobby with `slots` race slots and four ready rooms, `a` to `d`, owned by 1, 3, 5 and 7.
fn pooled(slots: u8) -> (Rooms, [u32; 4]) {
    let mut rooms = Rooms::new(Config {
        titles: vec![edition(PULSE)],
        countdown_ms: 1_000,
        race_slots: slots,
        ..Config::default()
    });
    for id in 1..=8 {
        person(&mut rooms, id, &format!("p{id}"), &[PULSE]);
    }
    let ids = [1, 3, 5, 7].map(|owner| ready_room(&mut rooms, owner, owner + 1, PULSE));
    (rooms, ids)
}

fn phase(rooms: &mut Rooms, owner: ClientId) -> Phase {
    let room = rooms.room_of(owner).expect("in a room");
    let index = rooms.room_index(room).expect("the room");
    rooms.snapshot(index).phase
}

fn start(rooms: &mut Rooms, owners: &[ClientId]) {
    for &owner in owners {
        rooms.handle(owner, Message::Start);
    }
    rooms.take_outbox();
}

/// Every launch due after the countdown that starts at `now`.
fn launches(rooms: &mut Rooms, now: u64) -> Vec<(u32, Option<u8>)> {
    rooms.tick(now);
    rooms.tick(now + 1_000);
    std::iter::from_fn(|| rooms.take_launch())
        .map(|l| (l.room, l.slot))
        .collect()
}

fn queued(position: u16) -> Phase {
    Phase::Queued { position }
}

#[test]
fn two_rooms_race_at_once_each_on_its_own_slot_and_the_rest_wait_in_order() {
    let (mut rooms, [a, b, _, _]) = pooled(2);
    start(&mut rooms, &[1, 3, 5, 7]);
    assert_eq!(launches(&mut rooms, 0), [(a, Some(0)), (b, Some(1))]);
    assert_eq!(phase(&mut rooms, 1), Phase::Racing);
    assert_eq!(phase(&mut rooms, 3), Phase::Racing);
    assert_eq!(phase(&mut rooms, 5), queued(1));
    assert_eq!(phase(&mut rooms, 7), queued(2));
}

#[test]
fn a_finished_race_hands_its_slot_to_the_first_in_line() {
    let (mut rooms, [_, b, c, _]) = pooled(2);
    start(&mut rooms, &[1, 3, 5, 7]);
    launches(&mut rooms, 0);
    rooms.race_over(b, "every person has finished", Board::default());
    rooms.take_outbox();
    assert_eq!(launches(&mut rooms, 5_000), [(c, Some(1))]);
    assert_eq!(phase(&mut rooms, 1), Phase::Racing, "a is untouched");
    assert_eq!(phase(&mut rooms, 7), queued(1));
}

#[test]
fn a_race_that_crashes_frees_its_slot() {
    let (mut rooms, [a, _, c, _]) = pooled(2);
    start(&mut rooms, &[1, 3, 5]);
    launches(&mut rooms, 0);
    rooms.launch_failed(a);
    rooms.take_outbox();
    assert_eq!(launches(&mut rooms, 5_000), [(c, Some(0))]);
}

#[test]
fn everybody_leaving_frees_a_counting_down_slot_at_once_and_a_racing_one_when_its_race_ends() {
    let (mut rooms, [a, _, c, d]) = pooled(2);
    start(&mut rooms, &[1, 3, 5, 7]);
    launches(&mut rooms, 0);
    // Everybody leaves the racing room a: its race still runs, so its slot stays held.
    rooms.disconnect(1);
    rooms.disconnect(2);
    assert_eq!(launches(&mut rooms, 3_000), []);
    rooms.race_over(a, "the race ended", Board::default());
    assert_eq!(launches(&mut rooms, 5_000), [(c, Some(0))]);
    // c ends, d counts down, and everybody leaves it before the count is out.
    rooms.race_over(c, "the race ended", Board::default());
    rooms.tick(8_000);
    assert!(matches!(phase(&mut rooms, 7), Phase::Countdown { .. }));
    person(&mut rooms, 9, "e1", &[PULSE]);
    person(&mut rooms, 10, "e2", &[PULSE]);
    let e = ready_room(&mut rooms, 9, 10, PULSE);
    start(&mut rooms, &[9]);
    rooms.disconnect(7);
    rooms.disconnect(8);
    assert!(!rooms.exists(d));
    assert_eq!(launches(&mut rooms, 9_000), [(e, Some(0))]);
}

#[test]
fn a_room_asks_for_a_rematch_while_the_other_races_run() {
    let (mut rooms, [a, _, _, _]) = pooled(2);
    start(&mut rooms, &[1, 3]);
    launches(&mut rooms, 0);
    rooms.handle(1, Message::Rematch);
    rooms.handle(2, Message::Rematch);
    rooms.race_over(a, "every person has finished", Board::default());
    rooms.take_outbox();
    assert_eq!(
        launches(&mut rooms, 5_000),
        [(a, Some(0))],
        "the rematch takes the slot its race freed while b still races"
    );
    assert_eq!(phase(&mut rooms, 3), Phase::Racing);
}

#[test]
fn a_player_hosted_room_takes_no_slot() {
    let (mut rooms, [a, b, _, _]) = pooled(2);
    person(&mut rooms, 9, "host", &[PULSE]);
    person(&mut rooms, 10, "guest", &[PULSE]);
    rooms.create_hosted(9, settings(PULSE));
    let hosted = rooms.room_of(9).expect("hosting");
    rooms.handle(10, Message::JoinRoom { room: hosted });
    for who in [9, 10] {
        rooms.handle(
            who,
            Message::Ready {
                livery: String::new(),
                team: "Feisar".into(),
                ready: true,
                assist: 0,
            },
        );
    }
    start(&mut rooms, &[9, 1, 3]);
    let mut due = launches(&mut rooms, 0);
    due.sort_unstable();
    assert_eq!(due, [(a, Some(0)), (b, Some(1)), (hosted, None)]);
}

/// The server has no image of the title, so nothing at its door told the two builds apart.
#[test]
fn a_player_hosted_room_of_another_build_is_listed_and_not_joinable() {
    let mut rooms = lobby();
    let build = |build: &str| {
        vec![Edition {
            build: build.into(),
            ..edition("Wipeout Pure")
        }]
    };
    rooms.connect(1, "host", build("0.1 (abc)")).expect("name");
    rooms.connect(2, "same", build("0.1 (abc)")).expect("name");
    rooms.connect(3, "newer", build("0.2 (def)")).expect("name");
    rooms.create_hosted(1, settings("Wipeout Pure"));
    let room = rooms.room_of(1).expect("hosting");
    assert!(rooms.list(2)[0].joinable);
    let seen = rooms.list(3);
    assert_eq!(seen.len(), 1);
    assert!(!seen[0].joinable);
    rooms.handle(3, Message::JoinRoom { room });
    assert_eq!(refusal(last(&mut rooms, 3)), Refusal::Version);
}

#[test]
fn one_slot_races_one_room_at_a_time() {
    let (mut rooms, [a, _, _, _]) = pooled(1);
    start(&mut rooms, &[1, 3]);
    assert_eq!(launches(&mut rooms, 0), [(a, Some(0))]);
    assert_eq!(phase(&mut rooms, 3), queued(1));
}
