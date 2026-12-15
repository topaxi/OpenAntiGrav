//! A title whose official servers still run is refused in every room the lobby could make.

use super::*;

const OMEGA: &str = "Wipeout: Omega Collection";

fn lobby_with(opted_in: bool) -> Rooms {
    Rooms::new(Config {
        titles: vec![edition(PULSE)],
        not_offered: not_offered_online(&oag_source::title::ALL, opted_in),
        ..Config::default()
    })
}

fn omega_lobby(opted_in: bool) -> Rooms {
    let mut rooms = Rooms::new(Config {
        titles: vec![edition(PULSE), edition(OMEGA)],
        not_offered: not_offered_online(&oag_source::title::ALL, opted_in),
        ..Config::default()
    });
    person(&mut rooms, 1, "ann", &[PULSE, OMEGA]);
    rooms
}

#[test]
fn the_registry_refuses_exactly_the_titles_that_are_not_online_by_default() {
    let refused = not_offered_online(&oag_source::title::ALL, false);
    let expected: Vec<String> = oag_source::title::ALL
        .iter()
        .filter(|title| !title.online_by_default)
        .map(|title| title.name.to_string())
        .collect();
    assert_eq!(refused, expected);
    assert_eq!(refused, [OMEGA], "Omega's official servers still run");
    assert!(not_offered_online(&oag_source::title::ALL, true).is_empty());
}

#[test]
fn a_room_in_such_a_title_the_server_runs_is_refused_by_name() {
    let mut rooms = omega_lobby(false);
    rooms.handle(1, Message::CreateRoom(settings(OMEGA)));
    match rooms.take_outbox().pop() {
        Some((1, Message::Rejected { code, text })) => {
            assert_eq!(code, Refusal::NotOffered);
            assert!(text.contains("not offered"), "{text}");
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
    rooms.handle(1, Message::CreateRoom(settings(PULSE)));
    snapshot(last(&mut rooms, 1));
}

#[test]
fn a_lobby_with_no_omega_image_still_refuses_a_player_hosted_omega_room() {
    let mut rooms = lobby_with(false);
    person(&mut rooms, 1, "ann", &[PULSE, OMEGA]);
    assert_eq!(rooms.titles(), [PULSE]);
    let refused = rooms.vet_hosted(1, &settings(OMEGA)).expect_err("refused");
    assert_eq!(refused.0, Refusal::NotOffered);
    rooms.create_hosted(1, settings(OMEGA));
    assert_eq!(rooms.hosted_rooms(), 0);
    assert_eq!(refusal(last(&mut rooms, 1)), Refusal::NotOffered);
    assert!(rooms.vet_hosted(1, &settings(PULSE)).is_ok());
}

#[test]
fn the_opt_in_offers_it_again() {
    let mut rooms = omega_lobby(true);
    assert_eq!(rooms.titles(), [PULSE, OMEGA]);
    rooms.handle(1, Message::CreateRoom(settings(OMEGA)));
    snapshot(last(&mut rooms, 1));
    let mut hosted = lobby_with(true);
    person(&mut hosted, 1, "ann", &[PULSE, OMEGA]);
    assert!(hosted.vet_hosted(1, &settings(OMEGA)).is_ok());
}
