//! A server room races the race mods its creator has on, each only when the server holds it file
//! for file (`docs/architecture/adr/0120-a-server-room-races-the-mods-its-creator-has-on.md`).

use super::*;
use crate::discovery::NO_MODS;

fn entry(id: &str, file: u8, version: &str) -> RaceMod {
    RaceMod {
        hash: [file; 32],
        whole: [file; 32],
        id: id.into(),
        name: id.to_uppercase(),
        version: version.into(),
        ..RaceMod::default()
    }
}

/// A machine with `on` switched on and `off` installed beside them.
fn machine(title: &str, on: &[RaceMod], off: &[RaceMod]) -> Edition {
    Edition {
        content: overall_hash(on),
        mods: on.to_vec(),
        installed: on.iter().chain(off).map(installed).collect(),
        ..edition(title)
    }
}

/// A server whose folder holds `folder` for Pulse and `hd` for HD, `code` of them running code.
fn server(folder: &[RaceMod], hd: &[RaceMod], code: &[RaceMod]) -> Rooms {
    let holds = |title, folder: &[RaceMod]| Edition {
        runs_code: code.iter().map(|m| m.whole).collect(),
        ..machine(title, folder, &[])
    };
    Rooms::new(Config {
        titles: vec![holds(PULSE, folder), holds(HD, hd)],
        countdown_ms: 1_000,
        ..Config::default()
    })
}

fn connect(rooms: &mut Rooms, id: ClientId, edition: Edition) {
    rooms
        .connect(id, &format!("p{id}"), vec![edition])
        .expect("a free name");
}

/// Everything `id` was sent since the last drain.
fn sent(rooms: &mut Rooms, id: ClientId) -> Vec<Message> {
    rooms
        .take_outbox()
        .into_iter()
        .filter_map(|(to, m)| (to == id).then_some(m))
        .collect()
}

type Said = (Vec<RaceMod>, Vec<RaceMod>, Vec<RaceMod>);

/// The `(absent, differing, left_out)` among `messages`.
fn said(messages: &[Message]) -> Option<Said> {
    messages.iter().find_map(|m| match m {
        Message::RoomMods {
            absent,
            differing,
            left_out,
        } => Some((absent.clone(), differing.clone(), left_out.clone())),
        _ => None,
    })
}

/// The mods the race of `ids` is launched with.
fn launched(rooms: &mut Rooms, ids: &[ClientId]) -> Vec<RaceMod> {
    for &id in ids {
        rooms.handle(
            id,
            Message::Ready {
                livery: String::new(),
                team: "Feisar".into(),
                ready: true,
                assist: 0,
            },
        );
    }
    let owner = rooms.rooms[0].members[0].client;
    rooms.handle(owner, Message::Start);
    rooms.tick(0);
    rooms.tick(1_000);
    rooms.take_launch().expect("launched").params.mods
}

fn made(rooms: &mut Rooms, id: ClientId) -> u32 {
    rooms.handle(id, Message::CreateRoom(settings(PULSE)));
    assert_eq!(rooms.rooms.len(), 1, "{:?}", sent(rooms, id));
    rooms.take_outbox();
    rooms.rooms[0].id
}

#[test]
fn the_room_races_the_servers_copy_of_what_the_creator_has_on_and_nothing_else() {
    let (a, b) = (entry("a", 1, "1.0.0"), entry("b", 2, "1.0.0"));
    let mut rooms = server(&[a.clone(), b.clone()], &[], &[]);
    // The creator's words for it are not the server's, and its picks are not taken.
    let mine = RaceMod {
        name: "Not That".into(),
        repository: "https://elsewhere.example".into(),
        picks: vec![(0, 3)],
        ..a.clone()
    };
    connect(
        &mut rooms,
        1,
        machine(PULSE, &[mine], std::slice::from_ref(&b)),
    );
    connect(&mut rooms, 2, machine(PULSE, &[], std::slice::from_ref(&a)));
    let room = made(&mut rooms, 1);
    rooms.handle(2, Message::JoinRoom { room });
    assert_eq!(launched(&mut rooms, &[1, 2]), vec![a]);
}

#[test]
fn a_creator_with_nothing_on_gets_a_room_without_mods() {
    let a = entry("a", 1, "1.0.0");
    let mut rooms = server(std::slice::from_ref(&a), &[], &[]);
    connect(&mut rooms, 1, machine(PULSE, &[], std::slice::from_ref(&a)));
    connect(&mut rooms, 2, machine(PULSE, &[], &[]));
    let room = made(&mut rooms, 1);
    rooms.handle(2, Message::JoinRoom { room });
    assert_eq!(launched(&mut rooms, &[1, 2]), Vec::new());
}

#[test]
fn a_mod_the_server_lacks_or_has_another_version_of_refuses_the_room() {
    let held = entry("a", 1, "1.0.0");
    let mine = entry("a", 9, "1.1.0");
    let unknown = entry("z", 5, "1.0.0");
    let mut rooms = server(std::slice::from_ref(&held), &[], &[]);
    connect(
        &mut rooms,
        1,
        machine(PULSE, std::slice::from_ref(&unknown), &[]),
    );
    connect(
        &mut rooms,
        2,
        machine(PULSE, std::slice::from_ref(&mine), &[]),
    );
    rooms.handle(1, Message::CreateRoom(settings(PULSE)));
    let messages = sent(&mut rooms, 1);
    assert_eq!(said(&messages), Some((vec![unknown], vec![], vec![])));
    assert_eq!(messages.len(), 1, "no room snapshot: {messages:?}");
    rooms.handle(2, Message::CreateRoom(settings(PULSE)));
    // The server's entry, so the version named is the server's.
    assert_eq!(
        said(&sent(&mut rooms, 2)),
        Some((vec![], vec![held], vec![]))
    );
    assert!(rooms.rooms.is_empty());
    assert_eq!(rooms.room_of(1), None);
}

#[test]
fn a_mod_that_runs_code_is_left_out_and_its_creator_told() {
    let (a, code) = (entry("a", 1, "1.0.0"), entry("code", 3, "1.0.0"));
    // Flagged by the creator, the server holding none of it; then by the server alone.
    for (by_server, flagged) in [(vec![], true), (vec![code.clone()], false)] {
        let mut rooms = server(std::slice::from_ref(&a), &[], &by_server);
        let mut mine = machine(PULSE, &[a.clone(), code.clone()], &[]);
        if flagged {
            mine.runs_code = vec![code.whole];
        }
        connect(&mut rooms, 1, mine);
        rooms.handle(1, Message::CreateRoom(settings(PULSE)));
        assert_eq!(
            said(&sent(&mut rooms, 1)),
            Some((vec![], vec![], vec![code.clone()]))
        );
        assert_eq!(rooms.rooms[0].mods, vec![a.clone()]);
    }
}

#[test]
fn a_joiner_needs_the_rooms_mods_file_for_file() {
    let a = entry("a", 1, "1.0.0");
    let mut rooms = server(std::slice::from_ref(&a), &[], &[]);
    connect(&mut rooms, 1, machine(PULSE, std::slice::from_ref(&a), &[]));
    connect(&mut rooms, 2, machine(PULSE, &[], &[]));
    connect(
        &mut rooms,
        3,
        machine(PULSE, &[], &[entry("a", 9, "1.1.0")]),
    );
    let room = made(&mut rooms, 1);
    let listed = &rooms.list(2)[0];
    assert!(!listed.joinable);
    assert_eq!(listed.missing, vec![a.clone()]);
    assert_eq!(rooms.list(3)[0].differing, vec![a]);
    for (id, sentence) in [
        (2, "you do not have the host's mods: A (a) 1.0.0"),
        (
            3,
            "you have another version of the host's mods: A (a) 1.0.0",
        ),
    ] {
        rooms.handle(id, Message::JoinRoom { room });
        assert_eq!(
            sent(&mut rooms, id),
            vec![Message::Rejected {
                code: Refusal::Content,
                text: sentence.into()
            }]
        );
    }
}

#[test]
fn the_set_stays_with_the_room_and_another_title_takes_its_owners() {
    let (a, b) = (entry("a", 1, "1.0.0"), entry("b", 2, "1.0.0"));
    let mut rooms = server(std::slice::from_ref(&a), std::slice::from_ref(&b), &[]);
    let both = |on_pulse: &[RaceMod], on_hd: &[RaceMod]| {
        vec![
            machine(PULSE, on_pulse, std::slice::from_ref(&a)),
            machine(HD, on_hd, &[]),
        ]
    };
    rooms
        .connect(1, "maker", both(std::slice::from_ref(&a), &[]))
        .expect("name");
    rooms
        .connect(2, "next", both(&[], std::slice::from_ref(&b)))
        .expect("name");
    rooms.connect(3, "third", both(&[], &[])).expect("name");
    let room = made(&mut rooms, 1);
    rooms.handle(2, Message::JoinRoom { room });
    rooms.handle(3, Message::JoinRoom { room });
    // Its maker goes: the next owner has nothing on, and the room keeps its mods.
    rooms.handle(1, Message::Leave);
    rooms.handle(2, Message::Edit(settings(PULSE)));
    assert_eq!(rooms.rooms[0].mods, vec![a.clone()]);
    // HD is another choice, the new owner's, and the third person lacks it.
    rooms.handle(2, Message::Edit(settings(HD)));
    assert_eq!(rooms.rooms[0].mods, vec![b]);
    assert_eq!(rooms.room_of(3), None);
}

#[test]
fn an_edit_to_a_title_whose_mods_the_server_lacks_changes_nothing() {
    let unknown = entry("z", 5, "1.0.0");
    let mut rooms = server(&[], &[], &[]);
    rooms
        .connect(
            1,
            "maker",
            vec![
                machine(PULSE, &[], &[]),
                machine(HD, std::slice::from_ref(&unknown), &[]),
            ],
        )
        .expect("name");
    made(&mut rooms, 1);
    rooms.handle(1, Message::Edit(settings(HD)));
    assert_eq!(
        said(&sent(&mut rooms, 1)),
        Some((vec![unknown], vec![], vec![]))
    );
    assert_eq!(rooms.rooms[0].settings.title, PULSE);
}

/// `edition` as the lobby reads it out of a hello someone wrote.
fn over_the_wire(edition: Edition) -> Edition {
    let hello = Message::hello("x", &[edition], "", [0; 32], [0; 64]).encode();
    match Message::decode(&hello) {
        Ok(Message::Hello { titles, .. }) => titles[0].clone(),
        other => panic!("not a hello: {other:?}"),
    }
}

#[test]
fn a_forged_list_in_a_hello_is_refused() {
    let a = entry("a", 1, "1.0.0");
    let cut = Edition {
        content: overall_hash(&[a.clone(), entry("b", 2, "1.0.0")]),
        mods: vec![a.clone()],
        ..edition(PULSE)
    };
    let lists = [
        machine(PULSE, &[a.clone(), a.clone()], &[]),
        machine(PULSE, &[a.clone(), entry("a", 7, "2.0.0")], &[]),
        machine(PULSE, &[a.clone(), entry("renamed", 1, "1.0.0")], &[]),
        cut,
    ];
    for (id, list) in (1..).zip(lists) {
        let mut rooms = server(std::slice::from_ref(&a), &[], &[]);
        connect(&mut rooms, id, over_the_wire(list));
        rooms.handle(id, Message::CreateRoom(settings(PULSE)));
        assert_eq!(
            refusal(last(&mut rooms, id)),
            Refusal::BadSettings,
            "list {id}"
        );
        assert!(rooms.rooms.is_empty());
    }
    // An id of the server's under a hash it does not hold is another version.
    let mut rooms = server(std::slice::from_ref(&a), &[], &[]);
    let wrong = machine(PULSE, &[entry("a", 0xEE, "1.0.0")], &[]);
    connect(&mut rooms, 1, over_the_wire(wrong));
    rooms.handle(1, Message::CreateRoom(settings(PULSE)));
    assert_eq!(said(&sent(&mut rooms, 1)), Some((vec![], vec![a], vec![])));
    assert_ne!(NO_MODS, 0);
}
