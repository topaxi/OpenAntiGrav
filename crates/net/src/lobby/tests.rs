use super::*;
use crate::link::Loopback;

/// A person in the room under test: their end of the link and what their install can fly.
struct Person(Loopback);

fn enter(lobby: &mut Lobby, name: &str, flies: &[&str]) -> Person {
    let (mut joiner, host) = Loopback::pair();
    joiner.send_control(&Control::Hello {
        protocol: PROTOCOL,
        name: name.into(),
        team: "Feisar".into(),
        livery: String::new(),
        title: String::new(),
        family: String::new(),
        token: String::new(),
        flies: flies.iter().map(|s| (*s).to_string()).collect(),
        chooses: false,
    });
    lobby.join(Box::new(host));
    lobby.poll();
    Person(joiner)
}

impl Person {
    fn pick(&mut self, lobby: &mut Lobby, team: &str, ready: bool) {
        self.0.send_lobby(&Message::Ready {
            team: team.into(),
            livery: String::new(),
            ready,
            assist: 0,
        });
        lobby.poll();
    }

    /// The newest room told.
    fn room(&mut self) -> Snapshot {
        let mut last = None;
        while let Some(message) = self.0.recv_lobby() {
            if let Message::Room(room) = message.expect("decodes") {
                last = Some(room);
            }
        }
        last.expect("told the room")
    }
}

fn room_lobby() -> Lobby {
    let mut lobby = Lobby::new();
    lobby.describe(RoomSettings::default());
    lobby
}

#[test]
fn a_pick_made_in_the_room_is_told_to_everyone_and_start_waits_for_it() {
    let mut lobby = room_lobby();
    let mut ada = enter(&mut lobby, "ADA", &[]);
    let mut bo = enter(&mut lobby, "BO", &[]);
    assert!(lobby.waiting_for().is_empty(), "the hello's ship is a pick");
    assert_eq!(lobby.teams(), ["Feisar", "Feisar"]);
    ada.pick(&mut lobby, "Feisar", true);
    bo.pick(&mut lobby, "Assegai", true);
    assert!(lobby.waiting_for().is_empty());
    assert_eq!(lobby.teams(), ["Feisar", "Assegai"]);
    let seen = ada.room();
    assert_eq!(seen.id, 0, "each is told their own seat");
    assert_eq!(seen.members[1].team, "Assegai");
    assert!(seen.members[1].ready);
    assert_eq!(bo.room().id, 1);
    bo.pick(&mut lobby, "Qirex", true);
    assert_eq!(ada.room().members[1].team, "Qirex", "a pick can change");
    bo.pick(&mut lobby, "Qirex", false);
    assert_eq!(
        lobby.waiting_for(),
        ["BO"],
        "taken back while picking again"
    );
}

/// A newcomer whose install lacks a whole team somebody picked is let in, and holds START
/// until the pick changes to one they can fly.
#[test]
fn a_smaller_install_holds_start_until_the_pick_it_lacks_changes() {
    let mut lobby = room_lobby();
    let mut ada = enter(&mut lobby, "ADA", &["Feisar", "Harimau"]);
    ada.pick(&mut lobby, "Harimau", true);
    let mut cy = enter(&mut lobby, "CY", &["Feisar"]);
    assert_eq!(cy.room().flies, ["Feisar"], "offered to every Ship Select");
    cy.pick(&mut lobby, "Feisar", true);
    assert_eq!(lobby.waiting_for(), ["CY"]);
    ada.pick(&mut lobby, "Feisar", true);
    assert!(lobby.waiting_for().is_empty());
}

#[test]
fn a_refused_start_says_who_it_waits_for_until_they_have_picked() {
    let mut lobby = room_lobby();
    let mut ada = enter(&mut lobby, "ADA", &[]);
    ada.pick(&mut lobby, "Feisar", false);
    lobby.note_waiting();
    assert_eq!(ada.room().note, "waiting for: ADA");
    ada.pick(&mut lobby, "Feisar", true);
    assert_eq!(ada.room().note, "");
}

/// A lobby that was told no room keeps a hello's race as it was: a Tournament's next leg.
#[test]
fn a_lobby_with_no_room_tells_nobody_anything() {
    let mut lobby = Lobby::new();
    let mut ada = enter(&mut lobby, "ADA", &[]);
    assert_eq!(lobby.names(), ["ADA"]);
    assert!(ada.0.recv_reliable().is_none());
}

/// A person who picks in the room is not ready on the hello's ship: START waits until their
/// pick arrives.
#[test]
fn a_hello_that_picks_in_the_room_is_waited_for() {
    let mut lobby = room_lobby();
    let (mut joiner, host) = Loopback::pair();
    joiner.send_control(&Control::Hello {
        protocol: PROTOCOL,
        name: "ADA".into(),
        team: "Feisar".into(),
        livery: String::new(),
        title: String::new(),
        family: String::new(),
        token: String::new(),
        flies: Vec::new(),
        chooses: true,
    });
    lobby.join(Box::new(host));
    lobby.poll();
    assert_eq!(lobby.waiting_for(), ["ADA"]);
    Person(joiner).pick(&mut lobby, "Feisar", true);
    assert!(lobby.waiting_for().is_empty());
}
