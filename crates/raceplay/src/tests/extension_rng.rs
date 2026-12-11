//! A module draws random numbers through `oag.rng_next` from a stream of its own: seeded
//! from the race seed and its mod id, held in its slot so a snapshot and a rollback carry it,
//! and apart from every other module's and the race's (`docs/architecture/wasm-extensions/
//! determinism-and-state.md`, "Randomness comes from the host").

use std::sync::Arc;

use oag_gameplay::PlayerInputs;

use super::SEED;
use super::extensions::grid_seeded;
use super::extensions::on::prepared;
use crate::Race;
use crate::extensions::{Picks, Source};

/// A module that draws twice a tick and keeps both draws in its blob's two words.
fn drawer(id: &str) -> Source {
    let state = 1024 + oag_ext_abi::STATE_AT;
    let wasm = wat::parse_str(format!(
        r#"(module (import "oag" "rng_next" (func $draw (result i32)))
            (memory (export "memory") 1)
            (func (export "oag_abi") (result i32) i32.const {word})
            (func (export "oag_io") (result i32) i32.const 1024)
            (func (export "tick") (result i32)
                (i32.store (i32.const {state}) (call $draw))
                (i32.store (i32.const {next}) (call $draw))
                i32.const 0))"#,
        word = oag_ext_abi::ABI_WORD,
        next = state + 4,
    ))
    .unwrap();
    let mut source = super::extensions::on::module(id, "i32.const 0");
    source.read = Arc::new(move || Ok(wasm.clone()));
    source
}

fn race(sources: &[Source], seed: u64) -> Race {
    grid_seeded(prepared(sources), crate::tests::fixture_view(), seed)
}

/// What module `index` drew on its last call.
fn drawn(race: &Race, index: usize) -> [u32; 2] {
    let blob = race.core.sim.extensions.blob_for_tests(index);
    [
        u32::from_le_bytes(blob[0..4].try_into().unwrap()),
        u32::from_le_bytes(blob[4..8].try_into().unwrap()),
    ]
}

/// Each tick's draws of module `index`, and the race's state hash after the tick.
fn run(race: &mut Race, index: usize, ticks: usize) -> Vec<([u32; 2], u64)> {
    (0..ticks)
        .map(|_| {
            race.tick_sim_only(&PlayerInputs::none());
            (drawn(race, index), race.core.sim.state_hash())
        })
        .collect()
}

/// The two draws a module makes on tick `n` (0-based): the stream it is seeded with.
fn expected(seed: u64, id: &str, ticks: usize) -> Vec<[u32; 2]> {
    let mut stream = crate::extensions::Extensions::rng_stream_for_tests(seed, id);
    (0..ticks)
        .map(|_| [stream.next_u32(), stream.next_u32()])
        .collect()
}

#[test]
fn a_module_draws_its_own_stream_from_the_race_seed_and_its_id_and_two_runs_agree() {
    let ids = ["test.rng"];
    let first = run(&mut race(&[drawer(ids[0])], SEED), 0, 40);
    let again = run(&mut race(&[drawer(ids[0])], SEED), 0, 40);
    assert_eq!(first, again, "the same race draws the same, hash included");
    let draws: Vec<_> = first.iter().map(|(draws, _)| *draws).collect();
    assert_eq!(draws, expected(SEED, ids[0], 40));
    assert_ne!(draws[0], draws[1], "it advances every tick");
    let other = run(&mut race(&[drawer(ids[0])], SEED + 1), 0, 40);
    assert_ne!(first[0].0, other[0].0, "another race seed, another stream");
}

#[test]
fn a_rollback_rerun_from_a_snapshot_draws_the_same_numbers_in_the_same_order() {
    let mut race = race(&[drawer("test.rng")], SEED);
    run(&mut race, 0, 25);
    let snapshot = race.snapshot_sim();
    let straight = run(&mut race, 0, 30);
    race.restore_sim(&snapshot);
    let rerun = run(&mut race, 0, 30);
    assert_eq!(straight, rerun, "draws and hash after the rollback");
}

#[test]
fn a_second_drawing_module_shifts_neither_the_first_s_stream_nor_the_races_own() {
    // `test.a` sorts after `test.0`: the stream follows the id, never the load position.
    let mut alone = race(&[drawer("test.a")], SEED);
    let alone_draws = run(&mut alone, 0, 40);
    let mut pair = race(&[drawer("test.a"), drawer("test.0")], SEED);
    let first: Vec<_> = (0..40)
        .map(|_| {
            pair.tick_sim_only(&PlayerInputs::none());
            (drawn(&pair, 1), drawn(&pair, 0))
        })
        .collect();
    let a_draws: Vec<_> = first.iter().map(|(a, _)| *a).collect();
    let alone_only: Vec<_> = alone_draws.iter().map(|(draws, _)| *draws).collect();
    assert_eq!(a_draws, alone_only, "test.a draws what it drew alone");
    assert_eq!(
        first.iter().map(|(_, zero)| *zero).collect::<Vec<_>>(),
        expected(SEED, "test.0", 40),
        "test.0 draws the stream its own id seeds"
    );
    assert_ne!(first[0].0, first[0].1, "two modules, two streams");
    let mut vanilla = race(&[], SEED);
    for _ in 0..40 {
        vanilla.tick_sim_only(&PlayerInputs::none());
    }
    assert_eq!(
        pair.core.sim.world.rng.snapshot(),
        vanilla.core.sim.world.rng.snapshot(),
        "the race's own Rng is where a race with no module leaves it"
    );
    assert_eq!(
        alone.core.sim.world.rng.snapshot(),
        vanilla.core.sim.world.rng.snapshot()
    );
}

#[test]
fn a_view_pick_that_calls_the_module_twice_does_not_advance_the_stream() {
    let view_row = |pick| Picks {
        sim: [0; 4],
        view: [pick, 0, 0, 0],
        view_rows: 1,
    };
    let run_with = |picks| {
        let mut source = drawer("test.rng");
        source.options = picks;
        run(&mut race(&[source], SEED), 0, 20)
    };
    assert_eq!(
        run_with(view_row(0)),
        run_with(view_row(1)),
        "a device's view pick must not change what the simulation draws"
    );
}

/// A module that draws once a tick and keeps nothing: its blob stays zero, so only the
/// stream itself can tell two seeds apart in the hash.
fn discarder(id: &str) -> Source {
    let mut source = drawer(id);
    let wasm = wat::parse_str(format!(
        r#"(module (import "oag" "rng_next" (func $draw (result i32)))
            (memory (export "memory") 1)
            (func (export "oag_abi") (result i32) i32.const {word})
            (func (export "oag_io") (result i32) i32.const 1024)
            (func (export "tick") (result i32) (drop (call $draw)) i32.const 0))"#,
        word = oag_ext_abi::ABI_WORD,
    ))
    .unwrap();
    source.read = Arc::new(move || Ok(wasm.clone()));
    source
}

fn last_hash(sources: &[Source], seed: u64) -> u64 {
    run(&mut race(sources, seed), 0, 5).pop().unwrap().1
}

#[test]
fn the_stream_of_a_module_that_draws_is_in_the_hash() {
    // The same race seed and the same blob (zero): only the mod id, so only the stream,
    // tells the two apart.
    assert_ne!(
        last_hash(&[discarder("test.one")], SEED),
        last_hash(&[discarder("test.two")], SEED),
        "a draw the blob never shows still moves the hash"
    );
    assert_eq!(
        last_hash(&[discarder("test.one")], SEED),
        last_hash(&[discarder("test.one")], SEED)
    );
}
