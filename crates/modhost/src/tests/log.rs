//! `oag.log`: a guest's lines come back as an output, capped, and the call has no result a
//! guest could branch on.

use super::*;

/// A guest that writes `lines` copies of `text` at `level` from memory offset 20000.
fn writer(level: i32, text: &str, lines: usize) -> Vec<u8> {
    module(&format!(
        r#"(module (import "oag" "log" (func $log (param i32 i32 i32)))
            (memory (export "memory") 1)
            (data (i32.const 20000) "{text}")
            (func (export "oag_abi") (result i32) i32.const {{ABI_WORD}})
            (func (export "oag_io") (result i32) i32.const 1024)
            (func (export "tick") (result i32)
                (local $n i32)
                (loop $again
                    (call $log (i32.const {level}) (i32.const 20000) (i32.const {len}))
                    (local.set $n (i32.add (local.get $n) (i32.const 1)))
                    (br_if $again (i32.lt_u (local.get $n) (i32.const {lines}))))
                i32.const 0))"#,
        len = text.len()
    ))
}

fn run(wasm: &[u8]) -> (Result<Cost, (Fault, Cost)>, Log) {
    let module = Module::compile(wasm, Limits::default()).unwrap();
    let mut log = Log::default();
    let outcome = module.tick_logged(
        &observe(0),
        &mut [0; 8],
        &mut oag_core::Rng::new(1),
        &mut Vec::new(),
        &mut log,
    );
    (outcome, log)
}

#[test]
fn a_guests_line_comes_back_with_its_level_and_text() {
    let (outcome, log) = run(&writer(4, "hello", 1));
    assert!(outcome.is_ok());
    assert_eq!(
        log.lines,
        vec![LogLine {
            level: 4,
            text: "hello".to_string()
        }]
    );
    assert_eq!(log.dropped, 0);
}

#[test]
fn lines_past_the_per_call_cap_are_counted_not_kept() {
    // The numbers are the documented contract (8 a call), not the constant.
    let (outcome, log) = run(&writer(4, "x", 13));
    assert!(outcome.is_ok());
    assert_eq!(log.lines.len(), 8);
    assert_eq!(log.dropped, 5);
}

#[test]
fn a_long_line_is_cut_and_an_unreadable_one_is_dropped_without_a_fault() {
    let (outcome, log) = run(&writer(4, &"a".repeat(256 + 40), 1));
    assert!(outcome.is_ok());
    assert_eq!(log.lines[0].text.len(), 256);
    // A level outside 1..=5 and a range past memory cost the guest nothing and keep nothing.
    for wasm in [
        writer(0, "x", 1),
        writer(9, "x", 1),
        module(
            r#"(module (import "oag" "log" (func $log (param i32 i32 i32)))
            (memory (export "memory") 1)
            (func (export "oag_abi") (result i32) i32.const {ABI_WORD})
            (func (export "oag_io") (result i32) i32.const 1024)
            (func (export "tick") (result i32)
                (call $log (i32.const 4) (i32.const 65000) (i32.const 4000))
                i32.const 0))"#,
        ),
    ] {
        let (outcome, log) = run(&wasm);
        assert!(outcome.is_ok(), "a bad line must not trap");
        assert!(log.lines.is_empty());
        assert_eq!(log.dropped, 1);
    }
}

#[test]
fn a_faulting_call_still_hands_back_the_lines_it_wrote() {
    let wasm = module(
        r#"(module (import "oag" "log" (func $log (param i32 i32 i32)))
            (memory (export "memory") 1)
            (data (i32.const 20000) "last words")
            (func (export "oag_abi") (result i32) i32.const {ABI_WORD})
            (func (export "oag_io") (result i32) i32.const 1024)
            (func (export "tick") (result i32)
                (call $log (i32.const 2) (i32.const 20000) (i32.const 10))
                unreachable))"#,
    );
    let (outcome, log) = run(&wasm);
    assert!(outcome.is_err());
    assert_eq!(log.lines[0].text, "last words");
}

#[test]
fn log_with_a_result_is_refused_at_load() {
    let wasm = module(
        r#"(module (import "oag" "log" (func (param i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (func (export "oag_abi") (result i32) i32.const {ABI_WORD})
            (func (export "oag_io") (result i32) i32.const 1024)
            (func (export "tick") (result i32) i32.const 0))"#,
    );
    assert!(matches!(
        Module::compile(&wasm, Limits::default()),
        Err(LoadError::Import(e)) if e.contains("oag.log")
    ));
}
