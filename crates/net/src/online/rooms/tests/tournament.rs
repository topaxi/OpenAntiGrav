//! A room's Tournament: each leg a launch, the totals and seats carried between them.

use super::*;
use crate::online::rooms::tournament::BETWEEN_LEGS_MS;
use crate::wire::board::BoardRow;

fn hd() -> &'static oag_title::Title {
    oag_source::title::ALL
        .into_iter()
        .find(|title| title.network_tournament)
        .expect("a title with a network Tournament")
}

fn rooms() -> Rooms {
    Rooms::new(Config {
        titles: vec![edition(hd().name)],
        countdown_ms: 1_000,
        kin: oag_source::title::ALL.to_vec(),
        ..Config::default()
    })
}

fn tournament(legs: &[&str]) -> RoomSettings {
    RoomSettings {
        mode: "tournament".into(),
        legs: legs.iter().map(|leg| (*leg).to_string()).collect(),
        laps: 1,
        max_players: 4,
        ..settings(hd().name)
    }
}

/// Ann, Bob and Cy in a ready room with a Tournament of three legs, ann owning it.
fn started(rooms: &mut Rooms) -> (u32, Launch) {
    for (id, name) in [(1, "ann"), (2, "bob"), (3, "cy")] {
        person(rooms, id, name, &[hd().name]);
    }
    rooms.handle(
        1,
        Message::CreateRoom(tournament(&["02_Track", "03_Track"])),
    );
    let room = snapshot(last(rooms, 1)).id;
    for guest in [2, 3] {
        rooms.handle(guest, Message::JoinRoom { room });
    }
    for (id, team) in [(1, "Feisar"), (2, "Qirex"), (3, "Assegai")] {
        pick(rooms, id, team);
    }
    rooms.handle(1, Message::Start);
    rooms.tick(0);
    rooms.tick(1_000);
    let mut launch = rooms.take_launch().expect("the countdown ran out");
    launch.params.seed = 77;
    rooms.drawn(room, &mut launch.params);
    rooms.take_outbox();
    (room, launch)
}

fn pick(rooms: &mut Rooms, id: ClientId, team: &str) {
    rooms.handle(
        id,
        Message::Ready {
            team: team.into(),
            livery: String::new(),
            ready: true,
            assist: 0,
        },
    );
}

/// The board of a leg the seats finished in the order of `slots`, the people named.
fn board(launch: &Launch, slots: [u8; 8]) -> Board {
    let series = launch.params.series.as_ref().expect("a leg");
    let mut board = Board {
        rows: slots
            .iter()
            .enumerate()
            .map(|(place, &slot)| BoardRow {
                place: place as u8 + 1,
                slot,
                name: launch
                    .seats
                    .get(usize::from(slot))
                    .map_or_else(String::new, |(_, name)| name.clone()),
                laps: 1,
                finish_ticks: Some(1000 + place as u32),
                best_lap_ticks: Some(1000),
                eliminations: 0,
                leg_points: 0,
                total_points: 0,
            })
            .collect(),
    };
    series.score(&mut board, 0);
    board
}

fn next(rooms: &mut Rooms, now: u64) -> Option<Launch> {
    rooms.tick(now);
    rooms.tick(now + 1_000);
    rooms.take_launch()
}

#[test]
fn each_leg_starts_when_everyone_has_asked_with_the_totals_and_the_same_seats() {
    let mut rooms = rooms();
    let (room, first) = started(&mut rooms);
    assert_eq!(first.params.track, "01_Track");
    let series = first.params.series.clone().expect("a leg");
    assert_eq!((series.leg, series.roster_seed), (0, 77));
    assert_eq!(series.legs, ["01_Track", "02_Track", "03_Track"]);
    rooms.race_over(
        room,
        "every person has finished",
        board(&first, [1, 0, 2, 3, 4, 5, 6, 7]),
    );
    rooms.handle(1, Message::Rematch);
    rooms.handle(2, Message::Rematch);
    assert!(next(&mut rooms, 2_000).is_none(), "cy has not asked");
    rooms.handle(3, Message::Rematch);
    let mut second = next(&mut rooms, 3_000).expect("everyone asked");
    second.params.seed = 88;
    rooms.drawn(room, &mut second.params);
    let series = second.params.series.clone().expect("a leg");
    assert_eq!(series.leg, 1);
    assert_eq!(series.totals[..3], [6, 8, 5]);
    assert_eq!(series.grid[..3], [1, 0, 2]);
    assert_eq!(series.roster_seed, 77, "the first leg's field");
    assert_eq!(second.params.track, "02_Track");
    assert_eq!(second.params.teams, first.params.teams);
    assert_eq!(second.seats, first.seats);
}

#[test]
fn a_leg_starts_by_itself_and_a_person_who_left_keeps_their_slot_and_points() {
    let mut rooms = rooms();
    let (room, first) = started(&mut rooms);
    rooms.race_over(
        room,
        "every person has finished",
        board(&first, [1, 0, 2, 3, 4, 5, 6, 7]),
    );
    rooms.handle(2, Message::Leave);
    assert!(next(&mut rooms, 5_000).is_none(), "not due yet");
    let second = next(&mut rooms, BETWEEN_LEGS_MS + 2_000).expect("the wait is over");
    let series = second.params.series.clone().expect("a leg");
    assert_eq!(series.absent, 0b10);
    assert_eq!(second.params.people, 3, "bob's slot is kept");
    assert_eq!(second.seats[1], (ClientId::MAX, String::new()));
    assert_eq!(series.totals[1], 8);
    rooms.race_over(
        room,
        "every person has finished",
        board(&second, [1, 2, 0, 3, 4, 5, 6, 7]),
    );
    let third = next(&mut rooms, 3 * BETWEEN_LEGS_MS).expect("the wait is over");
    assert_eq!(
        third.params.series.expect("a leg").totals[1],
        8,
        "bob scored no more"
    );
}

#[test]
fn nobody_joins_or_edits_between_legs_and_the_last_leg_frees_the_room() {
    let mut rooms = rooms();
    let (room, first) = started(&mut rooms);
    let order = [0, 1, 2, 3, 4, 5, 6, 7];
    rooms.race_over(room, "every person has finished", board(&first, order));
    person(&mut rooms, 4, "dee", &[hd().name]);
    rooms.handle(4, Message::JoinRoom { room });
    assert_eq!(refusal(last(&mut rooms, 4)), Refusal::Started);
    assert!(!rooms.list(4)[0].joinable);
    rooms.handle(1, Message::Edit(tournament(&["02_Track"])));
    assert_eq!(refusal(last(&mut rooms, 1)), Refusal::Started);
    rooms.handle(1, Message::Start);
    assert_eq!(refusal(last(&mut rooms, 1)), Refusal::Started);
    let second = next(&mut rooms, BETWEEN_LEGS_MS + 2_000).expect("due");
    rooms.race_over(room, "every person has finished", board(&second, order));
    let third = next(&mut rooms, 3 * BETWEEN_LEGS_MS).expect("due");
    rooms.race_over(room, "every person has finished", board(&third, order));
    assert!(
        next(&mut rooms, 6 * BETWEEN_LEGS_MS).is_none(),
        "three legs"
    );
    rooms.handle(4, Message::JoinRoom { room });
    assert_eq!(snapshot(last(&mut rooms, 4)).members.len(), 4);
}

#[test]
fn a_leg_with_no_result_ends_the_tournament() {
    let mut rooms = rooms();
    let (room, _) = started(&mut rooms);
    rooms.race_over(room, "--max-ticks reached", Board::default());
    let note = snapshot(last(&mut rooms, 1)).note;
    assert!(note.contains("the tournament is over"), "{note}");
    assert!(next(&mut rooms, 3 * BETWEEN_LEGS_MS).is_none());
}

#[test]
fn a_title_without_a_network_tournament_and_a_single_circuit_are_refused() {
    let mut rooms = rooms();
    person(&mut rooms, 1, "ann", &[hd().name]);
    rooms.handle(1, Message::CreateRoom(tournament(&[])));
    assert_eq!(refusal(last(&mut rooms, 1)), Refusal::BadSettings);
    let mut bare = Rooms::new(Config {
        titles: vec![edition(PULSE)],
        kin: oag_source::title::ALL.to_vec(),
        ..Config::default()
    });
    person(&mut bare, 1, "ann", &[PULSE]);
    bare.handle(
        1,
        Message::CreateRoom(RoomSettings {
            title: PULSE.into(),
            ..tournament(&["02_Track"])
        }),
    );
    assert_eq!(refusal(last(&mut bare, 1)), Refusal::BadSettings);
}

#[test]
fn a_next_race_asked_while_the_leg_still_runs_starts_it_when_it_ends() {
    let mut rooms = rooms();
    let (room, first) = started(&mut rooms);
    for id in [1, 2, 3] {
        rooms.handle(id, Message::Rematch);
    }
    rooms.race_over(
        room,
        "every person has finished",
        board(&first, [0, 1, 2, 3, 4, 5, 6, 7]),
    );
    let second = next(&mut rooms, 100).expect("everyone had asked");
    assert_eq!(second.params.series.expect("a leg").leg, 1);
}
