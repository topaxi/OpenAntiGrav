//! The seed a test's front-end race runs on (`oag_game::race_seed`). A race started from the
//! menus otherwise draws one from the clock, so each run of a script flies another race, and one
//! that asserts how the race ends can fail by chance.

use serde_json::Value;

/// For the spawned game's environment. Unlike `--seed` it leaves the race official, so records
/// and medals are written as for a player.
pub const PIN: (&str, &str) = ("OAG_TEST_RACE_SEED", "1");

/// Every race `states` reports ran on [`PIN`]. A demo's race is dealt from it, so it is not equal.
pub fn assert_pinned(states: &[Value]) {
    for state in states
        .iter()
        .filter(|state| state["stage"] == "race" && state.get("demo").is_none())
    {
        assert_eq!(
            state["race_seed"].as_str(),
            Some(PIN.1),
            "the race did not run on the test seed: {state}"
        );
    }
}
