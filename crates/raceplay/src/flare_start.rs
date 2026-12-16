//! When each craft's sprite flare comes on, on a title with a
//! [`StartDelay`](oag_title::flare::StartDelay).
//!
//! Cosmetic: its own stream off the race seed, so it never touches the simulation's `Rng`,
//! the state hash or a replay, and a function of (race seed, slot) and the sim tick, so a seek,
//! a restore and every split-screen view agree
//! (`docs/ghidra/functions/vita-2048-eu-v104/engine-flare.md`, "The start delay").

use oag_core::rng::Rng;
use oag_race::COUNTDOWN_TICKS;
use oag_title::flare::StartDelay;

/// Keeps the flare stream apart from every other stream off the race seed.
const STREAM: u64 = 0x666c_6172_655f_6f6e;

/// The moment `slot`'s glow starts, in seconds of the flare's clock: `+inf` when the craft
/// chose no start before GO, as the original's then never does.
pub(crate) fn start(law: &StartDelay, seed: u64, slot: usize) -> f32 {
    // Expanded once before the slot goes in, so neighbouring race seeds share no stream.
    let stream = Rng::new(seed ^ STREAM).next_u64();
    let mut rng = Rng::new(stream.wrapping_add(slot as u64));
    // The original's updates from the craft's first to GO, one draw each.
    let updates = (law.go_seconds * law.updates_per_second).round() as u32;
    let chance = 1.0 / law.one_in as f32;
    (1..=updates)
        .find(|_| rng.next_f32() < chance)
        .map_or(f32::INFINITY, |update| {
            update as f32 / law.updates_per_second + rng.next_f32() * law.span_seconds
        })
}

/// The flare's clock at `tick`: GO falls at [`StartDelay::go_seconds`] on it.
pub(crate) fn clock(law: &StartDelay, tick: u64) -> f32 {
    law.go_seconds + (tick as f32 - COUNTDOWN_TICKS as f32) / 60.0
}

#[cfg(test)]
mod tests;
