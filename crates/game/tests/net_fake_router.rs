//! A home router on localhost for the hosting tests: it answers PCP, grants whatever external
//! port it was told to, for two seconds, and keeps what it was asked. A game finds it through
//! `OAG_TEST_ROUTER` (`oag_portmap::test_router`).

use std::net::UdpSocket;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// One `MAP` request: what lifetime it asked for, for which port, and when.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Asked {
    pub(crate) lifetime: u32,
    pub(crate) internal: u16,
    pub(crate) at: Instant,
}

pub(crate) struct FakeRouter {
    /// The value of `OAG_TEST_ROUTER`.
    pub(crate) env: String,
    asked: Arc<Mutex<Vec<Asked>>>,
}

impl FakeRouter {
    /// Grants `external`, or the port asked about when that is `None`.
    pub(crate) fn granting(external: Option<u16>) -> Self {
        let socket = UdpSocket::bind("127.0.0.1:0").expect("a port");
        let at = socket.local_addr().expect("an address");
        let asked = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&asked);
        std::thread::spawn(move || {
            let mut buffer = [0; 1100];
            while let Ok((length, from)) = socket.recv_from(&mut buffer) {
                let request = &buffer[..length];
                if length < 60 || request[0] != 2 {
                    continue;
                }
                let lifetime = u32::from_be_bytes(request[4..8].try_into().expect("four"));
                let internal = u16::from_be_bytes([request[40], request[41]]);
                log.lock().expect("unpoisoned").push(Asked {
                    lifetime,
                    internal,
                    at: Instant::now(),
                });
                let mut reply = vec![0; 60];
                reply[..2].copy_from_slice(&[2, 0x81]);
                reply[4..8].copy_from_slice(&lifetime.min(2).to_be_bytes());
                reply[24..36].copy_from_slice(&request[24..36]);
                reply[36] = request[36];
                reply[40..42].copy_from_slice(&internal.to_be_bytes());
                let granted = if lifetime == 0 {
                    0
                } else {
                    external.unwrap_or(internal)
                };
                reply[42..44].copy_from_slice(&granted.to_be_bytes());
                let _ = socket.send_to(&reply, from);
            }
        });
        Self {
            env: format!("{at},{at}"),
            asked,
        }
    }

    /// Checks that `port` was asked for, renewed and removed, the removal last, and returns
    /// when the removal came.
    pub(crate) fn assert_held_and_removed(&self, port: u16) -> Instant {
        let asked = self.asked.lock().expect("unpoisoned").clone();
        assert!(
            asked.iter().all(|a| a.internal == port),
            "{port}: {asked:?}"
        );
        let (last, held) = asked.split_last().expect("the router was asked");
        assert_eq!(last.lifetime, 0, "removed last: {asked:?}");
        assert!(
            held.len() >= 2 && held.iter().all(|a| a.lifetime > 0),
            "asked and renewed: {asked:?}"
        );
        last.at
    }
}
