//! A module's own random stream: what `oag.rng_next` draws from
//! (`docs/architecture/wasm-extensions/determinism-and-state.md`, "No threads, no clock, no WASI").

use oag_core::Rng;

/// Mixed into the seed so a module's stream is not a driver's or a pilot's, which are
/// keyed off the same race seed.
const DOMAIN: u64 = 0x6d6f_645f_726e_6721;

/// The stream of the module `mod_id` in a race seeded `seed`: a function of the pair
/// alone, so it does not move when another module is added or the load order changes,
/// and it never touches `World::rng`.
pub(super) fn stream(seed: u64, mod_id: &str) -> Rng {
    let key = u64::from(oag_ext_abi::channel_key(mod_id));
    Rng::new(seed ^ DOMAIN ^ key.wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

/// A stream is in the hash only when its module can draw from it: one nothing reads is a
/// constant of the seed and the id, and a race with such a module keeps its hash.
pub(super) fn hash_into(rng: &Rng, hasher: &mut oag_core::hash::StateHasher) {
    for word in rng.snapshot() {
        hasher.write_u32(word);
    }
}
