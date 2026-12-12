//! A module's own random stream: what `oag.rng_next` draws from
//! (`docs/architecture/wasm-extensions/determinism-and-state.md`, "No threads, no clock, no WASI").

#[cfg(feature = "extensions")]
use oag_core::Rng;

use super::Extensions;

/// Mixed into the seed so a module's stream is not a driver's or a pilot's, which are
/// keyed off the same race seed.
#[cfg(feature = "extensions")]
const DOMAIN: u64 = 0x6d6f_645f_726e_6721;

/// The stream of the module `mod_id` in a race seeded `seed`: a function of the pair
/// alone, so it does not move when another module is added or the load order changes,
/// and it never touches `World::rng`.
#[cfg(feature = "extensions")]
#[cfg(feature = "extensions")]
pub(super) fn stream(seed: u64, mod_id: &str) -> Rng {
    let key = u64::from(oag_ext_abi::channel_key(mod_id));
    Rng::new(seed ^ DOMAIN ^ key.wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

/// A stream is in the hash only when its module can draw from it: one nothing reads is a
/// constant of the seed and the id, and a race with such a module keeps its hash.
#[cfg(feature = "extensions")]
#[cfg(feature = "extensions")]
pub(super) fn hash_into(rng: &Rng, hasher: &mut oag_core::hash::StateHasher) {
    for word in rng.snapshot() {
        hasher.write_u32(word);
    }
}

impl Extensions {
    /// Seeds each module's random stream from the race's `seed` and the module's id.
    #[must_use]
    pub fn seeded(self, seed: u64) -> Self {
        #[cfg(feature = "extensions")]
        {
            Self {
                on: self.on.with_seed(seed),
                ..self
            }
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = seed;
            self
        }
    }

    /// The stream a module of `mod_id` draws from in a race seeded `seed`.
    #[cfg(all(test, feature = "extensions"))]
    pub(crate) fn rng_stream_for_tests(seed: u64, mod_id: &str) -> Rng {
        stream(seed, mod_id)
    }
}
