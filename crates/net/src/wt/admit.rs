//! What a stranger may cost a listener before a session is handed to its owner, and what one
//! connection may make it hold. The lobby's and the race host's own limits begin after this.
//!
//! All values are **chosen, not measured**; what they stop was
//! (`docs/networking/server-roadmap.md`, "What a stranger costs before the session").

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError};

use web_transport_quinn::quinn;

use super::LinkLimits;
use super::steady::SteadyConfig;
use crate::online::moderation::subnet;

/// Handshakes under way at once, from the first packet to the session handed over.
pub(super) const HANDSHAKES: usize = 256;

/// Of those, from one address (an IPv6 one by its /64) that has proved it receives there.
pub(super) const PER_ADDRESS: usize = 16;

/// Of those, from addresses not proved. Past it a new arrival is sent a QUIC Retry, which it
/// can only answer from the address it claims, so forged ones cannot fill more than this.
pub(super) const UNPROVEN: usize = 32;

/// Streams of each kind a peer may have open. A session uses one bidirectional stream for the
/// HTTP/3 `CONNECT` and one for the messages, and HTTP/3 three unidirectional ones.
const BIDI_STREAMS: u32 = 4;
const UNI_STREAMS: u32 = 8;

/// Bytes of one stream the listener holds unread. A larger message still arrives, a window at a
/// time.
const STREAM_WINDOW: u32 = 128 << 10;

/// Bytes of all streams of one connection it holds unread.
const CONNECTION_WINDOW: u32 = 256 << 10;

/// Bytes of datagrams of one connection it holds unread.
const DATAGRAM_WINDOW: usize = 64 << 10;

/// The most sent and not yet acknowledged on one connection, whatever its link's queue allows.
const SEND_WINDOW: usize = 4 << 20;

/// Bytes of datagrams waiting for the congestion window; past it QUIC drops the oldest. QUIC's
/// own 1 MiB holds seconds of ticks on a link that carries less than the race sends, and every
/// later tick waits behind them. A dropped one is covered by the next datagrams' repeats, or
/// asked for again ([`crate::host::REDUNDANCY`]). Chosen. A listener's end holds a mixed room's
/// tick, a record and a state of about 4 KiB, several times over
/// (`docs/networking/online-lobby.md`, "A link that loses").
const SERVED_SEND_QUEUE: usize = 16 << 10;

/// The same for the dialling end, which sends one tick's inputs at a time. Chosen.
pub(super) const DIALLED_SEND_QUEUE: usize = 4 << 10;

/// The transport of a listener's connections under `limits`.
pub(super) fn transport(limits: &LinkLimits) -> quinn::TransportConfig {
    let mut transport = tolerant(limits.steady_rate);
    transport
        .max_concurrent_bidi_streams(BIDI_STREAMS.into())
        .max_concurrent_uni_streams(UNI_STREAMS.into())
        .stream_receive_window(STREAM_WINDOW.into())
        .receive_window(CONNECTION_WINDOW.into())
        .datagram_receive_buffer_size(Some(DATAGRAM_WINDOW))
        .datagram_send_buffer_size(SERVED_SEND_QUEUE)
        .send_window(u64::try_from(limits.out_bytes.min(SEND_WINDOW)).unwrap_or(u64::MAX));
    transport
}

/// Packets that overtake this many before one is called lost. Chosen, over QUIC's 3.
const REORDER_PACKETS: u32 = 32;

/// And the age, in round trips, at which it is. Chosen, over QUIC's 9/8.
const REORDER_TIME: f32 = 2.0;

/// Both ends' starting point. A link that reorders must not read as one that loses: each
/// false loss shrinks the congestion window under the race's own rate, and confirmed ticks
/// then queue behind each other for seconds (`docs/networking/online-lobby.md`, "A link
/// that reorders"). Nor must one that loses read as one that is full: the window keeps room for
/// `steady_rate` bytes a second ([`super::steady`]).
pub(super) fn tolerant(steady_rate: u64) -> quinn::TransportConfig {
    let mut transport = quinn::TransportConfig::default();
    transport
        .packet_threshold(REORDER_PACKETS)
        .time_threshold(REORDER_TIME);
    if steady_rate > 0 {
        transport.congestion_controller_factory(Arc::new(SteadyConfig::new(steady_rate)));
    }
    transport
}

/// What to do with a new arrival.
#[derive(Debug)]
pub(super) enum Verdict {
    Take(Ticket),
    /// Have it prove its address first.
    Retry,
    Refuse,
}

#[derive(Debug, Default)]
struct Held {
    all: usize,
    unproven: usize,
    by_net: BTreeMap<IpAddr, usize>,
}

/// The handshakes under way.
#[derive(Debug, Default, Clone)]
pub(super) struct Door(Arc<Mutex<Held>>);

impl Door {
    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Judges an arrival from `ip`, `proven` when it has answered a Retry from there.
    pub(super) fn arrive(&self, ip: IpAddr, proven: bool) -> Verdict {
        let net = subnet(ip);
        let mut held = self.held();
        if !proven && held.unproven >= UNPROVEN {
            return Verdict::Retry;
        }
        if held.all >= HANDSHAKES
            || (proven && held.by_net.get(&net).copied().unwrap_or(0) >= PER_ADDRESS)
        {
            return Verdict::Refuse;
        }
        held.all += 1;
        if proven {
            *held.by_net.entry(net).or_default() += 1;
        } else {
            held.unproven += 1;
        }
        Verdict::Take(Ticket {
            door: self.clone(),
            net,
            proven,
        })
    }
}

/// One handshake's place, given back when dropped.
#[derive(Debug)]
pub(super) struct Ticket {
    door: Door,
    net: IpAddr,
    proven: bool,
}

impl Ticket {
    /// The handshake completed, so the address is real; `false` when it holds its share
    /// already.
    pub(super) fn prove(&mut self) -> bool {
        if self.proven {
            return true;
        }
        let mut held = self.door.held();
        let here = held.by_net.entry(self.net).or_default();
        if *here >= PER_ADDRESS {
            return false;
        }
        *here += 1;
        held.unproven -= 1;
        self.proven = true;
        true
    }
}

impl Drop for Ticket {
    fn drop(&mut self) {
        let mut held = self.door.held();
        held.all -= 1;
        if !self.proven {
            held.unproven -= 1;
        } else if let Some(here) = held.by_net.get_mut(&self.net) {
            *here -= 1;
            if *here == 0 {
                held.by_net.remove(&self.net);
            }
        }
    }
}

#[cfg(test)]
mod tests;
