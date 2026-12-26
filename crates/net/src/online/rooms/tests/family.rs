//! Rooms of the HD family: who sees one, who may sit in it, and which image its race loads.

use super::*;

const VITA: &str = "Wipeout 2048";
const OMEGA: &str = "Wipeout: Omega Collection";
const HD_TRACK: &str = r"Data\Environments\01_Vineta_K\track.vex";
const VITA_TRACK: &str = r"Data\art\published\DLC1\environments\Vineta_K\track.vex";
const OWN_2048_SHIP: &str = r"Feisar2048\3";

type Change = Box<dyn Fn(&mut RoomSettings)>;

/// An install of `title`: of HD's family where `packs`, with that title's platform.
fn machine(title: &str, packs: bool) -> Edition {
    let platform = match title {
        VITA => "Vita",
        HD => "PS3",
        _ => "PSP",
    };
    let family = if packs && (title == HD || title == VITA) {
        "hd-fury"
    } else {
        ""
    };
    Edition {
        platform: platform.into(),
        family: family.into(),
        ..edition(title)
    }
}

/// A server with an image of each of `images`.
fn server(images: &[&str]) -> Rooms {
    Rooms::new(Config {
        titles: images.iter().map(|t| machine(t, true)).collect(),
        kin: oag_source::title::ALL.to_vec(),
        countdown_ms: 1_000,
        ..Config::default()
    })
}

fn join_lobby(rooms: &mut Rooms, id: ClientId, name: &str, edition: Edition) {
    rooms.connect(id, name, vec![edition]).expect("connects");
}

fn family_settings(title: &str) -> RoomSettings {
    RoomSettings {
        track: if title == VITA { VITA_TRACK } else { HD_TRACK }.into(),
        class: "RAPIER".into(),
        max_players: 4,
        pilot_assist: true,
        ..settings(title)
    }
}

fn pick(rooms: &mut Rooms, who: ClientId, team: &str) -> Option<Message> {
    rooms.handle(
        who,
        Message::Ready {
            livery: String::new(),
            team: team.into(),
            ready: true,
            assist: 1,
        },
    );
    last(rooms, who)
}

fn open_room(rooms: &mut Rooms, owner: ClientId, title: &str, team: &str) -> u32 {
    rooms.handle(owner, Message::CreateRoom(family_settings(title)));
    let id = snapshot(last(rooms, owner)).id;
    pick(rooms, owner, team);
    id
}

fn launch(rooms: &mut Rooms, owner: ClientId) -> Launch {
    rooms.handle(owner, Message::Start);
    rooms.tick(0);
    rooms.tick(5_000);
    rooms.take_launch().unwrap_or_else(|| {
        panic!("no launch: {:?}", last(rooms, owner));
    })
}

#[test]
fn a_server_with_one_image_runs_the_others_room_as_a_mixed_race() {
    for (image, creator) in [(HD, VITA), (VITA, HD)] {
        let mut rooms = server(&[image]);
        join_lobby(&mut rooms, 1, "owner", machine(creator, true));
        join_lobby(&mut rooms, 2, "guest", machine(image, true));
        let id = open_room(&mut rooms, 1, creator, "Assegai");
        let listed = rooms.list(2);
        let row = listed.iter().find(|r| r.id == id).expect("listed");
        assert!(row.joinable, "{creator} on {image}: {row:?}");
        assert_eq!(row.family, "hd-fury");
        assert_eq!(row.circuit, "vineta_k/track.vex");
        rooms.handle(2, Message::JoinRoom { room: id });
        pick(&mut rooms, 2, "Qirex");
        let launch = launch(&mut rooms, 1);
        assert_eq!(launch.params.title, image, "the image the server has");
        assert_eq!(launch.params.family, "hd-fury");
        assert_eq!(launch.params.track, "vineta_k/track.vex");
        assert_eq!(launch.params.assists, [0, 0], "off in a mixed room");
    }
}

#[test]
fn an_eliminator_room_is_open_to_both_on_its_target() {
    for (image, creator) in [(HD, VITA), (VITA, HD)] {
        let mut rooms = server(&[image]);
        join_lobby(&mut rooms, 1, "owner", machine(creator, true));
        join_lobby(&mut rooms, 2, "guest", machine(image, true));
        let mut settings = family_settings(creator);
        settings.mode = "eliminator".into();
        settings.eliminator_score_target = 400;
        rooms.handle(1, Message::CreateRoom(settings));
        let id = snapshot(last(&mut rooms, 1)).id;
        pick(&mut rooms, 1, "Assegai");
        let row = rooms
            .list(2)
            .into_iter()
            .find(|r| r.id == id)
            .expect("listed");
        assert!(row.joinable, "{creator} on {image}: {row:?}");
        rooms.handle(2, Message::JoinRoom { room: id });
        pick(&mut rooms, 2, "Qirex");
        let launch = launch(&mut rooms, 1);
        assert_eq!(launch.params.family, "hd-fury");
        assert_eq!(launch.params.mode, "eliminator");
        assert_eq!(launch.params.eliminator_score_target, 400);
    }
}

#[test]
fn a_room_of_one_title_is_raced_as_before() {
    for title in [HD, VITA] {
        let mut rooms = server(&[HD, VITA]);
        join_lobby(&mut rooms, 1, "owner", machine(title, true));
        join_lobby(&mut rooms, 2, "guest", machine(title, true));
        let id = open_room(&mut rooms, 1, title, "Assegai");
        rooms.handle(2, Message::JoinRoom { room: id });
        pick(&mut rooms, 2, "Qirex");
        let launch = launch(&mut rooms, 1);
        assert_eq!(launch.params.title, title);
        assert_eq!(launch.params.family, "");
        assert_eq!(launch.params.track, family_settings(title).track);
        assert_eq!(launch.params.assists, [1, 1]);
    }
}

#[test]
fn with_both_images_a_mixed_room_loads_the_owners_title() {
    let mut rooms = server(&[HD, VITA]);
    join_lobby(&mut rooms, 1, "vita", machine(VITA, true));
    join_lobby(&mut rooms, 2, "hd", machine(HD, true));
    let id = open_room(&mut rooms, 1, VITA, "Assegai");
    rooms.handle(2, Message::JoinRoom { room: id });
    pick(&mut rooms, 2, "Qirex");
    let launch = launch(&mut rooms, 1);
    assert_eq!(launch.params.title, VITA);
    assert_eq!(launch.params.family, "hd-fury");
}

#[test]
fn a_2048_room_stays_shut_to_hd_until_its_owner_flies_an_hd_craft() {
    let mut rooms = server(&[HD, VITA]);
    join_lobby(&mut rooms, 1, "vita", machine(VITA, true));
    join_lobby(&mut rooms, 2, "hd", machine(HD, true));
    rooms.handle(1, Message::CreateRoom(family_settings(VITA)));
    let id = snapshot(last(&mut rooms, 1)).id;
    assert!(rooms.list(2).is_empty(), "no pick yet");
    pick(&mut rooms, 1, OWN_2048_SHIP);
    assert!(rooms.list(2).is_empty(), "2048's own craft");
    pick(&mut rooms, 1, "Assegai");
    assert_eq!(rooms.list(2).len(), 1);
    rooms.handle(2, Message::JoinRoom { room: id });
    rooms.take_outbox();
    assert_eq!(
        refusal(pick(&mut rooms, 1, OWN_2048_SHIP)),
        Refusal::FamilyOnly,
        "the HD player in the room cannot fly beside it"
    );
}

#[test]
fn an_open_room_takes_only_family_craft_from_its_guests() {
    let mut rooms = server(&[HD, VITA]);
    join_lobby(&mut rooms, 1, "owner", machine(VITA, true));
    join_lobby(&mut rooms, 2, "guest", machine(VITA, true));
    let id = open_room(&mut rooms, 1, VITA, "Assegai");
    rooms.handle(2, Message::JoinRoom { room: id });
    rooms.take_outbox();
    assert_eq!(
        refusal(pick(&mut rooms, 2, OWN_2048_SHIP)),
        Refusal::FamilyOnly
    );
}

#[test]
fn what_keeps_a_room_to_its_own_title() {
    let cases: [(&str, Change); 4] = [
        ("a mode", Box::new(|s| s.mode = "time_trial".into())),
        ("Zone", Box::new(|s| s.mode = "zone".into())),
        ("a class", Box::new(|s| s.class = "A_CLASS".into())),
        (
            "a circuit",
            Box::new(|s| s.track = r"Data\Environments\Somewhere\track.vex".into()),
        ),
    ];
    for (what, change) in cases {
        let mut rooms = server(&[HD]);
        join_lobby(&mut rooms, 1, "vita", machine(VITA, true));
        let mut settings = family_settings(VITA);
        change(&mut settings);
        rooms.handle(1, Message::CreateRoom(settings));
        assert_eq!(
            refusal(last(&mut rooms, 1)),
            Refusal::FamilyOnly,
            "{what} the family does not share"
        );
    }
    let mut rooms = server(&[HD]);
    let mut modded = machine(VITA, true);
    modded.mods = vec![RaceMod {
        id: "a.mod".into(),
        ..RaceMod::default()
    }];
    join_lobby(&mut rooms, 1, "vita", modded);
    rooms.handle(1, Message::CreateRoom(family_settings(VITA)));
    assert_eq!(refusal(last(&mut rooms, 1)), Refusal::FamilyOnly, "a mod");
}

#[test]
fn a_2048_without_the_packs_sees_the_room_and_is_told_why_not() {
    let mut rooms = server(&[HD, VITA]);
    join_lobby(&mut rooms, 1, "hd", machine(HD, true));
    join_lobby(&mut rooms, 2, "bare", machine(VITA, false));
    let id = open_room(&mut rooms, 1, HD, "Assegai");
    let listed = rooms.list(2);
    assert_eq!(listed.len(), 1);
    assert!(!listed[0].joinable);
    assert_eq!(listed[0].family, "hd-fury");
    rooms.take_outbox();
    rooms.handle(2, Message::JoinRoom { room: id });
    assert_eq!(refusal(last(&mut rooms, 2)), Refusal::LacksContent);
}

#[test]
fn a_family_is_believed_only_of_the_title_that_names_it() {
    let mut rooms = server(&[HD]);
    join_lobby(&mut rooms, 1, "hd", machine(HD, true));
    let mut forger = machine(OMEGA, false);
    forger.family = "hd-fury".into();
    join_lobby(&mut rooms, 2, "omega", forger);
    let mut liar = machine(VITA, false);
    liar.family = "hd-fury".into();
    let id = open_room(&mut rooms, 1, HD, "Assegai");
    assert!(rooms.list(2).is_empty(), "Omega is not part of the pair");
    rooms.take_outbox();
    rooms.handle(2, Message::JoinRoom { room: id });
    assert_eq!(refusal(last(&mut rooms, 2)), Refusal::Content);
    rooms.handle(2, Message::CreateRoom(family_settings(HD)));
    assert_eq!(refusal(last(&mut rooms, 2)), Refusal::Content);
}

#[test]
fn another_build_of_the_familys_other_title_is_refused_at_the_hello() {
    let mut rooms = server(&[HD]);
    let mut old = machine(VITA, true);
    old.build = "0.0 (old)".into();
    assert_eq!(
        rooms
            .connect(1, "vita", vec![old])
            .map_err(|(code, _)| code),
        Err(Refusal::Version)
    );
}

#[test]
fn a_server_with_neither_title_refuses_the_room() {
    let mut rooms = server(&[PULSE]);
    join_lobby(&mut rooms, 1, "vita", machine(VITA, true));
    rooms.handle(1, Message::CreateRoom(family_settings(VITA)));
    assert_eq!(refusal(last(&mut rooms, 1)), Refusal::BadSettings);
}

/// A server lists the craft of the discs it holds, and a family ship may be in none of them.
#[test]
fn a_family_ship_is_taken_in_a_shared_room_though_the_servers_list_has_none() {
    let mut rooms = Rooms::new(Config {
        titles: vec![machine(VITA, true)],
        kin: oag_source::title::ALL.to_vec(),
        countdown_ms: 1_000,
        offered: vec![crate::online::rooms::offered::Offered {
            title: VITA.into(),
            teams: vec![OWN_2048_SHIP.into()],
            tracks: vec![VITA_TRACK.into()],
            classes: vec!["RAPIER".into()],
            absent: Vec::new(),
            modes: vec!["single_race".into()],
            class_rules: &[],
        }],
        ..Config::default()
    });
    join_lobby(&mut rooms, 1, "owner", machine(VITA, true));
    rooms.handle(1, Message::CreateRoom(family_settings(VITA)));
    let shown = snapshot(pick(&mut rooms, 1, "Assegai"));
    assert_eq!(shown.members[0].team, "Assegai", "{shown:?}");
}

/// A variant the running image does not ship cannot be loaded, however much the family flies it.
#[test]
fn a_family_ship_the_servers_image_lacks_is_refused() {
    let mut rooms = Rooms::new(Config {
        titles: vec![machine(HD, true)],
        kin: oag_source::title::ALL.to_vec(),
        countdown_ms: 1_000,
        offered: vec![crate::online::rooms::offered::Offered {
            title: HD.into(),
            teams: vec!["Feisar".into()],
            tracks: vec![HD_TRACK.into()],
            classes: vec!["RAPIER".into()],
            absent: vec!["Feisar_c1".into()],
            modes: vec!["single_race".into()],
            class_rules: &[],
        }],
        ..Config::default()
    });
    join_lobby(&mut rooms, 1, "owner", machine(HD, true));
    rooms.handle(1, Message::CreateRoom(family_settings(HD)));
    assert_eq!(
        refusal(pick(&mut rooms, 1, "Feisar_c1")),
        Refusal::BadSettings
    );
    let shown = snapshot(pick(&mut rooms, 1, "Feisar"));
    assert_eq!(shown.members[0].team, "Feisar", "{shown:?}");
}
