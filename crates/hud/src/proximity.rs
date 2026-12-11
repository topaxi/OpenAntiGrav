//! HD's rear-proximity indicator: which craft the arc watches, how many red segments it lights and
//! where the marker slides to.
//!
//! The law is `Hud_Update`'s proximity block (`0x0009e96c`..`0x0009facc`,
//! `docs/ghidra/functions/ps3-hdfury-eu/hud-readouts.md`, "The proximity indicator"). Of the
//! other craft, those on the watched side of the player's progress are kept and the one with the
//! smallest along-track gap wins; the gap lights segments, and the dot product of the player's
//! right axis with the direction to that craft, clamped, turns the marker and the lit segments
//! about the arc's pivot.

use oag_title::hud::ProximityRule;

/// The craft the indicator watches: the nearest on the watched side.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Near {
    /// The unsigned along-track gap to it, in world units.
    pub distance: f32,
    /// The player's right axis dotted with the unit direction to it: `1` dead right, `-1` dead
    /// left.
    pub right: f32,
}

/// One other craft as the indicator sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidate {
    /// Its progress less the player's, in world units, wrapped to half a lap either side: negative
    /// is behind.
    pub gap: f32,
    /// See [`Near::right`].
    pub right: f32,
}

/// The wrapped gap `other - player` between two within-lap progresses on a lap `lap_length` long
/// (`FUN_000d0398`: the difference, folded into `[-lap/2, lap/2]`).
#[must_use]
pub fn wrapped_gap(player: f32, other: f32, lap_length: f32) -> f32 {
    let half = lap_length * 0.5;
    let mut gap = other - player;
    while gap > half {
        gap -= lap_length;
    }
    while gap < -half {
        gap += lap_length;
    }
    gap
}

/// The nearest craft on the watched side: behind the player normally, ahead of it while the
/// player drives the wrong way (the original switches on the status record's wrong-way byte). The
/// search starts at `rule.search_start_tenths`, so a craft further than that is never chosen.
#[must_use]
pub fn nearest(
    rule: &ProximityRule,
    candidates: impl IntoIterator<Item = Candidate>,
    wrong_way: bool,
) -> Option<Near> {
    let mut best: Option<Near> = None;
    let mut best_distance = f32::from(rule.search_start_tenths) / 10.0;
    for craft in candidates {
        let kept = if wrong_way {
            craft.gap > 0.0
        } else {
            craft.gap < 0.0
        };
        if kept && craft.gap.abs() < best_distance {
            best_distance = craft.gap.abs();
            best = Some(Near {
                distance: craft.gap.abs(),
                right: craft.right,
            });
        }
    }
    best
}

/// How many segments light, `0..=segments`: `int((1 - min(gap * gain, 1)) * segments + 0.5)`.
#[must_use]
pub fn lit(rule: &ProximityRule, near: Option<Near>) -> usize {
    let Some(near) = near else {
        return 0;
    };
    let gain = f32::from(rule.gain_thousandths) / 1000.0;
    let closeness = 1.0 - (near.distance * gain).min(1.0);
    (closeness * rule.segments as f32 + 0.5) as usize
}

/// The turn the lit segments and marker take, in radians, positive towards the craft's side: the
/// dot product clamped to `+-rule.max_turn`.
#[must_use]
pub fn turn(rule: &ProximityRule, near: Near) -> f32 {
    let limit = f32::from(rule.max_turn_hundredths) / 100.0;
    near.right.clamp(-limit, limit)
}
