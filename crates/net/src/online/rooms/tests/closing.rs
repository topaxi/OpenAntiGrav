//! A lobby that was asked to stop.

use super::*;
use crate::online::rooms::closing::CLOSING;

/// Two rooms of two on one slot: the first counting down, the second in line.
fn one_counting_one_queued() -> Rooms {
    let mut rooms = lobby();
    for (id, name) in [(1, "ann"), (2, "bob"), (3, "cy"), (4, "dee")] {
        person(&mut rooms, id, name, &[PULSE]);
    }
    ready_room(&mut rooms, 1, 2, PULSE);
    ready_room(&mut rooms, 3, 4, PULSE);
    rooms.handle(1, Message::Start);
    rooms.handle(3, Message::Start);
    rooms.tick(0);
    rooms.take_outbox();
    rooms
}

fn said_to(sent: &[(ClientId, Message)], id: ClientId) -> Snapshot {
    snapshot(
        sent.iter()
            .rev()
            .find(|(to, m)| *to == id && matches!(m, Message::Room(_)))
            .map(|(_, m)| m.clone()),
    )
}

#[test]
fn closing_sends_the_queued_and_counting_rooms_back_and_tells_everyone() {
    let mut rooms = one_counting_one_queued();
    rooms.begin_closing();
    let sent = rooms.take_outbox();
    for id in 1..=4 {
        let room = said_to(&sent, id);
        assert_eq!(room.phase, Phase::Open, "client {id}");
        assert_eq!(room.note, CLOSING, "client {id}");
    }
    rooms.tick(60_000);
    assert_eq!(rooms.take_launch(), None, "nothing starts any more");
}

#[test]
fn a_launch_not_yet_taken_is_taken_back() {
    let mut rooms = one_counting_one_queued();
    // The countdown ran out, so the launch is due, and nobody took it.
    rooms.tick(1_000);
    rooms.take_outbox();
    rooms.begin_closing();
    assert_eq!(rooms.take_launch(), None);
    assert_eq!(said_to(&rooms.take_outbox(), 1).phase, Phase::Open);
}

#[test]
fn a_closing_lobby_refuses_arrivals_rooms_starts_and_rematches() {
    let mut rooms = lobby();
    person(&mut rooms, 1, "ann", &[PULSE]);
    person(&mut rooms, 2, "bob", &[PULSE]);
    person(&mut rooms, 3, "cy", &[PULSE]);
    ready_room(&mut rooms, 1, 2, PULSE);
    rooms.begin_closing();
    rooms.take_outbox();
    let refused = |rooms: &mut Rooms, id, message| {
        rooms.handle(id, message);
        assert_eq!(
            last(rooms, id),
            Some(Message::Rejected {
                code: Refusal::Closing,
                text: CLOSING.into()
            })
        );
    };
    refused(&mut rooms, 1, Message::Start);
    refused(&mut rooms, 1, Message::Rematch);
    refused(&mut rooms, 2, Message::Rematch);
    refused(&mut rooms, 3, Message::CreateRoom(settings(PULSE)));
    let (code, _) = rooms
        .vet_hosted(3, &settings(PULSE))
        .expect_err("no hosting either");
    assert_eq!(code, Refusal::Closing);
    rooms.create_hosted(3, settings(PULSE));
    assert_eq!(refusal(last(&mut rooms, 3)), Refusal::Closing);
    let (code, _) = rooms
        .connect(4, "dee", vec![edition(PULSE)])
        .expect_err("no new arrival");
    assert_eq!(code, Refusal::Closing);
    rooms.tick(60_000);
    assert_eq!(rooms.take_launch(), None);
}

#[test]
fn a_race_that_ends_while_closing_keeps_the_sentence_and_starts_no_rematch() {
    let mut rooms = one_counting_one_queued();
    rooms.tick(1_000);
    let launch = rooms.take_launch().expect("the first room races");
    // Both ask to race again while it runs.
    rooms.handle(1, Message::Rematch);
    rooms.handle(2, Message::Rematch);
    rooms.begin_closing();
    let sent = rooms.take_outbox();
    assert_eq!(said_to(&sent, 1).phase, Phase::Racing, "left running");
    assert_eq!(said_to(&sent, 1).note, CLOSING);
    rooms.race_over(launch.room, "the race ended", Board::default());
    let sent = rooms.take_outbox();
    let room = said_to(&sent, 2);
    assert_eq!(room.phase, Phase::Open);
    assert_eq!(room.note, CLOSING);
    assert!(!room.rematch);
    rooms.tick(60_000);
    assert_eq!(rooms.take_launch(), None);
}
