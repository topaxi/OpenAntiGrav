//! What the race sends on a track's channels by itself, by lap and by the time since GO
//! (`docs/formats/track-file.md`, "By lap and by the clock").
//!
//! No state: a lap is the edge the standings have just found, GO is the same tick in every race,
//! and a picked value is a function of the race's seed, the row and the count.

use oag_core::Rng;
use oag_gameplay::MAX_SHIPS;
use oag_race::COUNTDOWN_TICKS;
use oag_trackfile::sends::{On, Send};

use crate::RaceSim;

/// Mixed into the race's seed, so that a pick is not a driver's or a module's.
const DOMAIN: u64 = 0x7472_6163_6b5f_7365;

/// A row of the track, in the race's terms.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Row {
    channel: u32,
    on: On,
    /// Laps, or ticks after GO.
    after: u64,
    /// The same, `None` for once.
    every: Option<u64>,
    values: Vec<f32>,
}

/// One send: whom it is about, the channel and the value.
type Order = (usize, u32, f32);

impl Row {
    pub(super) fn of(send: &Send) -> Self {
        let count = |number: f32| match send.on {
            On::LeaderLap | On::CraftLap => number as u64,
            On::Go => (number * oag_core::TickRate::DEFAULT.hz() as f32).round() as u64,
        };
        Self {
            channel: oag_ext_abi::channel_key(&send.channel),
            on: send.on,
            after: count(send.after),
            every: send.every.map(count),
            values: send.values.clone(),
        }
    }

    /// Which of its sends `count` laps or ticks are, from 0; `None` where they are none.
    fn nth(&self, count: u64) -> Option<u64> {
        let past = count.checked_sub(self.after)?;
        match self.every {
            None => (past == 0).then_some(0),
            Some(every) => (past % every == 0).then(|| past / every),
        }
    }

    /// The value of its send number `nth`, where it is row `row` of a race with `seed`.
    fn value(&self, seed: u64, row: usize, nth: u64) -> f32 {
        if self.values.is_empty() {
            return 1.0;
        }
        let key = (row as u64) << 32 | nth;
        let mut rng = Rng::new(seed ^ DOMAIN ^ key.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        self.values[rng.below(self.values.len() as u32) as usize]
    }
}

impl RaceSim {
    /// Sends what the tick that has just run is worth to the track, `laps_before` being each
    /// craft's lap before it, and has the parts that hear it follow in the next.
    pub(crate) fn send_orders(&mut self, laps_before: &[u32; MAX_SHIPS]) {
        if self.movers.sends.is_empty() {
            return;
        }
        let orders = self.orders(laps_before);
        if orders.is_empty() {
            return;
        }
        let ran = self.world.tick - 1;
        for (slot, channel, value) in orders {
            (self.extensions).raise_from_track(slot, channel, value, ran);
        }
        self.order_movers(ran, &[None; MAX_SHIPS]);
    }

    fn orders(&self, laps_before: &[u32; MAX_SHIPS]) -> Vec<Order> {
        let field = 0..usize::from(self.world.ship_count);
        // A craft on its third lap has completed two.
        let completed = |lap: u32| u64::from(lap.saturating_sub(1));
        let led = (field.clone().map(|slot| completed(laps_before[slot])))
            .max()
            .unwrap_or(0);
        let since_go = self.world.tick.checked_sub(COUNTDOWN_TICKS);
        let mut orders = Vec::new();
        for (index, row) in self.movers.sends.iter().enumerate() {
            let mut send = |slot, count| {
                if let Some(nth) = row.nth(count) {
                    orders.push((slot, row.channel, row.value(self.race_seed, index, nth)));
                }
            };
            if row.on == On::Go {
                if let Some(since) = since_go {
                    send(0, since);
                }
                continue;
            }
            let mut led = led;
            for slot in field.clone() {
                let now = completed(self.world.ships[slot].standing.lap);
                let mut from = completed(laps_before[slot]);
                if row.on == On::LeaderLap {
                    // The lowest slot where two complete it in one tick.
                    from = from.max(led);
                    led = led.max(now);
                }
                for lap in from + 1..=now {
                    send(slot, lap);
                }
            }
        }
        orders
    }
}
