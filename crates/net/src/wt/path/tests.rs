use super::super::{Identity, Listener, connect};
use super::*;

fn addr(text: &str) -> SocketAddr {
    text.parse().expect("an address")
}

fn wait<T>(what: &str, mut poll: impl FnMut() -> Option<T>) -> T {
    let start = std::time::Instant::now();
    loop {
        if let Some(value) = poll() {
            return value;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "{what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// `recv_from` for at most `limit`, past the signals that stop and continue a process: each
/// ends a receive that has a timeout with nothing received, and a receive begun again would
/// wait its whole timeout anew.
fn receive(
    socket: &UdpSocket,
    bytes: &mut [u8],
    limit: Duration,
) -> std::io::Result<(usize, SocketAddr)> {
    let end = std::time::Instant::now() + limit;
    loop {
        let left = end.saturating_duration_since(std::time::Instant::now());
        socket.set_read_timeout(Some(left.max(Duration::from_millis(1))))?;
        match socket.recv_from(bytes) {
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted && !left.is_zero() => {}
            other => return other,
        }
    }
}

fn listener(at: &str) -> (Listener, [u8; 32]) {
    let identity = Identity::self_signed(&[]).expect("certificate");
    let listener = Listener::bind(addr(at), &identity, LinkLimits::RACE).expect("binds");
    (listener, identity.hash())
}

fn heard(link: &mut WtLink) -> PathMessage {
    let bytes = wait("no path message", || link.recv_reliable());
    PathMessage::decode(&bytes).expect("a path message")
}

/// What the whole scheme rests on: the lobby sees the host on its hosting port, and the host
/// sees the guest on the port the lobby saw, so a router in front of either has one mapping
/// for both.
#[test]
fn each_side_meets_the_lobby_and_the_other_from_one_socket() {
    for at in ["127.0.0.1:0", "[::]:0"] {
        let (mut lobby, lobby_hash) = listener("127.0.0.1:0");
        let (mut host, host_hash) = listener(at);
        let through = Through {
            addr: lobby.local_addr().to_string(),
            trust: Trust::Pinned(lobby_hash),
        };
        let _path = host.puncher().open(through.clone(), "host".into());
        let mut path = wait("no path from the host", || lobby.accept());
        assert_eq!(path.peer().port(), host.local_addr().port());
        assert_eq!(
            heard(&mut path),
            PathMessage::Open {
                ticket: "host".into()
            }
        );

        let guest = std::thread::spawn(move || connect_through(&through, "seat", host_hash));
        let mut asked = wait("no guest", || lobby.accept());
        assert_eq!(
            heard(&mut asked),
            PathMessage::Open {
                ticket: "seat".into()
            }
        );
        say(
            &mut asked,
            &PathMessage::To {
                to: addr(&format!("127.0.0.1:{}", path.peer().port())),
                cert_hash: [0; 32],
            },
        );
        let mut guest = guest.join().expect("joins").expect("reaches the host");
        // The listener's handshake ends with the first byte; hanging up may come before it.
        guest.send_reliable(vec![0]);
        let seen = wait("no race link", || host.accept());
        assert_eq!(seen.peer().port(), asked.peer().port(), "another socket");
    }
}

/// A host told to send to a guest sends a counted few bytes, from its hosting port.
#[test]
fn a_punch_is_ten_packets_of_four_bytes_from_the_hosting_port() {
    let (host, _) = listener("[::]:0");
    let guest = UdpSocket::bind("127.0.0.1:0").expect("binds");
    host.puncher().punch(guest.local_addr().expect("bound"));
    let mut got = Vec::new();
    let mut bytes = [0; 1_500];
    while let Ok((len, from)) = receive(&guest, &mut bytes, Duration::from_millis(1_500)) {
        assert_eq!(from.port(), host.local_addr().port());
        got.push(len);
    }
    assert_eq!(got, vec![4; PUNCHES as usize]);
}

/// Neither a listener nor a dialling socket answers a punch, so it cannot be bounced off one.
#[test]
fn nothing_answers_a_punch() {
    let (listening, hash) = listener("127.0.0.1:0");
    let link = connect(&listening.local_addr().to_string(), hash).expect("connects");
    let dialling = link.endpoint.as_ref().expect("a socket").local_addr();
    let sender = UdpSocket::bind("127.0.0.1:0").expect("binds");
    for to in [
        listening.local_addr(),
        addr(&format!("127.0.0.1:{}", dialling.expect("bound").port())),
    ] {
        sender.send_to(&PUNCH, to).expect("sends");
        assert!(
            receive(&sender, &mut [0; 64], Duration::from_millis(300)).is_err(),
            "{to} answered"
        );
    }
}

#[test]
fn a_punch_goes_to_one_machine_or_nowhere() {
    for to in [
        "0.0.0.0:9",
        "255.255.255.255:9",
        "224.0.0.251:5353",
        "[ff02::1]:9",
        "[::ffff:224.0.0.1]:9",
        "192.0.2.1:0",
    ] {
        assert!(!can_be_sent_to(addr(to)), "{to}");
    }
    assert!(can_be_sent_to(addr("192.0.2.1:9")));
}

/// More orders than a room can need are dropped, not queued.
#[test]
fn a_host_sends_for_only_so_many_at_once() {
    let (host, _) = listener("127.0.0.1:0");
    let puncher = host.puncher();
    // One guest each, so no train's second packet stands in for a train that never left.
    let guests: Vec<UdpSocket> = (0..TRAINS)
        .map(|_| UdpSocket::bind("127.0.0.1:0").expect("binds"))
        .collect();
    for guest in &guests {
        puncher.punch(guest.local_addr().expect("bound"));
    }
    for _ in 0..TRAINS * 3 {
        puncher.punch(guests[0].local_addr().expect("bound"));
    }
    for (train, guest) in guests.iter().enumerate() {
        receive(guest, &mut [0; 16], Duration::from_secs(10))
            .unwrap_or_else(|e| panic!("train {train}: {e}"));
    }
    assert_eq!(puncher.trains.available_permits(), 0);
}

/// The way through the lobby's rehearsal, and a host that is not there.
#[test]
fn a_rehearsal_reaches_a_host_that_listens_and_fails_on_one_that_does_not() {
    let (host, hash) = listener("127.0.0.1:0");
    let rehearse = |to: SocketAddr, hash| Rehearsal::new(to, hash).expect("a socket").run();
    rehearse(host.local_addr(), hash).expect("reached");
    assert!(
        rehearse(host.local_addr(), [1; 32]).is_err(),
        "another host"
    );
    let closed = UdpSocket::bind("127.0.0.1:0").expect("binds");
    assert!(rehearse(closed.local_addr().expect("bound"), hash).is_err());
}
