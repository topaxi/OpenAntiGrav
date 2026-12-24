//! A lobby with a certificate authority's certificate, over real WebTransport sockets on
//! localhost, no disc: joining by name, a restart and a renewal under the same client
//! configuration, and every refusal by its reason (`docs/networking/server-certificate.md`).

use oag_net::link::Link;
use oag_net::online::client::{Handoff, LobbyClient};
use oag_net::online::hostkey::PlayerKey;
use oag_net::online::player_host::PlayerHost;
use oag_net::online::race_proc::{Limits, ThreadRunner};
use oag_net::online::server::Server;
use oag_net::online::status::EVERY;
use oag_net::wire::online::Phase as RoomPhase;
use oag_net::wt::{
    CertRefusal, CertificateFiles, Identity, LinkLimits, Listener, Trust, connect_trusting,
};
use web_time::Duration;

use crate::online::{Lab, Racer, config, edition, fly, settings, thread_runner};
use crate::pki::{Authority, localhost, pem};

const NAME: &str = "localhost";

fn scratch() -> oag_testdata::scratch::TempDir {
    oag_testdata::scratch::dir("net-certificate")
}

/// The race listens on the same address as the lobby: a hand-off names the lobby's host.
fn runner(max_ticks: u32) -> Box<ThreadRunner> {
    let mut runner = thread_runner(max_ticks);
    runner.listen = std::net::SocketAddr::new(localhost(), 0);
    runner
}

fn lobby_on(files: CertificateFiles, port: u16, max_ticks: u32) -> Lab {
    let mut config = config();
    config.listen = std::net::SocketAddr::new(localhost(), port);
    Lab {
        server: Server::bind_with_certificate(config, files, runner(max_ticks)).expect("binds"),
        people: Vec::new(),
        edition: edition(),
    }
}

/// Joins by the lobby's name, as a player with an empty certificate field does.
fn join(lab: &mut Lab, name: &str, trust: &Trust) -> (usize, [u8; 32]) {
    let addr = format!("{NAME}:{}", lab.server.local_addr().port());
    let link = connect_trusting(&addr, trust).expect("the certificate is accepted");
    let shown = link.peer_cert_hash().expect("a certificate");
    lab.people.push(LobbyClient::connect(
        Box::new(link) as Box<dyn Link>,
        name,
        &[edition()],
        "",
    ));
    let who = lab.people.len() - 1;
    lab.until("the welcome", |lab| lab.people[who].welcomed());
    (who, shown)
}

#[test]
fn a_restarted_lobby_with_a_new_certificate_is_joined_with_nothing_changed() {
    let (dir, authority) = (scratch(), Authority::new());
    let trust = authority.trust();
    let mut first = lobby_on(authority.issue(dir.path(), NAME), 0, 120);
    let port = first.server.local_addr().port();
    let (_, shown_first) = join(&mut first, "Ada", &trust);
    assert_eq!(shown_first, first.server.cert_hash());
    drop(first);

    let files = authority.issue(dir.path(), NAME);
    let started = std::time::Instant::now();
    let mut again = loop {
        let mut config = config();
        config.listen = std::net::SocketAddr::new(localhost(), port);
        match Server::bind_with_certificate(config, files.clone(), runner(120)) {
            Ok(server) => {
                break Lab {
                    server,
                    people: Vec::new(),
                    edition: edition(),
                };
            }
            Err(e) => assert!(started.elapsed() < Duration::from_secs(5), "{e:#}"),
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let (_, shown_again) = join(&mut again, "Ada", &trust);
    assert_ne!(shown_first, shown_again, "a new certificate");

    // What a pinned client has after the same restart.
    let pinned = connect_trusting(&format!("{NAME}:{port}"), &Trust::Pinned(shown_first))
        .expect_err("the old hash connected");
    assert_eq!(
        pinned.downcast_ref::<CertRefusal>(),
        Some(&CertRefusal::HashMismatch),
        "{pinned:#}"
    );
}

/// The files are replaced under a running race: new connections get the new certificate, the
/// open lobby links and the race go on, and a person connected before can still host, their
/// offer signed for the certificate they were shown.
#[test]
fn a_renewed_certificate_is_served_without_dropping_anyone() {
    let (dir, authority) = (scratch(), Authority::new());
    let trust = authority.trust();
    let mut lab = lobby_on(authority.issue(dir.path(), NAME), 0, 240);
    let (ada, shown_old) = join(&mut lab, "Ada", &trust);
    let (bob, _) = join(&mut lab, "Bob", &trust);
    let (cleo, _) = join(&mut lab, "Cleo", &trust);

    lab.people[ada].create(settings());
    lab.until("the room", |lab| lab.people[ada].room.is_some());
    let room = lab.people[ada].room.as_ref().expect("room").id;
    lab.people[bob].join(room);
    lab.until("the join", |lab| {
        lab.people[bob]
            .room
            .as_ref()
            .is_some_and(|r| r.members.len() == 2)
    });
    for (who, team) in [(ada, "Feisar"), (bob, "Qirex")] {
        lab.people[who].ready(team, true, oag_physics::pilot_assist::Level::Off);
    }
    lab.until("both ready", |lab| {
        lab.people[ada]
            .room
            .as_ref()
            .is_some_and(|r| r.members.iter().all(|m| m.ready))
    });
    lab.people[ada].start();
    lab.until("the hand-offs", |lab| {
        lab.people[ada].has_handoff() && lab.people[bob].has_handoff()
    });
    let handoffs: Vec<Handoff> = [ada, bob]
        .iter()
        .map(|&who| lab.people[who].take_handoff().expect("handed off"))
        .collect();
    // The race has its own self-signed certificate, told over the lobby's link.
    assert_ne!(handoffs[0].cert_hash, shown_old);
    let mut racers = vec![
        Racer::dial(ada, &lab, &handoffs[0]),
        Racer::dial(bob, &lab, &handoffs[1]),
    ];

    // The status file names the end of the certificate being served, renewals and all.
    let ends_in_hours = |lab: &Lab| {
        let ends = lab.server.status(EVERY).certificate_ends.expect("an end");
        let ends = oag_log::stamp::parse(&ends).expect("a stamp");
        let left = ends.duration_since(std::time::SystemTime::now());
        left.expect("still valid").as_secs().div_ceil(3_600)
    };
    assert_eq!(ends_in_hours(&lab), 24);
    authority.issue_between(dir.path(), NAME, -1, 48);
    lab.until("the new certificate", |lab| {
        lab.server.cert_hash() != shown_old
    });
    assert_eq!(ends_in_hours(&lab), 48);
    assert!(lab.server.racing_room().is_some(), "the race is still on");
    let (dee, shown_new) = join(&mut lab, "Dee", &trust);
    assert_eq!(shown_new, lab.server.cert_hash());
    assert_ne!(shown_new, shown_old);

    // Cleo's link is older than the certificate now served.
    let host = PlayerHost::bind(std::net::SocketAddr::new(localhost(), 0), Limits::default())
        .expect("the hosting port binds");
    let key = PlayerKey::generate().expect("a key");
    let token = lab.people[cleo].token.clone().expect("welcomed");
    let offer = key.offer(&shown_old, &token, host.port(), host.hash());
    lab.people[cleo].host_room(settings(), offer, false);
    lab.until("Cleo's hosted room", |lab| lab.people[cleo].room.is_some());

    fly(&mut lab, &mut racers);
    for racer in &racers {
        assert_eq!(racer.mismatches, 0);
        assert!(racer.matches > 100, "{} ticks agreed", racer.matches);
    }
    lab.until("back in the room", |lab| {
        lab.phase(ada) == Some(RoomPhase::Open)
    });
    lab.people[dee].list();
    lab.until("the list", |lab| !lab.people[dee].rooms.is_empty());
}

/// A renewal writes two files: between them the pair does not belong together, and the lobby
/// keeps serving what it had until it does.
#[test]
fn a_half_written_pair_keeps_the_certificate_in_use() {
    let (dir, authority) = (scratch(), Authority::new());
    let trust = authority.trust();
    let files = authority.issue(dir.path(), NAME);
    let mut lab = lobby_on(files.clone(), 0, 120);
    let old = lab.server.cert_hash();

    let other = scratch();
    let next = authority.issue(other.path(), NAME);
    std::fs::copy(&next.chain, &files.chain).expect("the new chain");
    for _ in 0..50 {
        lab.pump();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(lab.server.cert_hash(), old);
    assert_eq!(join(&mut lab, "Ada", &trust).1, old);

    std::fs::copy(&next.key, &files.key).expect("the new key");
    lab.until("the new certificate", |lab| lab.server.cert_hash() != old);
    assert_eq!(join(&mut lab, "Bob", &trust).1, lab.server.cert_hash());
}

/// Nobody else can listen where the lobby's name is dialled first, so no other test's server
/// answers for it.
#[test]
fn the_lobby_holds_the_address_its_name_is_dialled_at_first() {
    let (dir, authority) = (scratch(), Authority::new());
    let lab = lobby_on(authority.issue(dir.path(), NAME), 0, 120);
    let first = std::net::SocketAddr::from(([127, 0, 0, 1], lab.server.local_addr().port()));
    let identity = Identity::self_signed(&[]).expect("an identity");
    let stranger = Listener::bind(first, &identity, LinkLimits::RACE);
    assert!(stranger.is_err(), "{first} was free beside the lobby");
}

/// Each refusal is its own reason, and arrives from the handshake, not from a timeout.
#[test]
fn every_refusal_names_its_reason() {
    let (dir, authority) = (scratch(), Authority::new());
    let trusted = authority.trust();
    let check = |files: CertificateFiles, trust: &Trust, expected: CertRefusal| {
        let lab = lobby_on(files, 0, 120);
        let addr = format!("{NAME}:{}", lab.server.local_addr().port());
        let started = std::time::Instant::now();
        let refused = connect_trusting(&addr, trust).expect_err("accepted");
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "{expected:?} took {:?}",
            started.elapsed()
        );
        assert_eq!(
            refused.downcast_ref::<CertRefusal>(),
            Some(&expected),
            "{refused:#}"
        );
        assert!(format!("{refused:#}").contains(&expected.to_string()));
    };
    let path = dir.path();
    check(
        authority.issue(path, "lobby.example.org"),
        &trusted,
        CertRefusal::WrongName,
    );
    check(
        authority.issue_between(path, NAME, -48, -24),
        &trusted,
        CertRefusal::Expired,
    );
    check(
        authority.issue_between(path, NAME, 24, 48),
        &trusted,
        CertRefusal::NotYetValid,
    );
    check(
        authority.issue(path, NAME),
        &Authority::new().trust(),
        CertRefusal::UnknownAuthority,
    );
    check(
        authority.issue(path, NAME),
        &Trust::authority(),
        CertRefusal::UnknownAuthority,
    );
    check(
        authority.issue(path, NAME),
        &Trust::Pinned([7; 32]),
        CertRefusal::HashMismatch,
    );
}

#[test]
fn an_unusable_key_is_refused_without_its_content() {
    let (dir, authority) = (scratch(), Authority::new());
    let files = authority.issue(dir.path(), NAME);
    let secret = "c2VjcmV0c2VjcmV0c2VjcmV0c2VjcmV0c2VjcmV0c2VjcmV0";
    for text in [
        format!("-----BEGIN PRIVATE KEY-----\n{secret}\n-----END PRIVATE KEY-----\n"),
        format!("-----BEGIN PRIVATE KEY-----\n{secret}\n"),
        format!("-----BEGIN {secret}\n"),
        pem("PRIVATE KEY", b"not a key at all"),
    ] {
        std::fs::write(&files.key, &text).expect("writes");
        let why = format!("{:#}", files.load().expect_err("loaded a bad key"));
        assert!(!why.contains("c2Vjc"), "{why}");
        assert!(why.contains("key.pem"), "{why}");
    }
    // Another certificate's key.
    let other = scratch();
    std::fs::copy(authority.issue(other.path(), NAME).key, &files.key).expect("copies");
    let why = format!("{:#}", files.load().expect_err("loaded another's key"));
    assert!(why.contains("does not belong"), "{why}");
}
