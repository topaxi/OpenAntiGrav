//! A module writes log lines through `oag.log`: tagged with its mod id, capped, emitted only
//! when logging is on, and never part of the race's state (`docs/architecture/
//! wasm-extensions/determinism-and-state.md`, "Log lines").

use std::sync::Arc;

use oag_gameplay::PlayerInputs;

use super::SEED;
use super::extensions::grid_seeded;
use super::extensions::on::prepared;
use crate::Race;
use crate::extensions::Source;

/// A module that counts ticks in its blob and, when `lines` is not 0, writes that many lines
/// of `text` at `level` each tick. `lines == 0` compiles the calls out: its silent twin.
fn module(id: &str, level: i32, lines: usize, text: &str) -> Source {
    let state = 1024 + oag_ext_abi::STATE_AT;
    let calls = format!(
        "(call $log (i32.const {level}) (i32.const 30000) (i32.const {len}))",
        len = text.len()
    )
    .repeat(lines);
    let wasm = wat::parse_str(format!(
        r#"(module (import "oag" "log" (func $log (param i32 i32 i32)))
            (memory (export "memory") 1)
            (data (i32.const 30000) "{text}")
            (func (export "oag_abi") (result i32) i32.const {word})
            (func (export "oag_io") (result i32) i32.const 1024)
            (func (export "tick") (result i32)
                (i32.store (i32.const {state})
                    (i32.add (i32.load (i32.const {state})) (i32.const 1)))
                {calls}
                i32.const 0))"#,
        word = oag_ext_abi::ABI_WORD,
    ))
    .unwrap();
    let mut source = super::extensions::on::module(id, "i32.const 0");
    source.read = Arc::new(move || Ok(wasm.clone()));
    source
}

fn race(sources: &[Source], logging: bool) -> Race {
    let mut race = grid_seeded(prepared(sources), crate::tests::fixture_view(), SEED);
    race.core.sim.extensions.set_logging(logging);
    race
}

fn tick(race: &mut Race) {
    race.tick_sim_only(&PlayerInputs::none());
}

#[test]
fn a_modules_lines_arrive_tagged_with_its_id_and_never_at_info() {
    let mut race = race(&[module("test.log", 3, 1, "hello")], true);
    tick(&mut race);
    let lines = race.core.sim.extensions.emitted_log();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].mod_id, "test.log");
    assert_eq!(lines[0].text, "hello");
    assert_eq!(
        lines[0].level,
        log::Level::Debug,
        "info is written down to debug"
    );
    let mut race = self::race(&[module("test.log", 2, 1, "careful")], true);
    tick(&mut race);
    assert_eq!(
        race.core.sim.extensions.emitted_log()[0].level,
        log::Level::Warn
    );
}

#[test]
fn the_race_cap_holds_and_the_drop_is_announced_once() {
    // 8 lines a tick is the per-call cap, so 40 ticks offer 320 against a 256 race cap.
    let mut race = race(&[module("test.log", 4, 8, "x")], true);
    let (mut kept, mut notices) = (0, 0);
    for _ in 0..40 {
        tick(&mut race);
        for line in race.core.sim.extensions.emitted_log() {
            if line.text == "x" {
                kept += 1;
            } else {
                assert!(line.text.contains("dropped"), "{}", line.text);
                notices += 1;
            }
        }
    }
    assert_eq!(kept, 256);
    assert_eq!(notices, 1, "the drop is said once, not every tick");
}

#[test]
fn a_tick_past_the_per_call_cap_says_once_that_it_dropped_lines() {
    let mut race = race(&[module("test.log", 4, 12, "x")], true);
    let mut notices = 0;
    let mut kept = 0;
    for _ in 0..3 {
        tick(&mut race);
        for line in race.core.sim.extensions.emitted_log() {
            if line.text == "x" {
                kept += 1;
            } else {
                notices += 1;
            }
        }
    }
    assert_eq!(kept, 3 * 8);
    assert_eq!(notices, 1);
}

#[test]
fn with_logging_off_nothing_is_emitted() {
    let mut race = race(&[module("test.log", 4, 3, "quiet")], false);
    for _ in 0..10 {
        tick(&mut race);
        assert!(race.core.sim.extensions.emitted_log().is_empty());
    }
}

#[test]
fn a_logging_module_hashes_and_replays_like_its_silent_twin() {
    let hashes = |sources: &[Source], logging: bool| {
        let mut race = race(sources, logging);
        let run = |race: &mut Race, n| {
            (0..n)
                .map(|_| {
                    tick(race);
                    race.core.sim.state_hash()
                })
                .collect::<Vec<_>>()
        };
        let mut hashes = run(&mut race, 30);
        let snapshot = race.snapshot_sim();
        hashes.extend(run(&mut race, 30));
        race.restore_sim(&snapshot);
        assert_eq!(run(&mut race, 30), hashes[30..], "the rollback re-run");
        hashes
    };
    let silent = hashes(&[module("test.log", 4, 0, "x")], false);
    let loud = hashes(&[module("test.log", 4, 8, "x")], true);
    let loud_off = hashes(&[module("test.log", 4, 8, "x")], false);
    assert_eq!(silent, loud, "calls compiled out vs calls made and emitted");
    assert_eq!(silent, loud_off, "and with the flag off");
}
