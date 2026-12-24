use std::collections::VecDeque;
use std::net::{SocketAddr, UdpSocket};

use super::*;
use crate::link::Link;
use crate::wt::{Identity, LinkLimits, Listener, WtLink, connect};

const MS: fn(u64) -> Duration = Duration::from_millis;

/// A UDP relay to `server`, 60 ms each way, that loses `loses` datagrams of a thousand, and after
/// its first two seconds every one over `carries` bytes.
fn relay(server: SocketAddr, loses: u64, carries: usize) -> SocketAddr {
    let front = UdpSocket::bind("127.0.0.1:0").expect("a port");
    let back = UdpSocket::bind("127.0.0.1:0").expect("a port");
    let here = front.local_addr().expect("addr");
    std::thread::spawn(move || {
        for socket in [&front, &back] {
            socket.set_read_timeout(Some(MS(1))).expect("a timeout");
        }
        let mut client = None;
        let mut held: [VecDeque<(Instant, Vec<u8>)>; 2] = Default::default();
        let mut dice = 0x9E37_79B9_7F4A_7C15_u64;
        let mut buffer = [0; 65536];
        let began = Instant::now();
        let ends = began + Duration::from_secs(40);
        while Instant::now() < ends {
            for up in [false, true] {
                let from = if up { &front } else { &back };
                while let Ok((len, source)) = from.recv_from(&mut buffer) {
                    if up {
                        client = Some(source);
                    }
                    dice ^= dice << 13;
                    dice ^= dice >> 7;
                    dice ^= dice << 17;
                    let narrow = began.elapsed() > Duration::from_secs(2);
                    if (dice >> 20) % 1000 < loses || (narrow && len > carries) {
                        continue;
                    }
                    held[usize::from(up)]
                        .push_back((Instant::now() + MS(60), buffer[..len].to_vec()));
                }
                let held = &mut held[usize::from(up)];
                while held.front().is_some_and(|(due, _)| *due <= Instant::now()) {
                    let Some((_, bytes)) = held.pop_front() else {
                        break;
                    };
                    if up {
                        let _ = back.send_to(&bytes, server);
                    } else if let Some(client) = client {
                        let _ = front.send_to(&bytes, client);
                    }
                }
            }
        }
    });
    here
}

/// A race listener, its end and a dialling end with a [`relay`] between them.
fn across(loses: u64, carries: usize) -> (Listener, WtLink, WtLink) {
    let identity = Identity::self_signed(&[]).expect("certificate");
    let any = "127.0.0.1:0".parse().expect("addr");
    let mut listener = Listener::bind(any, &identity, LinkLimits::RACE).expect("bind");
    let through = relay(listener.local_addr(), loses, carries).to_string();
    let mut client = connect(&through, identity.hash()).expect("connect");
    client.send_reliable(vec![1]);
    let began = Instant::now();
    loop {
        if let Some(server) = listener.accept() {
            return (listener, server, client);
        }
        assert!(began.elapsed() < Duration::from_secs(10), "nobody arrived");
        std::thread::sleep(MS(2));
    }
}

/// Sends `sends` datagrams of `len` bytes from the server, 60 a second. How many arrived, and
/// how many sends old the newest one heard was on average, both over the last three quarters.
fn stream(loses: u64, sends: u32, len: usize) -> (u32, u32) {
    let (_listener, mut server, mut client) = across(loses, usize::MAX);
    let started = Instant::now();
    let (mut newest, mut heard, mut behind) = (0, 0, 0);
    for n in 0..sends {
        let mut bytes = vec![0; len];
        bytes[..4].copy_from_slice(&n.to_le_bytes());
        server.send_datagram(bytes);
        // The other end's inputs, which its acknowledgements ride on.
        client.send_datagram(vec![0; 200]);
        while server.recv_datagram().is_some() {}
        while let Some(bytes) = client.recv_datagram() {
            newest = newest.max(u32::from_le_bytes(bytes[..4].try_into().expect("four")));
            heard += u32::from(n >= sends / 4);
        }
        if n >= sends / 4 {
            behind += n - newest;
        }
        let due = started + Duration::from_secs_f64(f64::from(n + 1) / 60.0);
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
    }
    (heard, behind / (sends - sends / 4))
}

/// A race of four's ticks on a link that loses one datagram in ten: the loss costs what it
/// takes and no more, where a window that shrinks with every loss lets half of them out.
#[test]
fn a_link_that_loses_carries_every_tick_it_does_not_lose() {
    let (heard, behind) = stream(100, 900, 1_100);
    assert!(heard > 540, "{heard} of 675 arrived");
    assert!(behind < 10, "the newest tick heard was {behind} sends old");
}

/// A path that comes to carry smaller packets, or loses so many that QUIC takes it for one: a
/// sender that cuts its datagrams to the link's size keeps being heard.
#[test]
fn a_link_whose_datagrams_have_to_shrink_still_carries_them() {
    let (_listener, mut server, mut client) = across(0, 1_260);
    let started = Instant::now();
    let mut largest = 0;
    let mut late = 0;
    while started.elapsed() < Duration::from_secs(12) {
        let len = server.max_datagram();
        largest = largest.max(len);
        server.send_datagram(vec![0; len]);
        client.send_datagram(vec![0; 200]);
        while server.recv_datagram().is_some() {}
        while client.recv_datagram().is_some() {
            late += u32::from(started.elapsed() > Duration::from_secs(9));
        }
        std::thread::sleep(MS(16));
    }
    assert!(largest > 1_260, "the link never grew: {largest}");
    assert!(late > 100, "{late} arrived in the last three seconds");
}

#[test]
fn the_floor_is_the_rate_over_a_round_trip_until_the_link_queues() {
    assert_eq!(floor(100_000, MS(110), MS(100)), 20_000);
    assert_eq!(floor(100_000, MS(200), MS(100)), 20_000);
    assert_eq!(floor(100_000, MS(201), MS(100)), 0, "it queues");
    assert_eq!(floor(100_000, MS(9_000), MS(9_000)), MOST);
}
