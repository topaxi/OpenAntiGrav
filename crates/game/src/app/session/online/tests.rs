use super::suggested_name;

#[test]
fn a_login_name_is_suggested_as_a_player_name() {
    assert_eq!(suggested_name("Zoe.B"), "zoeb");
    assert_eq!(suggested_name("zoë"), "zoe");
}

mod hosting {
    use oag_net::link::{Link, Loopback};
    use oag_net::online::client::LobbyClient;
    use oag_net::wire::online::{Member, Message, Phase, Refusal, RoomSettings, Snapshot};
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
            flow: flow::Flow::new(
                "localhost:1".into(),
                "ada".into(),
                "ada".into(),
                Default::default(),
            ),
            address: String::new(),
            editions: Vec::new(),
            team: String::new(),
            pick_sent: None,
            back_from_race: false,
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

    fn refused(online: &mut Online, server: &mut Loopback, code: Refusal) {
        server.send_lobby(&Message::Rejected {
            code,
            text: "the lobby's words".into(),
        });
        online.lobby.as_mut().expect("a lobby").poll().expect("up");
    }

    /// Each way a lobby refuses a host: the port check (which names the port), a full lobby, a
    /// ban and a title it does not race. All end on the ONLINE page with the hosting port shut.
    #[test]
    fn a_refused_offer_is_said_and_closes_the_hosting_port() {
        for code in [
            Refusal::Unreachable,
            Refusal::Full,
            Refusal::Banned,
            Refusal::NotOffered,
        ] {
            let (mut online, mut server) = in_a_room();
            let port = online.hosting.as_ref().expect("hosting").port();
            refused(&mut online, &mut server, code);
            let said = online.take_refusal().expect("a refusal to say");
            assert_eq!((said.0, said.2), (code, Some(port)));
            online.settle_refusal();
            assert!(matches!(online.step, Step::Hub), "{code:?}");
            assert!(online.hosting.is_none(), "{code:?}");
        }
    }

    #[test]
    fn a_refused_join_goes_back_to_the_list() {
        let (mut online, mut server) = in_a_room();
        online.hosting = None;
        refused(&mut online, &mut server, Refusal::Full);
        assert!(online.take_refusal().is_some());
        online.settle_refusal();
        assert!(matches!(online.step, Step::List));
    }

    #[test]
    fn only_the_withdrawn_offers_port_check_is_swallowed() {
        let (mut online, mut server) = in_a_room();
        online.leave_room();
        refused(&mut online, &mut server, Refusal::Unreachable);
        assert!(online.take_refusal().is_none());
        refused(&mut online, &mut server, Refusal::Unreachable);
        assert!(online.take_refusal().is_some(), "the next one is said");
    }

    #[test]
    fn a_refusal_that_is_not_the_port_check_is_said_after_backing_out() {
        let (mut online, mut server) = in_a_room();
        online.leave_room();
        refused(&mut online, &mut server, Refusal::Full);
        assert!(online.take_refusal().is_some());
    }

    #[test]
    fn a_lost_lobby_is_reported_once_and_dropped() {
        let (client, server) = Loopback::pair();
        let cutter = client.cutter();
        let (mut online, _) = in_a_room();
        online.lobby = Some(LobbyClient::connect(Box::new(client), "ada", &[], ""));
        assert!(online.take_loss().is_none(), "the link is up");
        cutter.cut();
        assert!(online.take_loss().is_some());
        assert!(online.lobby.is_none());
        assert!(online.take_loss().is_none());
        drop(server);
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

    /// A room on `track` as `ada`, not the owner, reads it.
    fn joined(online: &mut Online, server: &mut Loopback, track: &str, ready: bool) {
        let Message::Room(mut snapshot) = room() else {
            unreachable!()
        };
        snapshot.player_hosted = false;
        snapshot.settings.track = track.into();
        snapshot.members[0].ready = ready;
        server.send_lobby(&welcome());
        server.send_lobby(&Message::Room(snapshot));
        online.lobby.as_mut().expect("a lobby").poll().expect("up");
    }

    const HELD: &str = r"Data\Environments\Talons_Junction\track.vex";
    const NOT_HELD: &str = r"Data\Environments\Modesto_Heights\track.vex";

    fn held() -> crate::online_screen::Held {
        crate::online_screen::Held::new([HELD], vec!["Triakis_c1".into()])
    }

    #[test]
    fn a_circuit_this_install_has_is_readied_for_and_one_it_lacks_is_not() {
        for (track, readied) in [(HELD, true), ("", true), (NOT_HELD, false)] {
            let (mut online, mut server) = in_a_room();
            online.team = "Feisar".into();
            joined(&mut online, &mut server, track, false);
            online.send_pick(&held(), Default::default());
            online.send_pick(&held(), Default::default());
            let ready = sent(&mut server)
                .iter()
                .filter(|m| matches!(m, Message::Ready { ready: true, .. }))
                .count();
            assert_eq!(ready, usize::from(readied), "{track}");
        }
    }

    #[test]
    fn a_ready_standing_for_a_circuit_this_install_lacks_is_taken_back_once() {
        let (mut online, mut server) = in_a_room();
        online.team = "Feisar".into();
        joined(&mut online, &mut server, NOT_HELD, true);
        online.send_pick(&held(), Default::default());
        online.send_pick(&held(), Default::default());
        assert!(matches!(
            sent(&mut server)[..],
            [Message::Ready { ready: false, .. }]
        ));
    }

    #[test]
    fn race_again_is_not_asked_of_a_circuit_this_install_lacks() {
        for (track, asked) in [(HELD, 1), (NOT_HELD, 0)] {
            let (mut online, mut server) = in_a_room();
            joined(&mut online, &mut server, track, false);
            online.rematch(&held());
            assert_eq!(sent(&mut server).len(), asked, "{track}");
        }
    }

    /// A Fury variant plain HD does not ship, flown by another person or picked here.
    #[test]
    fn a_ship_this_install_lacks_holds_the_ready_back_whoever_picked_it() {
        for (mine, theirs, readied) in [
            ("Feisar", "Triakis", true),
            ("Feisar", "triakis_C1", false),
            ("Triakis_c1", "Triakis", false),
        ] {
            let (mut online, mut server) = in_a_room();
            online.team = mine.into();
            let Message::Room(mut snapshot) = room() else {
                unreachable!()
            };
            snapshot.members.push(Member {
                name: "bob".into(),
                team: theirs.into(),
                ready: true,
                owner: false,
            });
            server.send_lobby(&welcome());
            server.send_lobby(&Message::Room(snapshot));
            online.lobby.as_mut().expect("a lobby").poll().expect("up");
            online.send_pick(&held(), Default::default());
            assert_eq!(!sent(&mut server).is_empty(), readied, "{mine} {theirs}");
        }
    }

    #[test]
    fn the_ready_goes_and_comes_back_as_another_persons_ship_changes() {
        let (mut online, mut server) = in_a_room();
        online.team = "Feisar".into();
        server.send_lobby(&welcome());
        for (theirs, ready) in [("triakis_c1", false), ("Triakis", true)] {
            // ada is ready, bob switches to a ship she lacks, then back; her own taking
            // back arrives in the same update as his switch.
            let Message::Room(mut snapshot) = room() else {
                unreachable!()
            };
            snapshot.members[0].ready = !ready;
            snapshot.members.push(Member {
                name: "bob".into(),
                team: theirs.into(),
                ready: true,
                owner: false,
            });
            server.send_lobby(&Message::Room(snapshot));
            online.lobby.as_mut().expect("a lobby").poll().expect("up");
            online.send_pick(&held(), Default::default());
            let said = sent(&mut server);
            assert!(
                matches!(said[..], [Message::Ready { ready: sent, .. }] if sent == ready),
                "{theirs}: {said:?}"
            );
        }
    }

    /// The line under the title of the room `phase` shows `ada`.
    fn hint(online: &mut Online, server: &mut Loopback, phase: Phase) -> String {
        let Message::Room(mut snapshot) = room() else {
            unreachable!()
        };
        snapshot.phase = phase;
        server.send_lobby(&welcome());
        server.send_lobby(&Message::Room(snapshot));
        online.lobby.as_mut().expect("a lobby").poll().expect("up");
        let (room, viewer) = online.room_view(&held()).expect("in a room");
        let strings = oag_ui::language::StringTable::from_xml("<Strings/>");
        crate::online_screen::room_hint(&room, viewer, &strings)
    }

    #[test]
    fn the_room_says_the_race_runs_only_to_somebody_back_from_it() {
        let (mut online, mut server) = in_a_room();
        let say = |online: &mut Online, server: &mut Loopback, phase| hint(online, server, phase);
        assert_eq!(
            say(&mut online, &mut server, Phase::Racing),
            "THE RACE IS STARTING",
            "their own race is still loading"
        );
        online.return_from_race(None);
        assert_eq!(
            say(&mut online, &mut server, Phase::Racing),
            "THE RACE IS RUNNING"
        );
        assert_eq!(
            say(&mut online, &mut server, Phase::Open),
            "PRESS START WHEN EVERYONE IS READY"
        );
        assert_eq!(
            say(&mut online, &mut server, Phase::Racing),
            "THE RACE IS STARTING",
            "the next race"
        );
    }
}
