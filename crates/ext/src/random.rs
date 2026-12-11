//! Random numbers from the host: `oag.rng_next`, one stream per module.
//!
//! The host seeds the stream from the race seed and the module's mod id and keeps it with
//! the module's state, so a replay, a rollback re-run and a client's prediction draw the
//! same numbers in the same order, and no other module's draws (or the race's own) move
//! it. **Call order is behaviour**: a module that draws one more or one fewer number, or in
//! another order, plays a different race, so a change to when or how often a module draws is
//! a new version of the mod.
//!
//! The stream is not available while the module answers `wants_race` (a draw there is a
//! fault: the check must see the race description alone) and is never in a module's own
//! memory (a fresh instance every tick): only the host's stream carries from tick to tick.

/// The next number of the module's stream.
#[must_use]
pub fn random() -> u32 {
    next()
}

/// A number in `0..n`, every value equally likely: the draws that would bias the result
/// are discarded and drawn again (rejection sampling), so a call may take more than one
/// number from the stream, always the same count for the same stream.
///
/// # Panics
///
/// If `n` is 0: the host turns the panic into a fault. Use this, never `random() % n`,
/// which favours the low values.
#[must_use]
pub fn random_below(n: u32) -> u32 {
    below(n, next)
}

/// A number in `[0, 1)`: 24 random bits, so every value is exactly representable and 1.0
/// is never returned.
#[must_use]
pub fn random_unit() -> f32 {
    unit(next())
}

/// `true` with probability `p` (`p <= 0` or NaN never, `p >= 1` always). Takes exactly one
/// number from the stream whatever `p` is, so the draw count does not depend on it.
#[must_use]
pub fn chance(p: f32) -> bool {
    random_unit() < p
}

fn below(n: u32, mut draw: impl FnMut() -> u32) -> u32 {
    assert!(n != 0, "random_below(0)");
    // The values under `2^32 mod n` are the ones that would make a remainder uneven.
    let reject = n.wrapping_neg() % n;
    loop {
        let r = draw();
        if r >= reject {
            return r % n;
        }
    }
}

fn unit(r: u32) -> f32 {
    (r >> 8) as f32 * (1.0 / 16_777_216.0)
}

#[cfg(target_arch = "wasm32")]
#[allow(unsafe_code)]
fn next() -> u32 {
    #[link(wasm_import_module = "oag")]
    unsafe extern "C" {
        fn rng_next() -> u32;
    }
    // SAFETY: the host's function takes nothing and returns a number.
    unsafe { rng_next() }
}

#[cfg(all(not(target_arch = "wasm32"), any(test, feature = "test")))]
fn next() -> u32 {
    crate::test::draw()
}

#[cfg(all(not(target_arch = "wasm32"), not(any(test, feature = "test"))))]
fn next() -> u32 {
    panic!("the host's stream exists only on wasm32; run the module under `oag_ext::test::Race`")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remainder_is_even_because_the_uneven_draws_are_thrown_away() {
        // n = 3: 2^32 mod 3 = 1, so the draw 0 is rejected and 1, 2, 3 give 1, 2, 0.
        let mut draws = [0_u32, 1, 2, 3].into_iter();
        assert_eq!(below(3, || draws.next().unwrap()), 1);
        assert_eq!(draws.next(), Some(2), "one draw was spent on the rejection");
        // A power of two rejects nothing.
        assert_eq!(below(8, || 13), 5);
    }

    #[test]
    #[should_panic(expected = "random_below(0)")]
    fn below_zero_is_a_panic() {
        let _ = below(0, || 1);
    }

    #[test]
    fn the_unit_never_reaches_one() {
        assert_eq!(unit(0), 0.0);
        assert!(unit(u32::MAX) < 1.0);
        assert_eq!(unit(u32::MAX), 16_777_215.0 / 16_777_216.0);
    }

    crate::blob! {
        #[derive(Debug, Clone, Copy, PartialEq, Default)]
        struct Drawn { roll: u32, below: u32, unit: f32, chanced: bool }
    }

    struct Roller;

    impl crate::Extension for Roller {
        type State = Drawn;
        fn tick(_: &crate::Observation<'_>, state: &mut Drawn, _: &mut crate::Reply<'_>) {
            *state = Drawn {
                roll: random(),
                below: random_below(6),
                unit: random_unit(),
                chanced: chance(0.5),
            };
        }
    }

    #[test]
    fn a_test_race_draws_the_same_for_the_same_seed_and_carries_the_stream_between_ticks() {
        let run = |seed| {
            let mut race = crate::test::Race::<Roller>::new().with_seed(seed);
            (0..3)
                .map(|_| {
                    race.tick();
                    race.state()
                })
                .collect::<Vec<_>>()
        };
        let first = run(7);
        assert_eq!(first, run(7));
        assert_ne!(first, run(8));
        assert_ne!(first[0], first[1], "the stream moves on from tick to tick");
        assert!(
            first
                .iter()
                .all(|d| d.below < 6 && (0.0..1.0).contains(&d.unit))
        );
    }
}
