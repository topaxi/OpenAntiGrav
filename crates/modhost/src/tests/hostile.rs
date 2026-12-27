//! What a module that means harm is held to: the whole list of what it can call, its size
//! before a compile, and how long one call can hold the machine
//! (`docs/architecture/wasm-extensions/sandbox.md`).

use std::time::{Duration, Instant};

use super::*;

/// No clock, thread, file or socket, and nothing a guest could time itself with: adding a host
/// function fails here until its reason is written down with it.
#[test]
fn a_guest_can_call_two_functions_and_no_others() {
    let engine = build_engine(cfg!(feature = "pulley")).unwrap();
    let linker = host_functions(&engine).unwrap();
    let mut store = Store::new(
        &engine,
        HostData {
            limits: StoreLimitsBuilder::new().build(),
            rng: None,
            log: Log::default(),
        },
    );
    let mut found: Vec<String> = linker
        .iter(&mut store)
        .map(|(module, name, _)| format!("{module}.{name}"))
        .collect();
    found.sort();
    assert_eq!(found, ["oag.log", "oag.rng_next"]);
    assert_eq!(IMPORTS.len(), found.len());
}

/// The size is judged before the engine exists, so an oversized module costs nothing.
#[test]
fn a_module_past_the_size_limit_is_refused_before_anything_is_compiled() {
    let huge = vec![0; MAX_MODULE_BYTES + 1];
    assert_eq!(
        Module::compile(&huge, Limits::default()).unwrap_err(),
        LoadError::TooLarge(MAX_MODULE_BYTES + 1)
    );
    assert_eq!(engines_created(), 0);
    // At the limit it is read (and is no module).
    assert!(matches!(
        Module::compile(&huge[1..], Limits::default()),
        Err(LoadError::Compile(_))
    ));
}

fn big_memory() -> Limits {
    Limits {
        memory_pages: MAX_MEMORY_PAGES,
        ..Limits::default()
    }
}

/// The time this thread has spent on a CPU, from Linux's scheduler statistics, which other
/// processes' load does not add to; `None` elsewhere, where the wall clock stands in.
fn thread_cpu() -> Option<Duration> {
    let stat = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    stat.split_whitespace()
        .next()?
        .parse()
        .ok()
        .map(Duration::from_nanos)
}

/// One call of `body` over a full-sized memory: how it ended and the CPU time it took.
fn held(body: &str) -> (Result<(), Fault>, Duration) {
    let wasm = module(&format!(
        r#"(module
            (import "oag" "log" (func $log (param i32 i32 i32)))
            (memory (export "memory") 256 256)
            (table $t 10000 funcref)
            (func (export "oag_abi") (result i32) i32.const {{ABI_WORD}})
            (func (export "oag_io") (result i32) i32.const 1024)
            (func $deep (param i32) (result i32)
              (i32.add (call $deep (i32.add (local.get 0) (i32.const 1))) (i32.const 1)))
            (func (export "tick") (result i32) {body}))"#
    ));
    let module = Module::compile(&wasm, big_memory()).unwrap();
    let (start, cpu) = (Instant::now(), thread_cpu());
    let ended = module
        .tick(
            &observe(0),
            &mut [0; 64],
            &mut oag_core::Rng::new(1),
            &mut Vec::new(),
        )
        .map(|_| ())
        .map_err(|(fault, _)| fault);
    let took = match (cpu, thread_cpu()) {
        (Some(before), Some(after)) => after - before,
        _ => start.elapsed(),
    };
    (ended, took)
}

/// Work whose size is an operand (filling, copying, logging) is charged by its size or held to
/// a small one, so no loop of it outlasts the fuel. The bound is on CPU time, so a loaded
/// machine does not decide it, and on the best of up to three calls, for where only the wall
/// clock is to be had. It is far above what any of them takes and far below what they take
/// uncharged (seconds).
#[test]
fn no_single_call_holds_the_machine() {
    let all = 256 * 65_536 - 2_048;
    for (what, body) in [
        (
            "fill",
            format!("(loop $l (memory.fill (i32.const 2048) (i32.const 7) (i32.const {all})) (br $l)) i32.const 0"),
        ),
        (
            "copy",
            format!("(loop $l (memory.copy (i32.const 2048) (i32.const 2049) (i32.const {})) (br $l)) i32.const 0", all - 1),
        ),
        (
            "table fill",
            "(loop $l (table.fill $t (i32.const 0) (ref.null func) (i32.const 10000)) (br $l)) i32.const 0".to_string(),
        ),
        (
            "log",
            format!("(loop $l (call $log (i32.const 4) (i32.const 2048) (i32.const {all})) (br $l)) i32.const 0"),
        ),
        // Fuel is looked at on loop headers and calls; these have neither.
        (
            "fills in a row",
            format!(
                "{} i32.const 0",
                format!("(memory.fill (i32.const 2048) (i32.const 7) (i32.const {all}))").repeat(500)
            ),
        ),
        (
            "copies in a row",
            format!(
                "{} i32.const 0",
                format!("(memory.copy (i32.const 2048) (i32.const 2049) (i32.const {}))", all - 1)
                    .repeat(500)
            ),
        ),
        ("spin", "(loop $l (br $l)) i32.const 0".to_string()),
    ] {
        let bound = Duration::from_millis(500);
        let mut best = Duration::MAX;
        for _ in 0..3 {
            let (ended, took) = held(&body);
            assert_eq!(ended, Err(Fault::OutOfFuel), "{what}");
            best = best.min(took);
            if best < bound {
                break;
            }
        }
        eprintln!("{what}: {best:?}");
        assert!(best < bound, "{what} took {best:?}");
    }
}

/// Recursion without end is a fault like any other on a thread with the standard library's
/// default stack, the least any race runs on, and not the process's end.
#[test]
fn endless_recursion_is_a_fault_on_a_default_thread() {
    let ended = std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(|| held("(call $deep (i32.const 0))").0)
        .unwrap()
        .join()
        .expect("the thread lives");
    assert!(
        matches!(ended, Err(Fault::Trap(_) | Fault::OutOfFuel)),
        "{ended:?}"
    );
}

/// The wall time of compiling the worst modules of the largest size found, printed for
/// `sandbox.md`: `OAG_SWEEP=1 cargo nextest run --release -p oag-modhost --run-ignored all \
/// --no-capture -E 'test(compile_time)'`.
#[test]
#[ignore = "a scratch sweep: prints only; set OAG_SWEEP to run it"]
fn compile_time_of_the_largest_modules() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    type Shape = fn(usize) -> String;
    let shapes: [(&str, Shape); 4] = [
        ("many small functions", |n| {
            "(func (param i32) (result i32) local.get 0)".repeat(n)
        }),
        ("one long function", |n| {
            format!(
                "(func (param i32) (result i32) local.get 0 {})",
                "i32.const 3 i32.mul ".repeat(n)
            )
        }),
        ("one function of loads and stores", |n| {
            format!(
                "(func (param i32) {})",
                "local.get 0 local.get 0 i32.load i32.store ".repeat(n)
            )
        }),
        ("nested branches", |n| {
            format!(
                "(func (param i32) {})",
                "block local.get 0 br_if 0 local.get 0 i32.const 1 i32.add local.set 0 end "
                    .repeat(n)
            )
        }),
    ];
    for (what, shape) in shapes {
        let size = |n: usize| guest_with(&shape(n)).len();
        let each = (size(2_000) - size(1_000)).div_ceil(1_000);
        let wasm = guest_with(&shape((MAX_MODULE_BYTES - 4_096) / each));
        let start = Instant::now();
        let ended = Module::compile(&wasm, Limits::default()).map(|_| ());
        eprintln!(
            "{what}: {} bytes in {:?}, {ended:?}",
            wasm.len(),
            start.elapsed()
        );
    }
}

fn guest_with(functions: &str) -> Vec<u8> {
    module(&format!(
        r#"(module
            (memory (export "memory") 1)
            (func (export "oag_abi") (result i32) i32.const {{ABI_WORD}})
            (func (export "oag_io") (result i32) i32.const 1024)
            (func (export "tick") (result i32) i32.const 0)
            {functions})"#
    ))
}
