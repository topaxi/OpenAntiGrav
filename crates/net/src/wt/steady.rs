//! Congestion control for a race: a constant, small stream that has to keep its rate on a link
//! that loses packets for reasons other than being full.
//!
//! QUIC's own controller takes every loss for a full link. At 10 % random loss over a 150 ms
//! round trip it settles near 7 KB in flight, which is half the ticks a race of four sends
//! (`docs/networking/online-lobby.md`, "A link that loses"). [`Steady`] is that controller with
//! a floor under its window that grows to what the race sends in a round trip. A link that really
//! is full shows it by queueing, so its round trip grows past the shortest one seen; the floor is
//! gone while it does, and the controller underneath decides alone.

use std::any::Any;
use std::sync::Arc;

use web_time::{Duration, Instant};
use web_transport_quinn::quinn;

use quinn::congestion::{Controller, ControllerFactory, ControllerMetrics, CubicConfig};
use quinn_proto::RttEstimator;

/// How far the smoothed round trip may rise over the shortest one before the link counts as
/// full. Chosen: past a wireless link's jitter.
const QUEUEING: Duration = Duration::from_millis(100);

/// The most a floor may be, whatever the round trip. Chosen.
const MOST: u64 = 128 << 10;

/// Builds [`Steady`] controllers.
#[derive(Debug)]
pub(super) struct SteadyConfig {
    inner: Arc<CubicConfig>,
    rate: u64,
}

impl SteadyConfig {
    /// A floor that carries `rate` bytes a second.
    pub(super) fn new(rate: u64) -> Self {
        Self {
            inner: Arc::new(CubicConfig::default()),
            rate,
        }
    }
}

impl ControllerFactory for SteadyConfig {
    fn build(self: Arc<Self>, now: Instant, current_mtu: u16) -> Box<dyn Controller> {
        Box::new(Steady {
            inner: self.inner.clone().build(now, current_mtu),
            rate: self.rate,
            floor: 0,
        })
    }
}

struct Steady {
    inner: Box<dyn Controller>,
    /// Bytes a second the floor carries.
    rate: u64,
    /// The least [`Controller::window`] answers.
    floor: u64,
}

/// The bytes in flight that carry `rate` bytes a second over a link whose shortest round trip is
/// `min` and whose current one is `now`; none on a link that queues. Half a round trip and 50 ms
/// more than one trip: a lost packet counts as in flight until it is called lost, and the other
/// end holds its acknowledgements back.
fn floor(rate: u64, now: Duration, min: Duration) -> u64 {
    if now > min + QUEUEING {
        return 0;
    }
    let held = min + min / 2 + Duration::from_millis(50);
    let bytes = u128::from(rate) * held.as_micros() / 1_000_000;
    u64::try_from(bytes).unwrap_or(MOST).min(MOST)
}

impl Controller for Steady {
    fn on_sent(&mut self, now: Instant, bytes: u64, last_packet_number: u64) {
        self.inner.on_sent(now, bytes, last_packet_number);
    }

    fn on_ack(
        &mut self,
        now: Instant,
        sent: Instant,
        bytes: u64,
        app_limited: bool,
        rtt: &RttEstimator,
    ) {
        self.floor = match floor(self.rate, rtt.conservative(), rtt.min()) {
            0 => 0,
            // A link that was full is filled again step by step, a quarter more each round trip.
            most => most.min(self.window() + bytes / 4),
        };
        self.inner.on_ack(now, sent, bytes, app_limited, rtt);
    }

    fn on_end_acks(
        &mut self,
        now: Instant,
        in_flight: u64,
        app_limited: bool,
        largest_packet_num_acked: Option<u64>,
    ) {
        self.inner
            .on_end_acks(now, in_flight, app_limited, largest_packet_num_acked);
    }

    fn on_congestion_event(
        &mut self,
        now: Instant,
        sent: Instant,
        is_persistent_congestion: bool,
        lost_bytes: u64,
    ) {
        // Nothing at all got through for a while: no floor until something does.
        if is_persistent_congestion {
            self.floor = 0;
        }
        self.inner
            .on_congestion_event(now, sent, is_persistent_congestion, lost_bytes);
    }

    fn on_mtu_update(&mut self, new_mtu: u16) {
        self.inner.on_mtu_update(new_mtu);
    }

    fn window(&self) -> u64 {
        self.inner.window().max(self.floor)
    }

    fn metrics(&self) -> ControllerMetrics {
        let mut metrics = self.inner.metrics();
        metrics.congestion_window = self.window();
        metrics
    }

    fn clone_box(&self) -> Box<dyn Controller> {
        Box::new(Self {
            inner: self.inner.clone_box(),
            ..*self
        })
    }

    fn initial_window(&self) -> u64 {
        self.inner.initial_window()
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any> {
        self
    }
}

#[cfg(test)]
mod tests;
