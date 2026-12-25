//! The seed of a race started from the front end.
//!
//! The world generator draws which pickup a weapon pad hands over and the AI's mistakes, so a
//! fixed seed makes every race deal the same weapons. The front end draws a fresh one per race;
//! `--seed`, a network race's server seed and every headless or `--race` run keep their own (the
//! seed is recorded in a replay or ghost header, which is what rebuilds the race exactly).

use std::sync::atomic::{AtomicU64, Ordering};

use web_time::{SystemTime, UNIX_EPOCH};

static DRAWS: AtomicU64 = AtomicU64::new(0);

/// A seed no earlier call in this process returned, mixed from the system clock.
///
/// Drawn here in the composition root: the simulation crates never see a clock.
#[must_use]
pub fn fresh() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            since.as_secs().wrapping_mul(1_000_000_007) ^ u64::from(since.subsec_nanos())
        });
    mix(nanos.wrapping_add(
        DRAWS
            .fetch_add(1, Ordering::Relaxed)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15),
    ))
}

/// SplitMix64's finaliser, so neighbouring inputs give unrelated seeds.
const fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// The seed a front-end race launches with: the one already named (`--seed`), else a fresh draw.
///
/// In a debug build `OAG_TEST_RACE_SEED` stands in for the draw, so a test drives the same race
/// every run. Unlike `--seed` it leaves the race official (`crate::official`), so what a test
/// asserts of the records still holds; a release build has no such way to pick an official race.
#[must_use]
pub fn for_launch(named: Option<u64>) -> u64 {
    named
        .or_else(|| {
            let seed = given()?;
            log::debug!("race seed: {seed} given for a test");
            Some(seed)
        })
        .unwrap_or_else(fresh)
}

/// What a run's loading tips are drawn from ([`tip_draw`]): the seed a test gives, else a fresh
/// draw. No race runs on it, so it is not logged as a race's seed.
#[must_use]
pub fn for_tips() -> u64 {
    given().unwrap_or_else(fresh)
}

/// The seed a race load draws its tip with: `launch` is this run's own ([`for_tips`], so
/// the first race differs from launch to launch), `race` counts its races. A replay watch
/// shows the same tip every time.
#[must_use]
pub const fn tip_draw(launch: u64, race: u64, replay: bool) -> u64 {
    if replay { 0 } else { launch.wrapping_add(race) }
}

fn given() -> Option<u64> {
    #[cfg(debug_assertions)]
    if let Some(seed) = std::env::var("OAG_TEST_RACE_SEED")
        .ok()
        .and_then(|seed| seed.parse().ok())
    {
        return Some(seed);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_launches_get_different_seeds() {
        assert_ne!(for_launch(None), for_launch(None));
    }

    #[test]
    fn each_launch_draws_its_own_tips_and_a_replay_a_fixed_one() {
        let first_race = |launch| tip_draw(launch, 1, false);
        assert_ne!(first_race(for_tips()), first_race(for_tips()));
        assert_eq!(tip_draw(for_tips(), 1, true), tip_draw(3, 9, true));
    }

    /// The session draws its tip through [`tip_draw`], seeded once per launch.
    #[test]
    fn the_race_load_is_seeded_per_launch() {
        let load = include_str!("app/session/load.rs");
        assert!(load.contains("tip_draw: crate::race_seed::tip_draw("));
        let window = include_str!("app/handler.rs");
        assert!(window.contains("tip_seed: crate::race_seed::for_tips(),"));
    }

    #[test]
    fn a_named_seed_wins() {
        assert_eq!(for_launch(Some(7)), 7);
    }
}
