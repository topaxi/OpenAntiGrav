//! People leaving or taking back a ready while a room waits.

use super::*;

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
