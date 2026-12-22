//! A mixed room's state path with no disc: what the client does when states and records are lost
//! together (`docs/architecture/adr/0130-a-mixed-room-sends-the-servers-state.md`).

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use oag_net::client::Client;
use oag_net::host::Host;
use oag_net::link::{Link, Loopback};
use oag_net::wire::{Datagram, RaceParams};
use oag_raceplay::Race;

use crate::loopback::{Pace, Pilot, headless, params, pilot, ready_all};

/// Nothing is lost.
const CLEAR: u8 = 0;
/// Every state is lost and every record arrives.
const STATELESS: u8 = 1;
/// Every datagram is lost.
const DEAF: u8 = 2;

/// A link that loses what the test says.
struct Lossy {
    inner: Loopback,
    losing: Arc<AtomicU8>,
}

impl Link for Lossy {
    fn send_datagram(&mut self, bytes: Vec<u8>) {
        self.inner.send_datagram(bytes);
    }
    fn recv_datagram(&mut self) -> Option<Vec<u8>> {
        while let Some(bytes) = self.inner.recv_datagram() {
            let lost = match self.losing.load(Ordering::Relaxed) {
                CLEAR => false,
                STATELESS => matches!(Datagram::decode(&bytes), Ok(Datagram::State(_))),
                _ => true,
            };
            if !lost {
                return Some(bytes);
            }
        }
        None
    }
    fn send_reliable(&mut self, bytes: Vec<u8>) {
        self.inner.send_reliable(bytes);
    }
    fn recv_reliable(&mut self) -> Option<Vec<u8>> {
        self.inner.recv_reliable()
    }
    fn closed(&self) -> Option<String> {
        self.inner.closed()
    }
    fn max_datagram(&self) -> usize {
        self.inner.max_datagram()
    }
}

struct Room {
    host: Host,
    client: Client,
    race: Box<Race>,
    pilot: Pilot,
    losing: Arc<AtomicU8>,
}

impl Room {
    fn started() -> Self {
        let params = RaceParams {
            family: "f".into(),
            ..params(1)
        };
        let mut host = Host::new(headless(&params), params.clone());
        let (server_end, client_end) = Loopback::pair();
        host.join(Box::new(server_end));
        let losing = Arc::new(AtomicU8::new(CLEAR));
        let link = Lossy {
            inner: client_end,
            losing: losing.clone(),
        };
        let client = Client::connect(Box::new(link), "client 0");
        let mut clients = vec![(client, headless(&params), pilot(0))];
        ready_all(&mut host, &mut clients, &Pace::Wall(Duration::ZERO));
        host.start(0);
        let (client, race, pilot) = clients.remove(0);
        Self {
            host,
            client,
            race,
            pilot,
            losing,
        }
    }

    /// Runs `ticks` of the host's clock while the client's link is `losing`.
    fn run(&mut self, losing: u8, ticks: u32) {
        self.losing.store(losing, Ordering::Relaxed);
        for _ in 0..ticks {
            self.host.poll();
            self.host.tick();
            let own = (self.pilot)(&mut self.client, &mut self.race);
            self.client.step(&mut self.race, &own);
        }
    }

    /// Ticks the client's confirmed race is behind the host.
    fn behind(&self) -> u32 {
        self.host.tick_number() - self.client.confirmed_tick()
    }
}

#[test]
fn a_client_goes_no_further_than_a_state_says() {
    let mut room = Room::started();
    room.run(CLEAR, 60);
    assert_eq!(room.behind(), 0);
    let stats = room.client.take_stats();
    assert_eq!((stats.states_adopted, stats.hash_mismatches), (60, 0));
    room.run(STATELESS, 5);
    assert_eq!(room.behind(), 5, "it confirmed what no state vouched for");
    room.run(CLEAR, 1);
    assert_eq!(room.behind(), 0, "the next state covers the lost ones");
    assert_eq!(
        room.client.confirmed().expect("racing").state_hash(),
        room.host.race().core.sim.state_hash()
    );
}

/// The states go missing while the records still come, then both: the client holds records it
/// may not run and a gap behind them. It has to ask for the gap, or it stands still for good.
#[test]
fn a_client_with_records_but_no_state_and_a_gap_after_them_catches_up() {
    let mut room = Room::started();
    room.run(CLEAR, 60);
    room.run(STATELESS, 5);
    room.run(DEAF, 40);
    room.run(CLEAR, 60);
    assert_eq!(room.behind(), 0, "the client never caught up");
    assert!(room.client.take_stats().resends > 0);
}
