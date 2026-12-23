//! A thread with a stated stack budget, for work that must stay shallow.

/// What a race load may use of its thread's stack. 37.5 % of Rust's 2 MiB default, which every
/// thread that loads without asking for more gets (`docs/architecture/workspace-layout.md`, "The
/// race load's thread stack", for the peaks measured against it).
pub const LOAD_STACK_BUDGET: usize = 768 << 10;

/// Runs a race load on a thread with [`LOAD_STACK_BUDGET`] of stack and returns its result.
///
/// Past the budget the process aborts with `thread 'load-stack-budget-768-KiB' has overflowed its
/// stack`: shrink the frames of the load rather than raise the budget. Sized for the `dev`
/// profile `just test-data` builds; `quick` frames are about twice as large and do not fit.
///
/// # Panics
///
/// The thread could not be started, or `load` panicked.
pub fn within_load_stack_budget<R: Send>(load: impl FnOnce() -> R + Send) -> R {
    std::thread::scope(|scope| {
        let worker = std::thread::Builder::new()
            .name("load-stack-budget-768-KiB".to_string())
            .stack_size(LOAD_STACK_BUDGET)
            .spawn_scoped(scope, load)
            .expect("starting the budget thread");
        worker
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}
