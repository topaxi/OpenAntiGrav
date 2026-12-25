//! What a stranger's client sends: names, ships, circuits and a list of mods the lobby would
//! not itself offer.

use super::*;
use crate::online::rooms::offered::{Offered, host_board, host_note};
use crate::wire::board::{Board, BoardRow};

fn offering() -> Rooms {
    Rooms::new(Config {
        titles: vec![edition(PULSE), edition(HD)],
        offered: vec![
            Offered {
                title: PULSE.into(),
                tracks: vec![r"Data\Tracks\01_Track".into()],
                classes: vec!["VENOM".into(), "FLASH".into()],
                teams: vec!["Feisar".into(), "Qirex".into()],
                absent: Vec::new(),
                modes: vec!["single_race".into()],
                class_rules: &[],
            },
            Offered {
                title: HD.into(),
                tracks: vec!["sol2".into()],
                classes: vec!["VENOM".into()],
                teams: vec!["Triakis".into()],
                absent: Vec::new(),
                modes: vec!["single_race".into()],
                class_rules: &[],
            },
        ],
        ..Config::default()
    })
}

fn offered_settings(title: &str) -> RoomSettings {
    RoomSettings {
        track: String::new(),
        ..settings(title)
    }
}

fn ready(rooms: &mut Rooms, who: ClientId, team: &str, ready: bool) -> Option<Message> {
    rooms.handle(
        who,
        Message::Ready {
            livery: String::new(),
            team: team.into(),
            ready,
            assist: 0,
        },
    );
    last(rooms, who)
}

#[test]
fn a_name_outside_the_set_is_refused_and_two_that_read_alike_are_one() {
    let mut rooms = offering();
    for bad in [
        "",
        "   ",
        "...",
        "a\u{0}b",
        "a\nb",
        "a\u{202e}b",
        "a\u{200b}b",
        "a\u{3000}b",
        "\u{3164}",
        "Аnn",
        "ann<b>",
        &"x".repeat(25),
    ] {
        let refused = rooms.connect(1, bad, vec![]);
        assert_eq!(
            refused.map_err(|(code, _)| code),
            Err(Refusal::BadName),
            "{bad:?}"
        );
    }
    rooms.connect(1, "  Ann Lee ", vec![]).expect("a name");
    assert_eq!(rooms.name(1), Some("Ann Lee"), "the blanks around it go");
    for same in ["ann lee", "ANN   LEE"] {
        assert!(rooms.connect(2, same, vec![]).is_err(), "{same:?}");
    }
    for fine in ["o.smith", "x_1", "a-b", "annlee"] {
        let id = 3 + ClientId::try_from(fine.len()).expect("small");
        assert!(rooms.connect(id, fine, vec![]).is_ok(), "{fine:?}");
    }
}

#[test]
fn a_ship_the_title_lacks_is_refused_ready_or_not() {
    let mut rooms = offering();
    person(&mut rooms, 1, "ann", &[PULSE]);
    rooms.handle(1, Message::CreateRoom(offered_settings(PULSE)));
    rooms.take_outbox();
    for (team, on) in [
        ("Triakis", true),
        ("Triakis", false),
        (&*"F".repeat(5000), true),
    ] {
        assert_eq!(
            refusal(ready(&mut rooms, 1, team, on)),
            Refusal::BadSettings
        );
    }
    let room = snapshot(ready(&mut rooms, 1, "feisar", true));
    assert!(room.members[0].ready && room.members[0].team == "feisar");
}

#[test]
fn a_circuit_or_class_the_server_lacks_is_refused_and_its_own_spellings_are_not() {
    let mut rooms = offering();
    person(&mut rooms, 1, "ann", &[PULSE]);
    for (track, class) in [
        ("sol2", "VENOM"),
        ("/etc/passwd", "VENOM"),
        ("01_Track", "VENOM"),
        ("", "PHANTOM"),
        ("", ""),
    ] {
        let settings = RoomSettings {
            track: track.into(),
            class: class.into(),
            ..offered_settings(PULSE)
        };
        rooms.handle(1, Message::CreateRoom(settings));
        assert_eq!(
            refusal(last(&mut rooms, 1)),
            Refusal::BadSettings,
            "{track:?} {class:?}"
        );
    }
    let settings = RoomSettings {
        track: "data/tracks/01_track".into(),
        class: "venom".into(),
        ..offered_settings(PULSE)
    };
    rooms.handle(1, Message::CreateRoom(settings));
    snapshot(last(&mut rooms, 1));
}

#[test]
fn a_mode_the_servers_title_lacks_is_refused() {
    let mut rooms = offering();
    person(&mut rooms, 1, "ann", &[PULSE]);
    let settings = RoomSettings {
        mode: "eliminator".into(),
        ..offered_settings(PULSE)
    };
    rooms.handle(1, Message::CreateRoom(settings));
    assert_eq!(refusal(last(&mut rooms, 1)), Refusal::BadSettings);
}

#[test]
fn a_room_whose_title_changes_keeps_no_ship_from_the_old_one() {
    let mut rooms = offering();
    person(&mut rooms, 1, "ann", &[PULSE, HD]);
    rooms.handle(1, Message::CreateRoom(offered_settings(PULSE)));
    rooms.take_outbox();
    ready(&mut rooms, 1, "Feisar", true);
    rooms.handle(1, Message::Edit(offered_settings(HD)));
    let room = snapshot(last(&mut rooms, 1));
    assert_eq!(room.members[0].team, "", "a rematch would carry it over");
}

#[test]
fn a_hello_too_large_or_hiding_text_in_a_mod_is_refused() {
    let hidden = RaceMod {
        hash: [1; 32],
        whole: [1; 32],
        picks: Vec::new(),
        id: "a".into(),
        name: "a\u{202e}b".into(),
        version: "1".into(),
        authors: Vec::new(),
        repository: String::new(),
    };
    let long = RaceMod {
        name: "n".repeat(4000),
        ..hidden.clone()
    };
    let lists = [
        vec![edition(PULSE); 40],
        vec![edition(&"t".repeat(5000))],
        vec![Edition {
            mods: vec![hidden],
            ..edition(PULSE)
        }],
        vec![Edition {
            mods: vec![long],
            ..edition(PULSE)
        }],
    ];
    let mut rooms = offering();
    for titles in lists {
        assert!(rooms.connect(1, "ann", titles).is_err());
    }
}

#[test]
fn a_host_reason_and_board_are_cut_to_what_a_room_shows() {
    assert_eq!(
        host_note("/home/eve/games/pulse.chd: no such file"),
        "the host's race ended"
    );
    assert_eq!(host_note(r"C:\games\pulse.chd"), "the host's race ended");
    let note = host_note(&format!("a\nb\u{202e}{}", "x".repeat(60_000)));
    assert!(note.starts_with("abx") && note.chars().count() == 120);
    let row = |name: &str| BoardRow {
        leg_points: 0,
        total_points: 0,
        place: 1,
        slot: 0,
        name: name.into(),
        laps: 0,
        finish_ticks: None,
        best_lap_ticks: None,
        eliminations: 0,
    };
    let mut rows = vec![row(&"n".repeat(60_000)); 200];
    rows[1] = row("ann");
    let board = host_board(Board { rows });
    assert_eq!(board.rows.len(), oag_gameplay::MAX_PLAYERS);
    assert_eq!((&*board.rows[0].name, &*board.rows[1].name), ("?", "ann"));
}

#[test]
fn a_room_list_never_outgrows_one_message() {
    let big = RaceMod {
        hash: [1; 32],
        whole: [1; 32],
        picks: vec![(0, 0); 255],
        id: "i".repeat(128),
        name: "n".repeat(128),
        version: "v".repeat(128),
        authors: vec!["a".repeat(128); 8],
        repository: "r".repeat(128),
    };
    let mods: Vec<RaceMod> = (0..32)
        .map(|n| RaceMod {
            hash: [n; 32],
            whole: [n; 32],
            ..big.clone()
        })
        .collect();
    let content = overall_hash(&mods);
    let mut rooms = offering();
    for id in 1..=8 {
        let host = Edition {
            content,
            mods: mods.clone(),
            installed: mods.iter().map(installed).collect(),
            ..edition(PULSE)
        };
        rooms
            .connect(id, &format!("host{id}"), vec![host])
            .expect("a name");
        rooms.create_hosted(id, offered_settings(PULSE));
    }
    person(&mut rooms, 20, "bob", &[PULSE]);
    rooms.take_outbox();
    rooms.handle(20, Message::ListRooms);
    let message = last(&mut rooms, 20).expect("a list");
    assert!(message.encode().len() <= 192 << 10);
    assert!(matches!(message, Message::Rooms(list) if !list.is_empty()));
}

/// A circuit its title's race box refuses in a slow class is refused of a room, as its first
/// circuit and as a Tournament's later one, and taken in the classes the title opens it in.
#[test]
fn a_room_holds_to_the_classes_its_title_races_a_circuit_in() {
    let ruled = |title: &&oag_title::Title| !title.race.class_rules.is_empty();
    let omega = (oag_source::title::ALL.into_iter().find(ruled)).expect("Omega has the rule");
    const SOL: &str = "data/environments2048/sol/track.vex";
    const MALL: &str = "data/environments2048/mall/track.vex";
    let mut rooms = Rooms::new(Config {
        titles: vec![edition(omega.name)],
        offered: vec![Offered {
            title: omega.name.into(),
            tracks: vec![SOL.into(), MALL.into()],
            classes: vec!["RAPIER".into(), "PHANTOM".into()],
            teams: vec!["Feisar".into()],
            absent: Vec::new(),
            modes: vec!["single_race".into(), "tournament".into()],
            class_rules: omega.race.class_rules,
        }],
        ..Config::default()
    });
    person(&mut rooms, 1, "ann", &[omega.name]);
    let race = |track: &str, class: &str| RoomSettings {
        track: track.into(),
        class: class.into(),
        ..offered_settings(omega.name)
    };
    let vet = |rooms: &Rooms, settings: &RoomSettings| rooms.vet_circuit(settings, false).is_ok();
    assert!(!vet(&rooms, &race(SOL, "RAPIER")));
    assert!(vet(&rooms, &race(SOL, "PHANTOM")));
    assert!(vet(&rooms, &race(MALL, "RAPIER")));
    let mut legs = RoomSettings {
        mode: "tournament".into(),
        legs: vec![SOL.into()],
        ..race(MALL, "RAPIER")
    };
    assert!(rooms.vet_legs(1, &mut legs, false).is_err());
    rooms.handle(1, Message::CreateRoom(race(SOL, "RAPIER")));
    assert_eq!(refusal(last(&mut rooms, 1)), Refusal::BadSettings);
}

#[test]
fn a_ship_select_pick_of_a_team_variant_is_taken_and_an_unknown_one_is_not() {
    let offer = crate::extract::Offer {
        title: HD,
        platform: "PS3".into(),
        serial: None,
        tracks: vec!["sol2".into()],
        zone_tracks: Vec::new(),
        teams: vec!["Triakis".into()],
        team_variants: oag_source::title::ALL
            .into_iter()
            .find(|title| title.name == HD)
            .and_then(|title| title.race.team_variants),
        guest_variants: None,
        absent_variants: Vec::new(),
        pool: Vec::new(),
        classes: vec!["VENOM".into()],
        modes: vec![oag_race::Mode::SingleRace],
        class_rules: &[],
    };
    let mut rooms = Rooms::new(Config {
        titles: vec![edition(HD)],
        offered: vec![offer.clone().into_offered()],
        ..Config::default()
    });
    let planned: Vec<String> = crate::extract::plan(&offer)
        .into_iter()
        .map(|planned| planned.params.team)
        .collect();
    for team in ["Triakis_c1", "Triakis_n1"] {
        assert!(
            planned.iter().any(|t| t == team),
            "the extraction holds {team}: {planned:?}"
        );
    }
    rooms
        .connect(1, "Ann", vec![edition(HD)])
        .expect("connected");
    rooms.handle(1, Message::CreateRoom(offered_settings(HD)));
    for team in ["Triakis", "Triakis_c1", "Triakis_n1"] {
        let answer = ready(&mut rooms, 1, team, true);
        assert!(
            !matches!(answer, Some(Message::Rejected { .. })),
            "{team}: {answer:?}"
        );
    }
    for team in ["Triakis_zz", "Feisar_c1", "c1"] {
        let answer = ready(&mut rooms, 1, team, true);
        assert!(
            matches!(answer, Some(Message::Rejected { .. })),
            "{team}: {answer:?}"
        );
    }
}
