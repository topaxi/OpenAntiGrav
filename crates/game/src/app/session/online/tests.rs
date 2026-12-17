use super::suggested_name;
use crate::settings::Player;

fn player(name: &str) -> Player {
    Player {
        name: name.into(),
        tag: String::new(),
    }
}

#[test]
fn the_lobby_name_question_opens_on_the_stored_player_name() {
    assert_eq!(suggested_name(&player("Zoe-7"), "login"), "zoe-7");
}

#[test]
fn with_no_player_name_the_login_name_is_the_default() {
    assert_eq!(suggested_name(&player(""), "zoe.b"), "zoe.b");
}

#[test]
fn a_login_name_the_lobby_would_refuse_is_not_suggested() {
    assert_eq!(suggested_name(&player(""), "zo\u{eb}"), "");
}

mod hosting {
    use oag_net::link::{Link, Loopback};
    use oag_net::online::client::LobbyClient;
    use oag_net::wire::online::{Member, Message, Phase, RoomSettings, Snapshot};
    use oag_ui_screens::prompt;

    use super::super::host::notice;
    use super::super::*;

    #[test]
    fn the_address_notice_opens_on_no() {
        assert!(!notice(prompt::ConfirmLabels::default()).on_yes());
    }

    /// Online play in a room on a lobby this test plays the server of.
    fn in_a_room() -> (Online, Loopback) {
        let (client, mut server) = Loopback::pair();
        let lobby = LobbyClient::connect(Box::new(client), "ada", &[], "");
        while server.recv_lobby().is_some() {}
        let online = Online {
            step: Step::Room,
            lobby: Some(lobby),
            flow: flow::Flow::new("localhost:1".into(), "ada".into(), Default::default()),
            address: String::new(),
            editions: Vec::new(),
            team: String::new(),
            pick_sent: false,
            asked_list: None,
            notice: None,
            seat_names: Vec::new(),
            offer: None,
            rejoined: false,
            host_wanted: true,
            hosting: Some(
                crate::online::Hosting::open(
                    "unused",
                    0,
                    std::net::Ipv4Addr::LOCALHOST.into(),
                    Default::default(),
                )
                .expect("a port"),
            ),
            parted: None,
            withdrawn: false,
            lobby_peer: None,
            lobby_hash: None,
            key: None,
        };
        (online, server)
    }

    fn sent(server: &mut Loopback) -> Vec<Message> {
        std::iter::from_fn(|| server.recv_lobby())
            .filter_map(Result::ok)
            .collect()
    }

    fn room() -> Message {
        Message::Room(Snapshot {
            id: 3,
            settings: RoomSettings {
                title: "t".into(),
                track: String::new(),
                class: "venom".into(),
                mode: "single_race".into(),
                max_players: 8,
                opponents: false,
                laps: 0,
                no_barrel_rolls: false,
                pilot_assist: true,
                weapons: true,
                zone_target: 0,
                eliminator_rules: String::new(),
                eliminator_score_target: 0,
                eliminator_kill_target: 0,
            },
            members: vec![Member {
                name: "ada".into(),
                team: String::new(),
                ready: false,
                owner: true,
            }],
            phase: Phase::Open,
            note: String::new(),
            board: Default::default(),
            player_hosted: true,
            rematch: false,
        })
    }

    fn welcome() -> Message {
        Message::Welcome {
            token: "token".into(),
            name: "ada".into(),
            titles: Vec::new(),
        }
    }

    #[test]
    fn a_room_that_is_still_hosted_is_not_left() {
        let (mut online, mut server) = in_a_room();
        server.send_lobby(&welcome());
        server.send_lobby(&room());
        online.lobby.as_mut().expect("a lobby").poll().expect("up");
        online.leave_orphaned_room();
        assert!(sent(&mut server).is_empty());
    }

    #[test]
    fn backing_out_while_the_port_is_checked_sends_no_leave_and_leaves_the_late_room() {
        let (mut online, mut server) = in_a_room();
        online.leave_room();
        assert!(online.hosting.is_none(), "the port closes");
        assert!(
            sent(&mut server).is_empty(),
            "a leave with no room is refused as \"you are not in a room\""
        );
        server.send_lobby(&welcome());
        server.send_lobby(&room());
        online.lobby.as_mut().expect("a lobby").poll().expect("up");
        online.leave_orphaned_room();
        assert!(matches!(sent(&mut server)[..], [Message::Leave]));
        assert!(online.lobby.as_ref().is_some_and(|l| l.room.is_none()));
    }

    #[test]
    fn backing_out_of_a_listed_room_leaves_it() {
        let (mut online, mut server) = in_a_room();
        server.send_lobby(&room());
        online.lobby.as_mut().expect("a lobby").poll().expect("up");
        online.leave_room();
        assert!(matches!(sent(&mut server)[..], [Message::Leave]));
        assert!(!online.withdrawn);
    }
}
