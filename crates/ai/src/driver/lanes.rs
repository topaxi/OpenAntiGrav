//! Preferred lanes across the corridor, and changes between them: a field that spreads
//! over the road and swaps places across it rather than running one line.
//!
//! Ours, opt-in through [`Tuning::lanes`](super::Tuning::lanes); `None` leaves the driver
//! as it was. Each driver has a home lane drawn off its seed and, at every hold's end,
//! either keeps it or moves to another lane drawn the same way. A lane is a pure function
//! of the driver's seed and its phase (`super::noise::roll`), so a driver carries no lane
//! state and a replay needs none.

use crate::noise::roll;
use crate::pilot::Span;

/// Where a driver's lanes come from: [`Tuning::lanes`](super::Tuning::lanes).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lanes {
    /// How far across the corridor a lane may sit, as a fraction of the room on its
    /// side. Spent on top of the personality's own bias and drift, which
    /// `Tuning::corridor_use` scales.
    pub reach: f32,
    /// How many ticks a lane is held; each driver draws its own from the span.
    pub hold: Span,
    /// How many ticks a change between two lanes takes, eased at both ends.
    pub change: f32,
    /// The chance, at each hold's end, that the next lane is a new one rather than home.
    pub away: f32,
}

const HOME_STREAM: u32 = 20;
const HOLD_STREAM: u32 = 21;
const AWAY_STREAM: u32 = 22;
const LANE_STREAM: u32 = 23;

/// A lane in `-1..1`, pushed toward the edges so the field uses the corridor's width.
fn lane_at(seed: u32, step: u32, stream: u32) -> f32 {
    let unit = roll(seed, step, stream) * 2.0 - 1.0;
    let edge = unit.abs().sqrt();
    if unit < 0.0 { -edge } else { edge }
}

impl Lanes {
    /// The lane driver `seed` wants at `phase` (its ticks driven), in `-1..1` of
    /// [`Self::reach`].
    #[must_use]
    pub fn lane(&self, seed: u32, phase: u32) -> f32 {
        let hold = self.hold.low + (self.hold.high - self.hold.low) * roll(seed, 0, HOLD_STREAM);
        let change = self.change.max(1.0);
        let period = (hold + change).max(1.0);
        let step = (phase as f32 / period).floor();
        let into = phase as f32 - step * period;
        let step = step as u32;
        let target = |k: u32| {
            if k == 0 || roll(seed, k, AWAY_STREAM) >= self.away {
                lane_at(seed, 0, HOME_STREAM)
            } else {
                lane_at(seed, k, LANE_STREAM)
            }
        };
        let from = target(step);
        if into < hold {
            return from;
        }
        let t = ((into - hold) / change).clamp(0.0, 1.0);
        let eased = t * t * (3.0 - 2.0 * t);
        from + (target(step + 1) - from) * eased
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LANES: Lanes = Lanes {
        reach: 0.8,
        hold: Span::new(300.0, 600.0),
        change: 90.0,
        away: 0.6,
    };

    #[test]
    fn a_lane_stays_inside_the_corridor_and_moves_smoothly() {
        for seed in 1..40 {
            let mut last = LANES.lane(seed, 0);
            for phase in 1..6000 {
                let lane = LANES.lane(seed, phase);
                assert!(
                    (-1.0..=1.0).contains(&lane),
                    "seed {seed} phase {phase}: {lane}"
                );
                assert!(
                    (lane - last).abs() < 0.05,
                    "seed {seed} phase {phase} jumped"
                );
                last = lane;
            }
        }
    }

    #[test]
    fn drivers_hold_different_lanes_and_change_them() {
        let homes: Vec<f32> = (1..9).map(|seed| LANES.lane(seed, 0)).collect();
        let spread = homes.iter().fold(f32::MIN, |a, &b| a.max(b))
            - homes.iter().fold(f32::MAX, |a, &b| a.min(b));
        assert!(spread > 1.0, "{homes:?}");
        for seed in 1..9 {
            let seen: Vec<f32> = (0..20).map(|k| LANES.lane(seed, k * 400)).collect();
            let moved = seen.iter().any(|&l| (l - seen[0]).abs() > 0.2);
            assert!(moved, "seed {seed} never changed lane: {seen:?}");
        }
    }
}
