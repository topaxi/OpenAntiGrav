use super::*;
use crate::race_mods::overall_hash;
use oag_replay::RaceMod;

const PULSE: &str = "Wipeout Pulse";
const HD: &str = "Wipeout HD";

fn edition(title: &str) -> Edition {
    Edition {
        flies: Vec::new(),
        family: String::new(),
        mods: Vec::new(),
        installed: Vec::new(),
        runs_code: Vec::new(),
        title: title.into(),
        platform: "PSP".into(),
        content: 0,
        build: "0.1 (abc)".into(),
    }
}

fn lobby() -> Rooms {
    Rooms::new(Config {
        titles: vec![edition(PULSE), edition(HD)],
        countdown_ms: 1_000,
        ..Config::default()
    })
}

fn settings(title: &str) -> RoomSettings {
    RoomSettings {
        legs: Vec::new(),
        title: title.into(),
        track: "01_Track".into(),
        class: "VENOM".into(),
        mode: "single_race".into(),
        max_players: 3,
        opponents: true,
        laps: 0,
        no_barrel_rolls: false,
        pilot_assist: false,
        weapons: false,
        zone_target: 0,
        eliminator_rules: String::new(),
        eliminator_score_target: 0,
        eliminator_kill_target: 0,
    }
}

fn person(rooms: &mut Rooms, id: ClientId, name: &str, titles: &[&str]) {
    rooms
        .connect(id, name, titles.iter().map(|t| edition(t)).collect())
        .expect("a free name");
}

/// The last message `id` was sent, draining the outbox.
fn last(rooms: &mut Rooms, id: ClientId) -> Option<Message> {
    rooms
        .take_outbox()
        .into_iter()
        .rev()
        .find(|(to, _)| *to == id)
        .map(|(_, m)| m)
}

fn installed(m: &RaceMod) -> crate::race_mods::Installed {
    crate::race_mods::Installed {
        id: m.id.clone(),
        whole: m.whole,
    }
}

fn refusal(message: Option<Message>) -> Refusal {
    match message {
        Some(Message::Rejected { code, .. }) => code,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn snapshot(message: Option<Message>) -> Snapshot {
    match message {
        Some(Message::Room(s)) => s,
        other => panic!("expected a room, got {other:?}"),
    }
}

/// Two people in a ready room, ann owning it.
fn ready_room(rooms: &mut Rooms, owner: ClientId, guest: ClientId, title: &str) -> u32 {
    rooms.handle(owner, Message::CreateRoom(settings(title)));
    let id = snapshot(last(rooms, owner)).id;
    rooms.handle(guest, Message::JoinRoom { room: id });
    for (who, team) in [(owner, "Feisar"), (guest, "Qirex")] {
        rooms.handle(
            who,
            Message::Ready {
                livery: String::new(),
                team: team.into(),
                ready: true,
                assist: 0,
            },
        );
    }
    rooms.take_outbox();
    id
}

/// A pick sent while a start counts down, or once the race runs, is refused: the race has the
/// picks everybody saw at START.
#[test]
fn a_pick_sent_during_a_start_changes_no_race() {
    let mut rooms = lobby();
    person(&mut rooms, 1, "ann", &[PULSE]);
    person(&mut rooms, 2, "bob", &[PULSE]);
    ready_room(&mut rooms, 1, 2, PULSE);
    rooms.handle(1, Message::Start);
    rooms.tick(0);
    rooms.take_outbox();
    let late = |rooms: &mut Rooms| {
        rooms.handle(
            2,
            Message::Ready {
                livery: String::new(),
                team: "Feisar".into(),
                ready: true,
                assist: 0,
            },
        );
        assert_eq!(refusal(last(rooms, 2)), Refusal::Started);
    };
    late(&mut rooms);
    rooms.tick(1_000);
    let launch = rooms.take_launch().expect("launched");
    assert_eq!(launch.params.teams, ["Feisar", "Qirex"]);
    late(&mut rooms);
}

#[test]
fn a_name_is_unique_and_bounded() {
    let mut rooms = lobby();
    person(&mut rooms, 1, "Ann", &[PULSE]);
    assert!(rooms.connect(2, "ann", vec![]).is_err(), "case-blind");
    assert!(rooms.connect(2, "", vec![]).is_err());
    assert!(rooms.connect(2, &"x".repeat(25), vec![]).is_err());
    rooms.disconnect(1);
    assert!(
        rooms.connect(2, "Ann", vec![]).is_ok(),
        "freed on disconnect"
    );
}

#[test]
fn the_list_shows_only_rooms_in_a_title_the_asker_can_race() {
    let mut rooms = lobby();
    person(&mut rooms, 1, "ann", &[PULSE, HD]);
    person(&mut rooms, 2, "bob", &[PULSE]);
    rooms.handle(1, Message::CreateRoom(settings(HD)));
    rooms.handle(1, Message::Leave);
    rooms.handle(1, Message::CreateRoom(settings(PULSE)));
    rooms.take_outbox();
    assert_eq!(
        rooms.list(1).len(),
        1,
        "ann sees her own, the HD room is gone with its owner"
    );
    person(&mut rooms, 3, "cy", &[HD]);
    rooms.handle(3, Message::CreateRoom(settings(HD)));
    rooms.take_outbox();
    let bobs: Vec<String> = rooms
        .list(2)
        .iter()
        .map(|r| r.settings.title.clone())
        .collect();
    assert_eq!(
        bobs,
        [PULSE],
        "bob has no HD image so he is not shown the HD room"
    );
    rooms.handle(2, Message::JoinRoom { room: 3 });
    assert_eq!(refusal(last(&mut rooms, 2)), Refusal::Content);
}

#[test]
fn a_pressing_that_differs_from_the_servers_hides_the_room_and_refuses_the_join() {
    let mut rooms = lobby();
    person(&mut rooms, 1, "ann", &[PULSE]);
    rooms
        .connect(
            2,
            "ps2",
            vec![Edition {
                platform: "PS2".into(),
                ..edition(PULSE)
            }],
        )
        .expect("name");
    rooms.handle(1, Message::CreateRoom(settings(PULSE)));
    rooms.take_outbox();
    assert_eq!(rooms.list(1).len(), 1);
    assert!(
        rooms.list(2).is_empty(),
        "a PS2 pressing is not the server's PSP one"
    );
    rooms.handle(2, Message::JoinRoom { room: 1 });
    assert_eq!(refusal(last(&mut rooms, 2)), Refusal::Content);
    rooms.handle(2, Message::CreateRoom(settings(PULSE)));
    assert_eq!(
        refusal(last(&mut rooms, 2)),
        Refusal::Content,
        "nor can they make one"
    );
}

#[test]
fn a_room_is_made_only_in_a_title_the_server_and_the_maker_have() {
    let mut rooms = lobby();
    person(&mut rooms, 1, "ann", &[PULSE, "Wipeout Pure"]);
    rooms.handle(1, Message::CreateRoom(settings("Wipeout Pure")));
    assert_eq!(
        refusal(last(&mut rooms, 1)),
        Refusal::BadSettings,
        "server has no Pure"
    );
    rooms.handle(1, Message::CreateRoom(settings(HD)));
    assert_eq!(
        refusal(last(&mut rooms, 1)),
        Refusal::Content,
        "ann has no HD"
    );
    let mut bad = settings(PULSE);
    bad.mode = "no_such_mode".into();
    rooms.handle(1, Message::CreateRoom(bad));
    assert_eq!(refusal(last(&mut rooms, 1)), Refusal::BadSettings);
}

#[test]
fn join_refuses_full_started_and_unknown_rooms_by_name() {
    let mut rooms = lobby();
    for (id, name) in [(1, "a"), (2, "b"), (3, "c"), (4, "d"), (5, "e")] {
        person(&mut rooms, id, name, &[PULSE]);
    }
    rooms.handle(1, Message::CreateRoom(settings(PULSE)));
    rooms.take_outbox();
    rooms.handle(2, Message::JoinRoom { room: 1 });
    rooms.handle(3, Message::JoinRoom { room: 1 });
    rooms.take_outbox();
    rooms.handle(4, Message::JoinRoom { room: 1 });
    assert_eq!(refusal(last(&mut rooms, 4)), Refusal::Full);
    rooms.handle(4, Message::JoinRoom { room: 99 });
    assert_eq!(refusal(last(&mut rooms, 4)), Refusal::NoSuchRoom);
    for who in [1, 2, 3] {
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
    rooms.handle(1, Message::Start);
    rooms.take_outbox();
    rooms.handle(5, Message::JoinRoom { room: 1 });
    assert_eq!(refusal(last(&mut rooms, 5)), Refusal::Started);
}

#[test]
fn the_start_gate_wants_people_then_picks_then_the_owner() {
    let mut rooms = lobby();
    person(&mut rooms, 1, "ann", &[PULSE]);
    person(&mut rooms, 2, "bob", &[PULSE]);
    rooms.handle(1, Message::CreateRoom(settings(PULSE)));
    rooms.take_outbox();
    rooms.handle(1, Message::Start);
    assert_eq!(refusal(last(&mut rooms, 1)), Refusal::NeedPlayers);
    rooms.handle(2, Message::JoinRoom { room: 1 });
    rooms.take_outbox();
    rooms.handle(1, Message::Start);
    assert_eq!(refusal(last(&mut rooms, 1)), Refusal::NotReady);
    rooms.handle(
        2,
        Message::Ready {
            livery: String::new(),
            team: String::new(),
            ready: true,
            assist: 0,
        },
    );
    assert_eq!(
        refusal(last(&mut rooms, 2)),
        Refusal::NotReady,
        "ready needs a pick"
    );
    for (who, team) in [(1, "Feisar"), (2, "Qirex")] {
        rooms.handle(
            who,
            Message::Ready {
                livery: String::new(),
                team: team.into(),
                ready: true,
                assist: 0,
            },
        );
    }
    rooms.take_outbox();
    rooms.handle(2, Message::Start);
    assert_eq!(refusal(last(&mut rooms, 2)), Refusal::NotOwner);
    rooms.handle(1, Message::Start);
    assert!(matches!(
        snapshot(last(&mut rooms, 2)).phase,
        Phase::Queued { position: 1 }
    ));
}

#[test]
fn the_owner_migrates_to_the_next_person_when_they_leave() {
    let mut rooms = lobby();
    for (id, name) in [(1, "ann"), (2, "bob"), (3, "cy")] {
        person(&mut rooms, id, name, &[PULSE]);
    }
    rooms.handle(1, Message::CreateRoom(settings(PULSE)));
    rooms.handle(2, Message::JoinRoom { room: 1 });
    rooms.handle(3, Message::JoinRoom { room: 1 });
    rooms.take_outbox();
    rooms.handle(1, Message::Leave);
    let seen = snapshot(last(&mut rooms, 3));
    assert_eq!(seen.members[0].name, "bob");
    assert!(seen.members[0].owner && !seen.members[1].owner);
    assert!(
        seen.note.contains("bob has been made host"),
        "{}",
        seen.note
    );
    rooms.handle(
        2,
        Message::Edit(RoomSettings {
            max_players: 2,
            ..settings(PULSE)
        }),
    );
    let after = snapshot(last(&mut rooms, 2));
    assert_eq!(after.settings.max_players, 2, "the new owner edits");
    assert_eq!(after.members.len(), 2);
    rooms.handle(3, Message::Edit(settings(PULSE)));
    assert_eq!(refusal(last(&mut rooms, 3)), Refusal::NotOwner);
}

#[test]
fn an_edit_that_picks_content_a_member_lacks_asks_them_to_go() {
    let mut rooms = lobby();
    person(&mut rooms, 1, "ann", &[PULSE, HD]);
    person(&mut rooms, 2, "bob", &[PULSE]);
    rooms.handle(1, Message::CreateRoom(settings(PULSE)));
    rooms.handle(2, Message::JoinRoom { room: 1 });
    rooms.take_outbox();
    rooms.handle(1, Message::Edit(settings(HD)));
    let out = rooms.take_outbox();
    assert!(out.iter().any(|(to, m)| *to == 2
        && matches!(m, Message::Left { reason } if reason.contains("content that you do not have"))));
    assert_eq!(rooms.room_of(2), None);
    assert_eq!(rooms.room_of(1), Some(1));
}

#[test]
fn one_game_slot_and_a_fifo_of_rooms_waiting_for_it() {
    let mut rooms = lobby();
    for (id, name) in [
        (1, "a1"),
        (2, "a2"),
        (3, "b1"),
        (4, "b2"),
        (5, "c1"),
        (6, "c2"),
    ] {
        person(&mut rooms, id, name, &[PULSE]);
    }
    let a = ready_room(&mut rooms, 1, 2, PULSE);
    let b = ready_room(&mut rooms, 3, 4, PULSE);
    let c = ready_room(&mut rooms, 5, 6, PULSE);
    rooms.handle(1, Message::Start);
    rooms.handle(3, Message::Start);
    rooms.handle(5, Message::Start);
    rooms.take_outbox();
    rooms.tick(0);
    assert_eq!(
        rooms.active(),
        Some(a),
        "first to press START takes the slot"
    );
    rooms.tick(999);
    assert!(
        rooms.take_launch().is_none(),
        "the countdown has not run out"
    );
    rooms.take_outbox();
    rooms.tick(1000);
    let launch = rooms.take_launch().expect("the countdown ran out");
    assert_eq!(launch.room, a);
    rooms.take_outbox();
    // While a races, b is told it is next and c second.
    rooms.tick(5000);
    rooms.handle(3, Message::Leave);
    rooms.take_outbox();
    assert_eq!(rooms.active(), Some(a));
    assert!(rooms.take_launch().is_none(), "b and c wait for the slot");
    rooms.race_over(a, "every person has finished", Board::default());
    rooms.take_outbox();
    // b lost its owner and is below the minimum now: skipped, and c gets the slot.
    rooms.tick(6000);
    assert_eq!(rooms.active(), Some(c), "b no longer qualifies");
    let _ = b;
}

#[test]
fn a_room_everyone_left_while_it_races_is_not_listed_and_keeps_its_slot() {
    let mut rooms = lobby();
    for (id, name) in [(1, "ann"), (2, "bob"), (3, "cy")] {
        person(&mut rooms, id, name, &[PULSE]);
    }
    let room = ready_room(&mut rooms, 1, 2, PULSE);
    rooms.handle(1, Message::Start);
    rooms.tick(0);
    rooms.tick(1000);
    assert_eq!(rooms.take_launch().expect("launched").room, room);
    rooms.handle(1, Message::Leave);
    assert_eq!(rooms.list(3).len(), 1, "one person is still in it");
    rooms.handle(2, Message::Leave);
    assert!(rooms.list(3).is_empty(), "{:?}", rooms.list(3));
    assert_eq!(rooms.active(), Some(room), "the race still has its slot");
    rooms.race_over(room, "every person has left", Board::default());
    assert!(!rooms.exists(room));
    assert_eq!(rooms.active(), None);
}

#[test]
fn the_queue_tells_each_room_its_place() {
    let mut rooms = lobby();
    for (id, name) in [
        (1, "a1"),
        (2, "a2"),
        (3, "b1"),
        (4, "b2"),
        (5, "c1"),
        (6, "c2"),
    ] {
        person(&mut rooms, id, name, &[PULSE]);
    }
    ready_room(&mut rooms, 1, 2, PULSE);
    ready_room(&mut rooms, 3, 4, PULSE);
    ready_room(&mut rooms, 5, 6, PULSE);
    rooms.handle(1, Message::Start);
    rooms.tick(0);
    rooms.take_outbox();
    rooms.handle(3, Message::Start);
    rooms.handle(5, Message::Start);
    assert!(matches!(
        snapshot(last(&mut rooms, 3)).phase,
        Phase::Queued { position: 1 }
    ));
    rooms.handle(
        5,
        Message::Ready {
            livery: String::new(),
            team: "Qirex".into(),
            ready: false,
            assist: 0,
        },
    );
    rooms.take_outbox();
    rooms.handle(
        5,
        Message::Ready {
            livery: String::new(),
            team: "Qirex".into(),
            ready: true,
            assist: 0,
        },
    );
    rooms.handle(5, Message::Start);
    assert!(matches!(
        snapshot(last(&mut rooms, 5)).phase,
        Phase::Queued { position: 2 }
    ));
}

#[test]
fn people_leaving_a_queued_room_below_the_minimum_cancel_its_start() {
    let mut rooms = lobby();
    for (id, name) in [(1, "a1"), (2, "a2"), (3, "b1"), (4, "b2")] {
        person(&mut rooms, id, name, &[PULSE]);
    }
    ready_room(&mut rooms, 1, 2, PULSE);
    let b = ready_room(&mut rooms, 3, 4, PULSE);
    rooms.handle(1, Message::Start);
    rooms.tick(0);
    rooms.handle(3, Message::Start);
    rooms.take_outbox();
    rooms.disconnect(4);
    let seen = snapshot(last(&mut rooms, 3));
    assert_eq!(seen.phase, Phase::Open, "{seen:?}");
    assert!(seen.note.contains("too few"), "{}", seen.note);
    let _ = b;
}

#[test]
fn a_race_that_ends_returns_its_people_to_the_open_room_with_the_reason() {
    let mut rooms = lobby();
    person(&mut rooms, 1, "ann", &[PULSE]);
    person(&mut rooms, 2, "bob", &[PULSE]);
    let room = ready_room(&mut rooms, 1, 2, PULSE);
    rooms.handle(1, Message::Start);
    rooms.tick(0);
    rooms.tick(1000);
    rooms.take_launch().expect("launched");
    rooms.take_outbox();
    rooms.race_over(
        room,
        "the race process exited with status 1",
        Board::default(),
    );
    let seen = snapshot(last(&mut rooms, 2));
    assert_eq!(seen.phase, Phase::Open);
    assert!(seen.members.iter().all(|m| !m.ready), "picks are cleared");
    assert!(seen.note.contains("status 1"));
    assert_eq!(rooms.active(), None, "the slot is free");
}

#[test]
fn the_launch_carries_every_setting_and_seat_into_the_race_params() {
    let mut rooms = lobby();
    for (id, name) in [(1, "ann"), (2, "bob"), (3, "cy")] {
        person(&mut rooms, id, name, &[PULSE]);
    }
    rooms.handle(
        1,
        Message::CreateRoom(RoomSettings {
            track: "03_Track".into(),
            class: "FLASH".into(),
            mode: "time_trial".into(),
            max_players: 3,
            opponents: false,
            ..settings(PULSE)
        }),
    );
    rooms.handle(2, Message::JoinRoom { room: 1 });
    rooms.handle(3, Message::JoinRoom { room: 1 });
    for (who, team, livery) in [
        (1, "Feisar", "livery2"),
        (2, "Qirex", ""),
        (3, "Auricom", "livery4"),
    ] {
        rooms.handle(
            who,
            Message::Ready {
                livery: livery.into(),
                team: team.into(),
                ready: true,
                assist: 0,
            },
        );
    }
    rooms.handle(1, Message::Start);
    rooms.tick(0);
    rooms.tick(1000);
    let launch = rooms.take_launch().expect("launched");
    let p = &launch.params;
    assert_eq!(
        (
            p.title.as_str(),
            p.track.as_str(),
            p.class.as_str(),
            p.mode.as_str()
        ),
        (PULSE, "03_Track", "FLASH", "time_trial")
    );
    assert_eq!((p.people, p.opponents, p.weapons), (3, false, false));
    assert_eq!(
        p.teams,
        ["Feisar", "Qirex", "Auricom"],
        "seat order is join order"
    );
    assert_eq!(
        p.liveries,
        ["livery2", "", "livery4"],
        "each seat's own skin"
    );
    assert_eq!(
        launch
            .seats
            .iter()
            .map(|(_, n)| n.as_str())
            .collect::<Vec<_>>(),
        ["ann", "bob", "cy"]
    );
}

#[test]
fn a_build_that_differs_from_the_servers_is_refused_at_the_hello_naming_both() {
    let mut rooms = lobby();
    let other = Edition {
        build: "0.1 (def)".into(),
        ..edition(PULSE)
    };
    let (code, text) = rooms
        .connect(1, "old", vec![other])
        .expect_err("another build");
    assert_eq!(code, Refusal::Version);
    assert!(
        text.contains("0.1 (abc)") && text.contains("0.1 (def)"),
        "{text}"
    );
    // A title the server does not host is no reason to refuse: nothing would be raced in it.
    let elsewhere = Edition {
        build: "0.1 (def)".into(),
        ..edition("Wipeout 2048")
    };
    rooms
        .connect(2, "new", vec![elsewhere])
        .expect("no shared title");
    person(&mut rooms, 3, "same", &[PULSE]);
}

/// Laps are kept (and capped) in a mode that ends on them, and dropped in one that does not.
#[test]
fn laps_are_kept_only_for_a_mode_that_ends_on_laps() {
    let mut rooms = lobby();
    person(&mut rooms, 1, "ann", &[PULSE]);
    rooms.handle(
        1,
        Message::CreateRoom(RoomSettings {
            laps: 200,
            ..settings(PULSE)
        }),
    );
    assert_eq!(snapshot(last(&mut rooms, 1)).settings.laps, 20, "capped");
    rooms.handle(
        1,
        Message::Edit(RoomSettings {
            laps: 4,
            mode: "speed_lap".into(),
            ..settings(PULSE)
        }),
    );
    assert_eq!(
        snapshot(last(&mut rooms, 1)).settings.laps,
        0,
        "speed lap never ends on laps"
    );
}

/// Omega's room rows reach the race: rolls off, each seat's own Pilot Assist level only while
/// the room allows it, and a Zone room's target clamped to the slider and dropped elsewhere.
#[test]
fn the_launch_carries_rolls_assist_and_the_zone_target() {
    let launch_of = |settings: RoomSettings, picks: [u8; 2]| {
        let mut rooms = lobby();
        person(&mut rooms, 1, "ann", &[PULSE]);
        person(&mut rooms, 2, "bob", &[PULSE]);
        rooms.handle(1, Message::CreateRoom(settings));
        rooms.handle(2, Message::JoinRoom { room: 1 });
        for ((who, team), assist) in [(1, "Feisar"), (2, "Qirex")].into_iter().zip(picks) {
            rooms.handle(
                who,
                Message::Ready {
                    livery: String::new(),
                    team: team.into(),
                    ready: true,
                    assist,
                },
            );
        }
        rooms.handle(1, Message::Start);
        rooms.tick(0);
        rooms.tick(1000);
        rooms.take_launch().expect("launched").params
    };
    let zone = RoomSettings {
        mode: "zone".into(),
        no_barrel_rolls: true,
        pilot_assist: true,
        zone_target: 200,
        ..settings(PULSE)
    };
    let p = launch_of(zone.clone(), [2, 9]);
    assert!(p.no_barrel_rolls);
    assert_eq!(p.assists, [2, 2], "a level past the last is the last");
    assert_eq!(p.zone_target, 55, "capped at the slider's end");
    let p = launch_of(
        RoomSettings {
            pilot_assist: false,
            weapons: false,
            zone_target: 3,
            ..zone.clone()
        },
        [2, 1],
    );
    assert_eq!(p.assists, [0, 0], "not allowed, nobody flies with it");
    assert_eq!(p.zone_target, 15, "raised to the slider's start");
    let zone_room = zone.clone();
    let p = launch_of(
        RoomSettings {
            mode: "single_race".into(),
            ..zone
        },
        [0, 0],
    );
    assert_eq!(p.zone_target, 0, "only Zone and Zone Battle have one");
    let p = launch_of(
        RoomSettings {
            mode: "zone_battle".into(),
            zone_target: 45,
            ..zone_room
        },
        [0, 0],
    );
    assert_eq!(p.zone_target, 45, "a Zone Battle's target reaches its race");
}

/// The RULES and TARGET picks reach the race from a FURY Eliminator room alone: another mode, or
/// the title's own rules, empties them.
#[test]
fn only_an_eliminator_room_carries_its_rules_and_target() {
    let launched = |mode: &str, rules: &str| {
        let mut rooms = lobby();
        person(&mut rooms, 1, "ann", &[PULSE]);
        person(&mut rooms, 2, "bob", &[PULSE]);
        rooms.handle(
            1,
            Message::CreateRoom(RoomSettings {
                mode: mode.into(),
                eliminator_rules: rules.into(),
                eliminator_score_target: 400,
                eliminator_kill_target: 200,
                max_players: 2,
                ..settings(PULSE)
            }),
        );
        rooms.handle(2, Message::JoinRoom { room: 1 });
        for (who, team) in [(1, "Feisar"), (2, "Qirex")] {
            rooms.handle(
                who,
                Message::Ready {
                    livery: String::new(),
                    team: team.into(),
                    ready: true,
                    assist: 0,
                },
            );
        }
        rooms.handle(1, Message::Start);
        rooms.tick(0);
        rooms.tick(1000);
        rooms.take_launch().map(|launch| launch.params)
    };
    let carried = |mode: &str, rules: &str| {
        let p = launched(mode, rules).expect("launched");
        (p.eliminator_rules, p.eliminator_score_target)
    };
    assert_eq!(carried("eliminator", "fury"), ("fury".into(), 400));
    let kills = |mode: &str, rules: &str| {
        launched(mode, rules)
            .expect("launched")
            .eliminator_kill_target
    };
    assert_eq!(kills("eliminator", ""), MAX_KILL_TARGET, "clamped");
    assert_eq!(kills("eliminator", "fury"), 0);
    assert_eq!(kills("single_race", ""), 0);
    // A title whose own Eliminator ends on a score carries its target with no rule set named.
    assert_eq!(carried("eliminator", ""), (String::new(), 400));
    assert_eq!(carried("eliminator", "native"), (String::new(), 400));
    assert_eq!(carried("single_race", "fury"), (String::new(), 0));
    assert!(
        launched("eliminator", "pro").is_none(),
        "an unknown rule set makes no room"
    );
}

/// A Single Race room's weapons switch reaches the race; no other mode takes it, either way.
#[test]
fn only_a_single_race_room_takes_the_weapons_setting() {
    let launched = |mode: &str, weapons: bool| {
        let mut rooms = lobby();
        person(&mut rooms, 1, "ann", &[PULSE]);
        person(&mut rooms, 2, "bob", &[PULSE]);
        rooms.handle(
            1,
            Message::CreateRoom(RoomSettings {
                mode: mode.into(),
                weapons,
                max_players: 2,
                ..settings(PULSE)
            }),
        );
        rooms.handle(2, Message::JoinRoom { room: 1 });
        for (who, team) in [(1, "Feisar"), (2, "Qirex")] {
            rooms.handle(
                who,
                Message::Ready {
                    livery: String::new(),
                    team: team.into(),
                    ready: true,
                    assist: 0,
                },
            );
        }
        rooms.handle(1, Message::Start);
        rooms.tick(0);
        rooms.tick(1000);
        rooms.take_launch().expect("launched").params.weapons
    };
    assert!(launched("single_race", true));
    assert!(!launched("single_race", false));
    assert!(launched("eliminator", false), "Eliminator is about weapons");
    for mode in ["time_trial", "speed_lap", "zone"] {
        assert!(!launched(mode, true), "{mode} has none");
    }
}

mod after_race;
mod creator;
mod edges;
mod family;
mod not_offered;
mod pool;
mod strangers;
mod tournament;
mod turns;

/// A player-hosted room needs the host's mods installed, on or off, and names one that is not;
/// the server's own rooms still need the same content
/// (`docs/architecture/adr/0103-an-installed-mod-is-enough-to-join-and-the-race-mounts-the-hosts-set.md`).
#[test]
fn a_hosted_room_takes_a_joiner_with_its_mod_installed_and_names_it_to_one_without() {
    let listed = RaceMod {
        hash: [7; 32],
        whole: [7; 32],
        id: "test.mod".into(),
        name: "Test".into(),
        version: "1.0.0".into(),
        ..RaceMod::default()
    };
    let content = overall_hash(std::slice::from_ref(&listed));
    let host = Edition {
        content,
        mods: vec![listed.clone()],
        installed: vec![installed(&listed)],
        runs_code: Vec::new(),
        ..edition(PULSE)
    };
    // Installed and off: nothing on, so the overall hash is that of nothing.
    let off = Edition {
        content: crate::discovery::NO_MODS,
        installed: vec![installed(&listed)],
        runs_code: Vec::new(),
        ..edition(PULSE)
    };
    let without = Edition {
        content: crate::discovery::NO_MODS,
        ..edition(PULSE)
    };
    let mut rooms = lobby();
    rooms.connect(1, "ann", vec![host]).expect("name");
    rooms.connect(2, "off", vec![off]).expect("name");
    rooms.connect(3, "without", vec![without]).expect("name");
    rooms.create_hosted(1, settings(PULSE));
    let room = snapshot(last(&mut rooms, 1)).id;

    let seen = rooms.list(2);
    assert_eq!(seen.len(), 1);
    assert!(seen[0].joinable && seen[0].missing.is_empty());
    // Listed, not joinable, with the mod it lacks.
    let lacking = rooms.list(3);
    assert_eq!(lacking.len(), 1, "{lacking:?}");
    assert!(!lacking[0].joinable);
    assert_eq!(lacking[0].missing, vec![listed.clone()]);
    rooms.handle(2, Message::JoinRoom { room });
    assert_eq!(snapshot(last(&mut rooms, 2)).members.len(), 2);
    rooms.handle(3, Message::JoinRoom { room });
    match last(&mut rooms, 3) {
        Some(Message::Rejected {
            code: Refusal::Content,
            text,
        }) => assert!(text.contains("Test (test.mod) 1.0.0"), "{text}"),
        other => panic!("{other:?}"),
    }

    // A server room without mods takes a person who has one on: the race leaves it out.
    let none = Edition {
        content: crate::discovery::NO_MODS,
        ..edition(PULSE)
    };
    let modded_content = Edition {
        content,
        installed: vec![installed(&listed)],
        runs_code: Vec::new(),
        ..edition(PULSE)
    };
    let mut rooms = Rooms::new(Config {
        titles: vec![none.clone()],
        ..Config::default()
    });
    rooms
        .connect(4, "mods-on", vec![modded_content])
        .expect("name");
    rooms.connect(5, "bea", vec![none]).expect("name");
    rooms.handle(5, Message::CreateRoom(settings(PULSE)));
    let served = snapshot(last(&mut rooms, 5)).id;
    assert!(rooms.list(4).iter().any(|r| r.id == served && r.joinable));
    rooms.handle(4, Message::JoinRoom { room: served });
    assert_eq!(snapshot(last(&mut rooms, 4)).members.len(), 2);
}

mod closing;

/// A client that lacks the room's circuit never readies, and takes a standing ready back
/// (`oag_game`'s `pick_to_send`). The lobby learns nothing else from it: that alone must keep
/// the race from starting.
#[test]
fn a_member_who_does_not_ready_keeps_the_race_from_starting_after_a_circuit_change() {
    let mut rooms = lobby();
    person(&mut rooms, 1, "ann", &[PULSE]);
    person(&mut rooms, 2, "bob", &[PULSE]);
    ready_room(&mut rooms, 1, 2, PULSE);
    rooms.take_outbox();
    // The owner changes the circuit under a ready guest.
    let mut changed = settings(PULSE);
    changed.track = "Data\\Environments\\03_Track\\track.vex".into();
    rooms.handle(1, Message::Edit(changed));
    let now = snapshot(last(&mut rooms, 2));
    assert!(
        now.members.iter().all(|m| !m.ready),
        "the edit clears every ready"
    );
    let ready = |team: &str, ready: bool| Message::Ready {
        livery: String::new(),
        team: team.into(),
        ready,
        assist: 0,
    };
    rooms.handle(1, ready("Feisar", true));
    rooms.handle(1, Message::Start);
    assert_eq!(refusal(last(&mut rooms, 1)), Refusal::NotReady);
    // A ready that crossed the edit, taken back while the start counts down.
    rooms.handle(2, ready("Feisar", true));
    rooms.handle(1, Message::Start);
    rooms.tick(0);
    rooms.handle(2, ready("Feisar", false));
    rooms.tick(10_000);
    assert!(rooms.take_launch().is_none(), "nothing is launched");
}

/// Both are ready, the guest's change of pick not yet seen by the owner's own check: the room
/// still starts no race somebody's install cannot load, and tells each the craft all can fly.
#[test]
fn a_pick_a_member_cannot_fly_holds_start_in_server_and_player_hosted_rooms() {
    for hosted in [false, true] {
        let mut rooms = lobby();
        for (id, name, flies) in [
            (1, "ann", &["Feisar", "Qirex"][..]),
            (2, "bob", &["Feisar", "Qirex", "Harimau"]),
        ] {
            let mut own = edition(PULSE);
            own.flies = flies.iter().map(|s| (*s).to_string()).collect();
            rooms.connect(id, name, vec![own]).expect("a free name");
        }
        if hosted {
            rooms.create_hosted(1, settings(PULSE));
        } else {
            rooms.handle(1, Message::CreateRoom(settings(PULSE)));
        }
        let id = snapshot(last(&mut rooms, 1)).id;
        rooms.handle(2, Message::JoinRoom { room: id });
        for (who, team) in [(1, "Feisar"), (2, "Harimau")] {
            rooms.handle(
                who,
                Message::Ready {
                    livery: String::new(),
                    team: team.into(),
                    ready: true,
                    assist: 0,
                },
            );
        }
        let seen = snapshot(last(&mut rooms, 2));
        assert_eq!(seen.flies, ["Feisar", "Qirex"], "hosted: {hosted}");
        assert!(seen.members.iter().all(|m| m.ready));
        rooms.handle(1, Message::Start);
        match last(&mut rooms, 1) {
            Some(Message::Rejected { code, text }) => {
                assert_eq!(code, Refusal::NotReady, "hosted: {hosted}");
                assert_eq!(text, "waiting for: ann");
            }
            other => panic!("started with a pick ann cannot fly ({hosted}): {other:?}"),
        }
    }
}
