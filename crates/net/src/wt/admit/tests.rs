use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use super::*;

/// What the lobby's connections can make it hold at once, by the limits alone, must fit a small
/// host with a race beside it. Raising one of them takes a new measurement
/// (`docs/networking/server-roadmap.md`, "What a stranger costs before the session").
#[test]
fn a_full_lobby_cannot_be_made_to_hold_more_than_600_mib() {
    let limits = crate::wt::LinkLimits::LOBBY;
    // The messages queued for the server and the one its reader waits to queue.
    let unread = (limits.in_reliable + 1) * crate::wt::MAX_RELIABLE;
    // Written and not yet acknowledged, which QUIC holds beside the queue.
    let unacknowledged = limits.out_bytes.min(SEND_WINDOW);
    let each =
        limits.out_bytes + unacknowledged + unread + CONNECTION_WINDOW as usize + DATAGRAM_WINDOW;
    let all = crate::online::server::MAX_CONNECTIONS * each;
    assert!(all <= 600 << 20, "{} MiB", all >> 20);
}

fn v4(n: u16) -> IpAddr {
    let [a, b] = n.to_be_bytes();
    Ipv4Addr::new(10, 0, a, b).into()
}

fn take(door: &Door, ip: IpAddr, proven: bool) -> Option<Ticket> {
    match door.arrive(ip, proven) {
        Verdict::Take(ticket) => Some(ticket),
        _ => None,
    }
}

/// Forged packets name whatever address they like, so they must not use up that address's
/// share, nor more than their own small one.
#[test]
fn unproven_arrivals_are_few_and_cost_the_named_address_nothing() {
    let door = Door::default();
    let forged: Vec<_> = (0..1000)
        .filter_map(|_| take(&door, v4(1), false))
        .collect();
    assert_eq!(forged.len(), UNPROVEN);
    assert!(matches!(door.arrive(v4(2), false), Verdict::Retry));
    let real = (0..PER_ADDRESS + 5).filter_map(|_| take(&door, v4(1), true));
    assert_eq!(real.collect::<Vec<_>>().len(), PER_ADDRESS);
}

#[test]
fn one_address_holds_its_share_and_all_of_them_the_total() {
    let door = Door::default();
    let mut held = Vec::new();
    for net in 0..100 {
        for _ in 0..40 {
            held.extend(take(&door, v4(net), true));
        }
    }
    assert_eq!(held.len(), HANDSHAKES);
    assert!(matches!(door.arrive(v4(500), true), Verdict::Refuse));
    held.clear();
    assert!(take(&door, v4(500), true).is_some(), "a place given back");
}

/// An address that got in unproven is counted once its handshake shows it is real.
#[test]
fn a_completed_handshake_counts_against_its_address() {
    let door = Door::default();
    let proven: Vec<_> = (0..PER_ADDRESS)
        .filter_map(|_| take(&door, v4(1), true))
        .collect();
    assert_eq!(proven.len(), PER_ADDRESS);
    let mut late = take(&door, v4(1), false).expect("unproven");
    assert!(!late.prove());
    let mut other = take(&door, v4(2), false).expect("unproven");
    assert!(other.prove());
}

#[test]
fn an_ipv6_prefix_is_one_address() {
    let door = Door::default();
    let held: Vec<_> = (0..100u16)
        .filter_map(|n| {
            take(
                &door,
                Ipv6Addr::new(0x2001, 0xdb8, 0, 1, 0, 0, 0, n).into(),
                true,
            )
        })
        .collect();
    assert_eq!(held.len(), PER_ADDRESS);
}

mod sockets {
    //! The same against a listening socket, with clients that are not ours.

    use std::net::SocketAddr;

    use web_time::Duration;
    use web_transport_quinn::quinn;

    use super::super::super::{
        Identity, LinkLimits, Listener, Trust, dial::client_endpoint, runtime, trust,
    };
    use super::super::{BIDI_STREAMS, CONNECTION_WINDOW, PER_ADDRESS, UNI_STREAMS};

    fn listener() -> (Listener, [u8; 32], u16) {
        let identity = Identity::self_signed(&[]).expect("certificate");
        let any = "[::]:0".parse().expect("addr");
        let listener = Listener::bind(any, &identity, LinkLimits::LOBBY).expect("bind");
        let port = listener.local_addr().port();
        (listener, identity.hash(), port)
    }

    /// A bare QUIC connection: no session is asked for on it.
    async fn quic(
        endpoint: &quinn::Endpoint,
        to: SocketAddr,
        hash: [u8; 32],
    ) -> Result<quinn::Connection, String> {
        let (config, _) = trust::client(&Trust::Pinned(hash)).expect("client config");
        let connecting = endpoint
            .connect_with(config, to, "localhost")
            .map_err(|e| e.to_string())?;
        connecting.await.map_err(|e| e.to_string())
    }

    async fn soon<T>(work: impl Future<Output = T>) -> Option<T> {
        tokio::time::timeout(Duration::from_millis(500), work)
            .await
            .ok()
    }

    /// One connection may make the listener hold a connection window, not a window on each of
    /// a hundred streams.
    #[test]
    fn a_connection_is_given_few_streams_and_one_small_window() {
        let (_listener, hash, port) = listener();
        let to: SocketAddr = ([127, 0, 0, 1], port).into();
        runtime().block_on(async {
            let endpoint = client_endpoint(to).expect("socket");
            let conn = quic(&endpoint, to, hash).await.expect("connects");
            let mut streams = Vec::new();
            while let Some(Ok(stream)) = soon(conn.open_uni()).await {
                streams.push(stream);
                assert!(streams.len() <= UNI_STREAMS as usize, "unidirectional");
            }
            let mut bidi = Vec::new();
            while let Some(Ok(stream)) = soon(conn.open_bi()).await {
                bidi.push(stream);
                assert!(bidi.len() <= BIDI_STREAMS as usize, "bidirectional");
            }
            // A stream type HTTP/3 ignores, then more than any one message.
            let chunk = vec![0x21; 64 << 10];
            let mut taken = 0;
            'all: for stream in &mut streams {
                for _ in 0..16 {
                    match soon(stream.write_all(&chunk)).await {
                        Some(Ok(())) => taken += chunk.len(),
                        _ => continue 'all,
                    }
                    assert!(
                        taken <= CONNECTION_WINDOW as usize + chunk.len(),
                        "{taken} bytes taken from one connection"
                    );
                }
            }
        });
    }

    /// Sessions asked for and left without their stream used to hold every handshake place.
    #[test]
    fn one_address_holding_handshakes_open_leaves_room_for_another() {
        let (mut listener, hash, port) = listener();
        let to: SocketAddr = ([127, 0, 0, 1], port).into();
        let held = runtime().block_on(async {
            let endpoint = client_endpoint(to).expect("socket");
            let mut held = Vec::new();
            for _ in 0..PER_ADDRESS + 8 {
                if let Ok(conn) = quic(&endpoint, to, hash).await {
                    held.push(conn);
                }
            }
            // The listener's refusal of the extra ones arrives after their handshake.
            tokio::time::sleep(Duration::from_millis(300)).await;
            let open = held.iter().filter(|c| c.close_reason().is_none()).count();
            assert_eq!(open, PER_ADDRESS, "connections of one address left open");
            (endpoint, held)
        });
        let other = format!("[::1]:{port}");
        let mut client = super::super::super::connect(&other, hash).expect("another address");
        crate::link::Link::send_reliable(&mut client, vec![0]);
        let started = std::time::Instant::now();
        while listener.accept().is_none() {
            assert!(
                started.elapsed() < std::time::Duration::from_secs(5),
                "not accepted"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        drop(held);
    }
}
