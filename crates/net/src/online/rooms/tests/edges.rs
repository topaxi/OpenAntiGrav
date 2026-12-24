//! People leaving or taking back a ready while a room waits.

use super::*;
use crate::online::rooms::tournament::BETWEEN_LEGS_MS;
use crate::wire::board::BoardRow;

fn ready(rooms: &mut Rooms, id: ClientId, team: &str, ready: bool) {
    rooms.handle(
        id,
        Message::Ready {
            team: team.into(),
            livery: String::new(),
            ready,
            assist: 0,
        },
    );
}

#[test]
fn an_armed_rematch_starts_when_the_only_person_not_ready_leaves() {
    let mut rooms = lobby();
    for (id, name) in [(1, "ann"), (2, "bob"), (3, "cy")] {
        person(&mut rooms, id, name, &[PULSE]);
    }
    let room = ready_room(&mut rooms, 1, 2, PULSE);
    rooms.handle(3, Message::JoinRoom { room });
    ready(&mut rooms, 3, "Assegai", true);
    rooms.handle(1, Message::Start);
    rooms.tick(0);
    rooms.tick(1_000);
    assert!(rooms.take_launch().is_some(), "launched");
    rooms.race_over(room, "every person has finished", Board::default());
    rooms.handle(1, Message::Rematch);
    rooms.handle(2, Message::Rematch);
    rooms.take_outbox();
    // Cy quits the room instead of readying.
    rooms.handle(3, Message::Leave);
    rooms.tick(2_000);
    rooms.tick(3_000);
    assert!(
        rooms.take_launch().is_some(),
        "everyone left in the room asked to race again"
    );
}

#[test]
fn a_tournament_leg_called_off_by_an_unready_still_starts_later() {
    let title = oag_source::title::ALL
        .into_iter()
        .find(|title| title.network_tournament)
        .expect("a title with a network Tournament");
    let mut rooms = Rooms::new(Config {
        titles: vec![edition(title.name)],
        countdown_ms: 1_000,
        kin: oag_source::title::ALL.to_vec(),
        ..Config::default()
    });
    person(&mut rooms, 1, "ann", &[title.name]);
    person(&mut rooms, 2, "bob", &[title.name]);
    rooms.handle(
        1,
        Message::CreateRoom(RoomSettings {
            mode: "tournament".into(),
            legs: vec!["02_Track".into()],
            laps: 1,
            ..settings(title.name)
        }),
    );
    let room = snapshot(last(&mut rooms, 1)).id;
    rooms.handle(2, Message::JoinRoom { room });
    ready(&mut rooms, 1, "Feisar", true);
    ready(&mut rooms, 2, "Qirex", true);
    rooms.handle(1, Message::Start);
    rooms.tick(0);
    rooms.tick(1_000);
    let mut first = rooms.take_launch().expect("launched");
    first.params.seed = 7;
    rooms.drawn(room, &mut first.params);
    let mut board = Board {
        rows: vec![BoardRow {
            place: 1,
            slot: 0,
            name: "ann".into(),
            laps: 1,
            finish_ticks: Some(1_000),
            best_lap_ticks: Some(1_000),
            eliminations: 0,
            leg_points: 0,
            total_points: 0,
        }],
    };
    first
        .params
        .series
        .as_ref()
        .expect("a leg")
        .score(&mut board, 0);
    rooms.race_over(room, "every person has finished", board);
    rooms.handle(1, Message::Rematch);
    rooms.handle(2, Message::Rematch);
    rooms.tick(2_000);
    // Bob takes his ready back while the next race counts down.
    ready(&mut rooms, 2, "Qirex", false);
    rooms.tick(10_000);
    assert!(rooms.take_launch().is_none(), "called off");
    rooms.tick(10_000 + BETWEEN_LEGS_MS);
    rooms.tick(12_000 + BETWEEN_LEGS_MS);
    assert!(rooms.take_launch().is_some(), "the second race still runs");
}
