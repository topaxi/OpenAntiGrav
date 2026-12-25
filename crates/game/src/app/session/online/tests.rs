use super::suggested_name;

#[test]
fn a_login_name_is_suggested_as_a_player_name() {
    assert_eq!(suggested_name("Zoe.B"), "zoeb");
    assert_eq!(suggested_name("zoë"), "zoe");
}

mod hosting {
    use oag_net::link::{Link, Loopback};
    use oag_net::online::client::LobbyClient;
    use oag_net::online::hostkey::PlayerKey;
    use oag_net::online::race_proc::ThreadRunner;
    use oag_net::online::server::{Config, Server};
    use oag_net::wire::online::{Edition, Member, Message, Phase, Refusal, RoomSettings, Snapshot};
    use oag_net::wt::Trust;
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
            livery: String::new(),
            pick_sent: None,
            repick: false,
            back_from_race: false,
            asked_list: None,
            unshown: false,
            mode_opened: false,
            notice: None,
            seat_names: Vec::new(),
            player_hosted_race: false,
            offer: None,
            rejoined: false,
            host_wanted: true,
            hosting: Some(
                crate::online::Hosting::open("unused", 0, Default::default()).expect("a port"),
            ),
            parted: None,
            withdrawn: false,
            leaving: None,
            families: Default::default(),
            lobby_way: None,
            through: None,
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

    /// A hosting port that answers one family only, against a real lobby on both: offered
    /// over IPv4, and over IPv6 once more when the IPv4 check fails
    /// (`docs/networking/online-lobby.md`, part 18).
    #[test]
    fn a_port_that_answers_one_family_is_hosted_whichever_it_is() {
        for listen in ["127.0.0.1:0", "[::1]:0"] {
            let (mut online, mut server) = on_a_lobby("[::]:0");
            let hosted = crate::online::Hosting::open_on(
                "unused",
                listen.parse().expect("addr"),
                Default::default(),
            )
            .expect("a port");
            offer(&mut online, hosted);
            let said = settle(&mut online, &mut server);
            assert_eq!(said, None, "{listen}: nothing is said");
            assert_eq!(server.hosted_races(), 0);
            let lobby = online.lobby.as_ref().expect("a lobby");
            assert!(
                lobby.room.as_ref().is_some_and(|r| r.player_hosted),
                "{listen}"
            );
        }
    }

    /// A port that answers neither way, and a lobby with one family: the refusal as before.
    #[test]
    fn a_port_that_answers_neither_way_is_said_once() {
        for bound in ["[::]:0", "127.0.0.1:0"] {
            let (mut online, mut server) = on_a_lobby(bound);
            // Another loopback address: neither probe of the lobby's reaches it.
            let hosted = crate::online::Hosting::open_on(
                "unused",
                "127.0.0.2:0".parse().expect("addr"),
                Default::default(),
            )
            .expect("a port");
            let port = hosted.port();
            offer(&mut online, hosted);
            assert_eq!(settle(&mut online, &mut server), Some(port), "{bound}");
            assert!(matches!(online.step, Step::Hub), "{bound}");
            assert!(online.hosting.is_none(), "{bound}");
        }
    }

    /// A port the lobby cannot reach is hosted through the router after the last offer, by the
    /// game's own offer and pump, and a guest who can reach the host joins and reads as ready
    /// (`docs/architecture/adr/0125-a-host-behind-a-router-is-reached-by-udp-hole-punching.md`).
    #[test]
    fn a_closed_port_is_hosted_through_the_router_and_a_guest_gets_in() {
        let (mut online, mut server) = on_a_lobby("127.0.0.1:0");
        server.close_offered_ports();
        let hosted = crate::online::Hosting::open_on(
            "unused",
            "127.0.0.1:0".parse().expect("addr"),
            Default::default(),
        )
        .expect("a port");
        offer(&mut online, hosted);
        let started = std::time::Instant::now();
        let room = loop {
            assert!(started.elapsed().as_secs() < 30, "no room");
            server.poll();
            let lobby = online.lobby.as_mut().expect("a lobby");
            let _ = lobby.poll();
            if let Some(hosting) = &mut online.hosting {
                hosting.pump(lobby);
            }
            assert!(online.take_refusal().is_none(), "refused");
            assert_eq!(online.offer_again_step(), None);
            if let Some(room) = online.lobby.as_ref().and_then(|l| l.room.as_ref()) {
                break room.id;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        };
        let through = online
            .lobby
            .as_ref()
            .and_then(|l| l.through().cloned())
            .expect("the way to the lobby");
        let link = oag_net::wt::connect_trusting(&through.addr, &through.trust).expect("dials");
        let mut guest = LobbyClient::connect(Box::new(link), "bob", &[edition()], "");
        guest.set_through(through);
        let mut joined = false;
        let ready = |online: &Online| {
            online
                .lobby
                .as_ref()
                .and_then(|l| l.room.as_ref())
                .is_some_and(|r| r.members.iter().any(|m| m.name == "bob" && m.ready))
        };
        while !ready(&online) {
            assert!(started.elapsed().as_secs() < 60, "bob never got in");
            server.poll();
            let lobby = online.lobby.as_mut().expect("a lobby");
            let _ = lobby.poll();
            if let Some(hosting) = &mut online.hosting {
                hosting.pump(lobby);
            }
            let _ = guest.poll();
            assert!(guest.refused.is_none(), "{:?}", guest.refused);
            if guest.welcomed() && !joined {
                guest.join(room);
                joined = true;
            }
            if guest.room.is_some() {
                guest.ready("Feisar", true, oag_physics::pilot_assist::Level::Off);
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// A lobby listening on `bound`, joined over IPv4 by a name that also has `::1`.
    fn on_a_lobby(bound: &str) -> (Online, Server) {
        let server = lobby_server(bound);
        let port = server.local_addr().port();
        let addrs = [
            std::net::SocketAddr::from((std::net::Ipv6Addr::LOCALHOST, port)),
            std::net::SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, port)),
        ];
        let trust = Trust::Pinned(server.cert_hash());
        let mut server = server;
        let link = oag_net::wt::connect_to("localhost", &addrs, &trust).expect("connects");
        let (mut online, _) = in_a_room();
        online.hosting = None;
        online.address = format!("localhost:{port}");
        online.editions = vec![edition()];
        online.families = super::super::host::Families::of(
            oag_net::wt::OtherFamily::of(&link, &online.address, &trust),
            link.peer().ip(),
        );
        online.lobby_hash = link.peer_cert_hash();
        let key = std::sync::Arc::new(PlayerKey::generate().expect("a key"));
        let (lobby, _) =
            crate::online::join_again(link, "ada", &online.editions, &key).expect("says hello");
        online.lobby = Some(lobby);
        if let Some(lobby) = &mut online.lobby {
            lobby.set_through(oag_net::wt::Through {
                addr: online.address.clone(),
                trust,
            });
        }
        online.key = Some(key);
        let started = std::time::Instant::now();
        while !online.lobby.as_ref().is_some_and(LobbyClient::welcomed) {
            assert!(started.elapsed().as_secs() < 10, "no welcome");
            server.poll();
            let _ = online.lobby.as_mut().expect("a lobby").poll();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        (online, server)
    }

    fn offer(online: &mut Online, hosting: crate::online::Hosting) {
        let settings = room_settings("Wipeout Test");
        online.hosting = Some(hosting);
        online.families.offer(settings);
    }

    /// Runs lobby and client until the room is there (`None`) or the player would be told
    /// the port is closed (the port).
    fn settle(online: &mut Online, server: &mut Server) -> Option<u16> {
        let started = std::time::Instant::now();
        loop {
            assert!(
                started.elapsed().as_secs() < 30,
                "neither a room nor a refusal"
            );
            server.poll();
            let _ = online.lobby.as_mut().expect("a lobby").poll();
            if let Some((_, _, port)) = online.take_refusal() {
                online.settle_refusal();
                return port;
            }
            if let Some(port) = online.offer_again_step() {
                online.settle_refusal();
                return Some(port);
            }
            if online.lobby.as_ref().is_some_and(|l| l.room.is_some()) {
                return None;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// HOST GAME, BACK and HOST GAME again while the lobby still checks the first port: the
    /// first offer's answer, a refusal or a room, is not taken for the second one's.
    #[test]
    fn an_offer_backed_out_of_is_not_answered_for_the_next_one() {
        for first_is_reached in [false, true] {
            let (mut online, mut server) = on_a_lobby("[::]:0");
            let host = |online: &mut Online| {
                crate::app::session::Session::online_offer_host(
                    online,
                    room_settings("Wipeout Test"),
                    "unused",
                    0,
                    Default::default(),
                )
                .expect("offers");
            };
            host(&mut online);
            assert_eq!(online.offer_again_step(), None, "the first offer goes");
            // The lobby has it, and checks the port; nothing is read back yet.
            let mut until = std::time::Instant::now() + std::time::Duration::from_secs(30);
            while first_is_reached && server.status(std::time::Duration::from_secs(1)).rooms == 0 {
                assert!(
                    std::time::Instant::now() < until,
                    "the port check never passed"
                );
                server.poll();
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            online.leave_room();
            host(&mut online);
            // The second offer still waits for the router when the first is answered.
            until = std::time::Instant::now() + std::time::Duration::from_secs(30);
            let answered = |online: &Online| !online.withdrawn;
            let mut first_room = None;
            loop {
                server.poll();
                let _ = online.lobby.as_mut().expect("a lobby").poll();
                let room = online.lobby.as_ref().and_then(|l| l.room.as_ref());
                first_room = first_room.or(room.map(|r| r.id));
                assert!(
                    online.take_refusal().is_none(),
                    "{first_is_reached}: refused"
                );
                online.leave_orphaned_room();
                if answered(&online) || std::time::Instant::now() > until {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            assert!(
                online.hosting.is_some(),
                "{first_is_reached}: the port stays open"
            );
            assert!(matches!(online.step, Step::Room), "{first_is_reached}");
            until = std::time::Instant::now() + std::time::Duration::from_secs(30);
            let second = loop {
                assert!(
                    std::time::Instant::now() < until,
                    "{first_is_reached}: no room"
                );
                server.poll();
                let _ = online.lobby.as_mut().expect("a lobby").poll();
                assert!(
                    online.take_refusal().is_none(),
                    "{first_is_reached}: refused"
                );
                assert_eq!(online.offer_again_step(), None, "{first_is_reached}");
                online.leave_orphaned_room();
                let room = online.lobby.as_ref().and_then(|l| l.room.as_ref());
                if let Some(room) = room.filter(|r| Some(r.id) != first_room) {
                    break room.id;
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            };
            assert_eq!(first_room.is_some(), first_is_reached, "{second}");
        }
    }

    fn edition() -> Edition {
        Edition {
            flies: Vec::new(),
            family: String::new(),
            mods: Vec::new(),
            installed: Vec::new(),
            runs_code: Vec::new(),
            title: "Wipeout Test".into(),
            platform: "PSP".into(),
            content: 0,
            build: "0.1 (abc)".into(),
        }
    }

    fn lobby_server(bound: &str) -> Server {
        let config = Config {
            listen: bound.parse().expect("addr"),
            cert_names: Vec::new(),
            rooms: oag_net::online::rooms::Config {
                titles: vec![edition()],
                ..Default::default()
            },
            max_connections: oag_net::online::server::MAX_CONNECTIONS,
            max_per_address: oag_net::online::server::MAX_PER_ADDRESS,
            ban_file: None,
        };
        let runner = ThreadRunner {
            load: std::sync::Arc::new(|_| Err(anyhow::anyhow!("no race is run here"))),
            listen: "127.0.0.1:0".parse().expect("addr"),
            limits: Default::default(),
        };
        Server::bind(config, Box::new(runner)).expect("binds")
    }

    /// A guest who cannot reach the room's host is put back on the room list with the line the
    /// game says, whether the lobby's two messages come in one read or in two.
    #[test]
    fn a_guest_out_of_reach_of_the_host_is_back_on_the_list_with_the_line() {
        let line = "CAN'T CONNECT TO THIS HOST: TRY ANOTHER ROOM";
        let left = Message::Left {
            reason: oag_net::online::rooms::NO_PATH.into(),
        };
        let refused = Message::Rejected {
            code: Refusal::NoPath,
            text: oag_net::online::rooms::NO_PATH.into(),
        };
        for split in [false, true] {
            let (mut online, mut server) = in_a_room();
            online.hosting = None;
            server.send_lobby(&room());
            online.lobby.as_mut().expect("a lobby").poll().expect("up");
            server.send_lobby(&left);
            if split {
                online.lobby.as_mut().expect("a lobby").poll().expect("up");
                online.sent_out(line, None);
            }
            server.send_lobby(&refused);
            online.lobby.as_mut().expect("a lobby").poll().expect("up");
            if let Some((code, text, _)) = online.take_refusal() {
                let said = crate::lan_list::refusal_line(code, text, None, None);
                online.notice = Some((said.to_uppercase(), Instant::now()));
                online.settle_refusal();
            }
            online.sent_out(line, None);
            assert!(matches!(online.step, Step::List), "split {split}");
            let notice = online.notice.as_ref().map(|(text, _)| text.as_str());
            assert_eq!(notice, Some(line), "split {split}");
        }
    }

    /// A join backed out of before the lobby refused it says nothing on the ONLINE page, and a
    /// line already showing does not follow the player there.
    #[test]
    fn a_refused_join_is_not_said_after_backing_out() {
        let (mut online, mut server) = in_a_room();
        online.hosting = None;
        online.notice = Some(("THIS GAME IS FULL".into(), Instant::now()));
        online.back_to_hub();
        assert!(matches!(online.step, Step::Hub));
        assert_eq!(online.notice, None);
        for text in [
            oag_net::online::rooms::GAME_FULL,
            oag_net::online::rooms::TOO_MANY_JOINING,
        ] {
            refused_saying(&mut online, &mut server, &[(Refusal::Full, text)]);
            assert!(online.take_refusal().is_none(), "{text}");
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

    fn refused_saying(online: &mut Online, server: &mut Loopback, refusals: &[(Refusal, &str)]) {
        for &(code, text) in refusals {
            server.send_lobby(&Message::Rejected {
                code,
                text: text.into(),
            });
        }
        online.lobby.as_mut().expect("a lobby").poll().expect("up");
    }

    /// HOST GAME on the loopback lobby, far enough after the last offer for another to go:
    /// whether the offer went.
    fn host_again(online: &mut Online, server: &mut Loopback) -> bool {
        online.step = Step::Room;
        online.hosting =
            Some(crate::online::Hosting::open("unused", 0, Default::default()).expect("a port"));
        online.families.offer(room_settings("t"));
        online.families.asked = None;
        assert_eq!(online.offer_again_step(), None);
        sent(server)
            .iter()
            .any(|m| matches!(m, Message::HostRoom { .. }))
    }

    /// HOST GAME, BACK, a join of another room refused, HOST GAME: the second offer waits for
    /// the first one's answer, whichever refusals the joins got meanwhile.
    #[test]
    fn a_refused_join_does_not_release_a_withdrawn_offer() {
        use oag_net::online::rooms::{GAME_FULL, TOO_MANY_JOINING};
        for join in [
            (Refusal::NoSuchRoom, "no such room"),
            (Refusal::Full, GAME_FULL),
            (Refusal::Full, TOO_MANY_JOINING),
            (Refusal::Kicked, "the host removed you from this game"),
        ] {
            for before_hosting_again in [true, false] {
                let (mut online, mut server) = in_a_room();
                online.lobby_hash = Some([0; 32]);
                online.key = Some(std::sync::Arc::new(PlayerKey::generate().expect("a key")));
                // An offer is signed for the session the welcome named.
                server.send_lobby(&welcome());
                online.lobby.as_mut().expect("a lobby").poll().expect("up");
                assert!(host_again(&mut online, &mut server), "the first offer goes");
                online.leave_room();
                if before_hosting_again {
                    online.step = Step::List;
                    refused_saying(&mut online, &mut server, &[join]);
                    assert!(
                        online.take_refusal().is_some(),
                        "{join:?}: the join's is said"
                    );
                    online.settle_refusal();
                    assert!(!host_again(&mut online, &mut server), "{join:?}");
                } else {
                    assert!(!host_again(&mut online, &mut server), "{join:?}");
                    refused_saying(&mut online, &mut server, &[join]);
                    assert!(online.take_refusal().is_none(), "{join:?}: a stale join's");
                }
                assert!(online.hosting.is_some(), "{join:?}: the port stays open");
                assert_eq!(online.offer_again_step(), None);
                assert!(sent(&mut server).is_empty(), "{join:?}: still waiting");
                refused_saying(&mut online, &mut server, &[(Refusal::Unreachable, "port")]);
                assert!(online.take_refusal().is_none(), "{join:?}: the first one's");
                assert_eq!(online.offer_again_step(), None);
                assert!(
                    sent(&mut server)
                        .iter()
                        .any(|m| matches!(m, Message::HostRoom { .. })),
                    "{join:?}: the second goes"
                );
            }
        }
    }

    /// The offer's answer and a join's refusal read in one poll: the offer's is kept, or the
    /// next HOST GAME would wait for it for ever.
    #[test]
    fn an_offers_answer_is_not_lost_under_a_joins_refusal() {
        let (mut online, mut server) = in_a_room();
        online.leave_room();
        refused_saying(
            &mut online,
            &mut server,
            &[
                (Refusal::Unreachable, "port"),
                (Refusal::NoSuchRoom, "no such room"),
            ],
        );
        assert!(online.take_refusal().is_none());
        assert!(!online.withdrawn);
    }

    /// The reason for being sent out of a room is said in the player's language.
    #[test]
    fn a_reason_for_leaving_a_room_is_said_in_the_players_language() {
        let german = oag_ui::strings::project_table(Some("German"));
        let (mut online, mut server) = in_a_room();
        server.send_lobby(&welcome());
        server.send_lobby(&room());
        online.lobby.as_mut().expect("a lobby").poll().expect("up");
        left(&mut server, &mut online, oag_net::online::rooms::HOST_LEFT);
        online.sent_out("no route", Some(&german));
        let notice = online.notice.as_ref().map(|(text, _)| text.as_str());
        assert_eq!(notice, Some("HOST WEG: DIESES SPIEL IST GESCHLOSSEN"));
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
            flies: Vec::new(),
            leg: 0,
            family: String::new(),
            circuit: String::new(),
            id: 3,
            settings: room_settings("t"),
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

    fn room_settings(title: &str) -> RoomSettings {
        RoomSettings {
            legs: Vec::new(),
            title: title.into(),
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
        }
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
        server.send_lobby(&welcome());
        server.send_lobby(&room());
        online.lobby.as_mut().expect("a lobby").poll().expect("up");
        online.leave_room();
        assert!(matches!(sent(&mut server)[..], [Message::Leave]));
        assert!(!online.withdrawn);
        // The lobby's answer is a round trip away: the frames until then still read the room,
        // as does a snapshot it sent before it got the `Leave`. A second one is refused as
        // "you are not in a room", on the player's screen.
        online.leave_orphaned_room();
        server.send_lobby(&room());
        online.lobby.as_mut().expect("a lobby").poll().expect("up");
        online.leave_orphaned_room();
        assert!(sent(&mut server).is_empty());
    }

    fn left(server: &mut Loopback, online: &mut Online, reason: &str) {
        server.send_lobby(&Message::Left {
            reason: reason.into(),
        });
        online.lobby.as_mut().expect("a lobby").poll().expect("up");
    }

    /// The lobby's answer to a leave is about the room left, not about the next one: a room
    /// hosted afterwards stays open while its port is checked.
    #[test]
    fn the_answer_to_leaving_does_not_close_the_next_room_hosted() {
        use oag_net::online::rooms::{HOST_LEFT, YOU_LEFT};
        // The lobby's own close may cross the leave, which it then refuses.
        for (reason, crossed) in [(YOU_LEFT, false), (HOST_LEFT, true)] {
            let (mut online, mut server) = in_a_room();
            online.hosting = None;
            server.send_lobby(&welcome());
            server.send_lobby(&room());
            online.lobby.as_mut().expect("a lobby").poll().expect("up");
            online.leave_room();
            online.step = Step::Hub;
            left(&mut server, &mut online, reason);
            if crossed {
                refused(&mut online, &mut server, Refusal::NotInRoom);
                assert!(online.take_refusal().is_none(), "nothing to say");
            }
            online.hosting = Some(
                crate::online::Hosting::open("unused", 0, Default::default()).expect("a port"),
            );
            online.step = Step::Room;
            online.sent_out("no route", None);
            assert!(matches!(online.step, Step::Room), "{reason}");
            assert!(online.notice.is_none(), "{reason}");
            assert!(online.hosting.is_some(), "{reason}");
        }
    }

    fn handoff() -> Message {
        Message::Handoff {
            host: String::new(),
            port: 4435,
            cert_hash: [0; 32],
            token: "old".into(),
            name: "ada".into(),
            params: [0; 32],
            host_key: [0; 32],
            punched: false,
        }
    }

    /// The race starts as this person presses BACK: it is not the race of the room they make
    /// next, whether the hand-off is read before or after they ask for that one.
    #[test]
    fn a_race_handed_over_as_the_room_is_left_is_not_the_next_rooms() {
        for asked_first in [false, true] {
            let (mut online, mut server) = in_a_room();
            online.hosting = None;
            server.send_lobby(&welcome());
            server.send_lobby(&room());
            let lobby = online.lobby.as_mut().expect("a lobby");
            lobby.poll().expect("up");
            lobby.leave();
            server.send_lobby(&handoff());
            if !asked_first {
                lobby.poll().expect("up");
                lobby.create(room_settings("t"));
            } else {
                lobby.create(room_settings("t"));
                server.send_lobby(&Message::Left {
                    reason: oag_net::online::rooms::YOU_LEFT.into(),
                });
                lobby.poll().expect("up");
            }
            assert!(!lobby.has_handoff(), "asked first: {asked_first}");
        }
    }

    /// A room that closed while its race was dialled: its reason is said once, and does not
    /// close the room made next.
    #[test]
    fn a_room_closed_under_the_dial_says_why_and_leaves_the_next_room_alone() {
        use oag_net::online::rooms::HOST_LEFT_RACING;
        for said_by_dial in [true, false] {
            let (mut online, mut server) = in_a_room();
            online.hosting = None;
            server.send_lobby(&welcome());
            server.send_lobby(&room());
            left(&mut server, &mut online, HOST_LEFT_RACING);
            if said_by_dial {
                online.race_unjoined("timed out", None);
                let (said, _) = online.notice.take().expect("a notice");
                assert_eq!(said, HOST_LEFT_RACING.to_uppercase());
            }
            let lobby = online.lobby.as_mut().expect("a lobby");
            lobby.create(room_settings("t"));
            online.step = Step::Room;
            online.sent_out("no route", None);
            assert!(matches!(online.step, Step::Room), "{said_by_dial}");
        }
    }

    #[test]
    fn a_host_sent_out_of_the_room_lets_go_of_the_port() {
        let (mut online, mut server) = in_a_room();
        server.send_lobby(&welcome());
        server.send_lobby(&room());
        left(&mut server, &mut online, "banned");
        online.sent_out("no route", None);
        assert!(matches!(online.step, Step::Hub));
        assert!(online.hosting.is_none());
    }

    /// The lobby refuses another room to a person it still holds in one.
    #[test]
    fn a_race_that_could_not_be_joined_leaves_its_room() {
        let (mut online, mut server) = in_a_room();
        server.send_lobby(&welcome());
        server.send_lobby(&room());
        online.lobby.as_mut().expect("a lobby").poll().expect("up");
        online.race_unjoined("no answer", None);
        assert!(matches!(sent(&mut server)[..], [Message::Leave]));
        assert!(matches!(online.step, Step::Hub));
        assert!(online.hosting.is_none());
        assert!(online.notice.is_some());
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

    /// A race nothing answered is told in the player's words: the dial's own names an address.
    #[test]
    fn a_race_that_does_not_answer_is_not_told_by_its_address() {
        let (mut online, mut server) = in_a_room();
        server.send_lobby(&room());
        online.lobby.as_mut().expect("a lobby").poll().expect("up");
        let error = anyhow::Error::new(oag_net::wt::NoAnswer {
            what: "203.0.113.7:47800".into(),
        });
        online.race_dial_failed(&error, false, None, |_, english| english.to_string());
        let said = online.notice.as_ref().map(|(said, _)| said.as_str());
        assert_eq!(said, Some("CAN'T REACH THE RACE: TRY AGAIN"));
        assert!(matches!(online.step, Step::Hub));
    }

    /// Every other way a dial fails names the address too: it is told in the same words.
    #[test]
    fn a_dial_that_fails_otherwise_is_not_told_by_its_address_either() {
        let (mut online, mut server) = in_a_room();
        server.send_lobby(&room());
        online.lobby.as_mut().expect("a lobby").poll().expect("up");
        let error = anyhow::anyhow!("invalid peer certificate")
            .context("connecting to race.example at 203.0.113.7:47800");
        online.race_dial_failed(&error, false, None, |_, english| english.to_string());
        let said = online.notice.as_ref().map(|(said, _)| said.as_str());
        assert_eq!(said, Some("CAN'T REACH THE RACE: TRY AGAIN"));
        let strings = oag_ui::language::StringTable::default();
        assert_eq!(
            crate::lan_list::failure_line(&error, &strings),
            "CAN'T REACH THE RACE: TRY AGAIN"
        );
        let refused = anyhow::anyhow!("refused: the race is full");
        assert_eq!(
            crate::lan_list::failure_line(&refused, &strings),
            "refused: the race is full"
        );
    }

    /// A link that closed before the race's welcome is told by who ran the race, never in the
    /// transport's words.
    #[test]
    fn a_race_whose_link_closed_is_not_told_in_the_transports_words() {
        for (player_hosted, expected) in [
            (true, "THE HOST LEFT THE GAME"),
            (false, "CAN'T REACH THE RACE: TRY AGAIN"),
        ] {
            let (mut online, mut server) = in_a_room();
            server.send_lobby(&room());
            online.lobby.as_mut().expect("a lobby").poll().expect("up");
            online.player_hosted_race = player_hosted;
            let error = anyhow::anyhow!("the connection closed: reliable stream: finished early");
            online.race_refused(&error, None, |_, english| english.to_string());
            let said = online.notice.as_ref().map(|(said, _)| said.as_str());
            assert_eq!(said, Some(expected), "{player_hosted}");
        }
    }

    fn held() -> crate::online_screen::Held {
        crate::online_screen::Held::new([HELD], vec!["Triakis_c1".into()])
    }

    /// A room open to the family takes only the family's craft, so a pick outside it is swapped
    /// for the family's own; a room of the title alone keeps it.
    #[test]
    fn a_room_open_to_the_family_is_readied_in_a_craft_the_family_flies() {
        let vita = oag_source::title::by_slug("wipeout-2048").expect("2048");
        let half = oag_title::cross_play::Half::of(vita, ["dlc1.psarc", "dlc2.psarc"])
            .expect("both packs");
        let held = held().of_title(vita).in_family(Some(half));
        let own = vita.race.team;
        assert!(!half.flies(own), "2048's own craft is outside the family");
        for (family, expected) in [("hd-fury", half.race().team), ("", own)] {
            let (mut online, mut server) = in_a_room();
            online.team = own.into();
            let Message::Room(mut snapshot) = room() else {
                unreachable!()
            };
            snapshot.family = family.into();
            server.send_lobby(&welcome());
            server.send_lobby(&Message::Room(snapshot));
            online.lobby.as_mut().expect("a lobby").poll().expect("up");
            assert_eq!(online.craft(&held, &Default::default()).0, expected);
        }
    }

    #[test]
    fn a_circuit_this_install_has_is_readied_for_and_one_it_lacks_is_not() {
        for (track, readied) in [(HELD, true), ("", true), (NOT_HELD, false)] {
            let (mut online, mut server) = in_a_room();
            online.team = "Feisar".into();
            online.livery = "livery2".into();
            joined(&mut online, &mut server, track, false);
            online.send_pick(&held(), &Default::default(), Default::default());
            online.send_pick(&held(), &Default::default(), Default::default());
            let ready = sent(&mut server)
                .iter()
                .filter(|m| {
                    matches!(m, Message::Ready { ready: true, livery, .. } if livery == "livery2")
                })
                .count();
            assert_eq!(ready, usize::from(readied), "{track}");
        }
    }

    /// A game started again takes its seat's ship and skin from the record, and readies in the
    /// room with both.
    #[test]
    fn a_rejoined_seat_is_readied_again_in_its_own_skin() {
        let (mut online, mut server) = in_a_room();
        online.take_seat(&crate::net_play::rejoin::Rejoin {
            addr: "127.0.0.1:1".into(),
            cert_hash: [0; 32],
            room: 1,
            team: "Feisar".into(),
            livery: "livery3".into(),
            name: "ada".into(),
            token: "token".into(),
            through: None,
        });
        joined(&mut online, &mut server, "", false);
        online.send_pick(&held(), &Default::default(), Default::default());
        let said = sent(&mut server);
        assert!(
            matches!(&said[..], [Message::Ready { team, livery, .. }]
                if team == "Feisar" && livery == "livery3"),
            "{said:?}"
        );
    }

    #[test]
    fn a_ready_standing_for_a_circuit_this_install_lacks_is_taken_back_once() {
        let (mut online, mut server) = in_a_room();
        online.team = "Feisar".into();
        joined(&mut online, &mut server, NOT_HELD, true);
        online.send_pick(&held(), &Default::default(), Default::default());
        online.send_pick(&held(), &Default::default(), Default::default());
        assert!(matches!(
            sent(&mut server)[..],
            [Message::Ready { ready: false, .. }]
        ));
    }

    /// The room's TEAM row changes the ship of a person who is already ready.
    #[test]
    fn a_ship_stepped_while_ready_is_sent_again_once() {
        let (mut online, mut server) = in_a_room();
        online.team = "Feisar".into();
        let Message::Room(mut snapshot) = room() else {
            unreachable!()
        };
        snapshot.members[0].team = "Feisar".into();
        snapshot.members[0].ready = true;
        server.send_lobby(&welcome());
        server.send_lobby(&Message::Room(snapshot));
        online.lobby.as_mut().expect("a lobby").poll().expect("up");
        online.send_pick(&held(), &Default::default(), Default::default());
        assert_eq!(sent(&mut server).len(), 0, "the room has this ship");

        online.team = "Triakis".into();
        online.pick_sent = None;
        online.repick = true;
        online.send_pick(&held(), &Default::default(), Default::default());
        online.send_pick(&held(), &Default::default(), Default::default());
        assert!(matches!(
            &sent(&mut server)[..],
            [Message::Ready { ready: true, team, .. }] if team == "Triakis"
        ));

        // A room that keeps the old ship is not told again.
        let Message::Room(mut snapshot) = room() else {
            unreachable!()
        };
        snapshot.members[0].team = "Feisar".into();
        snapshot.members[0].ready = true;
        for _ in 0..3 {
            server.send_lobby(&Message::Room(snapshot.clone()));
            online.lobby.as_mut().expect("a lobby").poll().expect("up");
            online.send_pick(&held(), &Default::default(), Default::default());
        }
        assert_eq!(sent(&mut server).len(), 0);
    }

    /// On the way into a room, a default somebody there cannot fly is no pick, so nothing is
    /// ready with it; a title with no TEAM row keeps its ship.
    #[test]
    fn a_default_somebody_in_the_room_cannot_fly_is_not_readied() {
        for (flies, offered, sent_picks) in [
            (vec!["feisar"], true, 1),
            (vec!["qirex"], true, 0),
            (vec!["qirex"], false, 1),
        ] {
            let (mut online, mut server) = in_a_room();
            online.team = "Feisar".into();
            online.unshown = true;
            let Message::Room(mut snapshot) = room() else {
                unreachable!()
            };
            snapshot.flies = flies.iter().map(|craft| craft.to_string()).collect();
            server.send_lobby(&welcome());
            server.send_lobby(&Message::Room(snapshot));
            online.lobby.as_mut().expect("a lobby").poll().expect("up");
            online.settle_default(&held(), &Default::default(), offered);
            online.send_pick(&held(), &Default::default(), Default::default());
            assert_eq!(sent(&mut server).len(), sent_picks, "{flies:?} {offered}");
        }
    }

    #[test]
    fn race_again_is_not_asked_of_a_circuit_this_install_lacks() {
        for (track, asked) in [(HELD, 1), (NOT_HELD, 0)] {
            let (mut online, mut server) = in_a_room();
            joined(&mut online, &mut server, track, false);
            online.rematch(&held(), &Default::default());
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
            online.send_pick(&held(), &Default::default(), Default::default());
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
            online.send_pick(&held(), &Default::default(), Default::default());
            let said = sent(&mut server);
            assert!(
                matches!(said[..], [Message::Ready { ready: sent, .. }] if sent == ready),
                "{theirs}: {said:?}"
            );
        }
    }

    /// The owner edits the room as this person's ready lands, and both are read in one update:
    /// the edit cleared the ready, so it goes again.
    #[test]
    fn a_ready_shown_and_cleared_in_one_update_is_sent_again() {
        let (mut online, mut server) = in_a_room();
        online.team = "Feisar".into();
        joined(&mut online, &mut server, "", false);
        online.send_pick(&held(), &Default::default(), Default::default());
        assert_eq!(sent(&mut server).len(), 1);
        for ready in [true, false] {
            let Message::Room(mut snapshot) = room() else {
                unreachable!()
            };
            snapshot.members[0].ready = ready;
            server.send_lobby(&Message::Room(snapshot));
        }
        online.lobby.as_mut().expect("a lobby").poll().expect("up");
        online.send_pick(&held(), &Default::default(), Default::default());
        online.send_pick(&held(), &Default::default(), Default::default());
        assert!(matches!(
            sent(&mut server)[..],
            [Message::Ready { ready: true, .. }]
        ));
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
        let (room, viewer) = online
            .room_view(&held(), &Default::default())
            .expect("in a room");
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
            "START THE RACE WHEN EVERYONE IS READY"
        );
        assert_eq!(
            say(&mut online, &mut server, Phase::Racing),
            "THE RACE IS STARTING",
            "the next race"
        );
    }
}
