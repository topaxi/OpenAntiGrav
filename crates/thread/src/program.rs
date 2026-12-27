//! The program's own pages, brought into memory at a moment nobody waits for them.
//!
//! Every desktop and mobile system reads a program from the drive a piece at a time, when the
//! piece first runs, and may drop it again when memory is short. Code that runs once in minutes is
//! then read from the drive by the thread that needs it, and a drive that has gone to sleep takes
//! tens of milliseconds to answer. [`load_program_ahead`] asks for all of it at once, on the
//! background worker (`docs/architecture/program-pages.md`).
//!
//! Each system's module lists what is loaded (`modules`) and makes the request (`ask`); what is
//! asked for, and in what steps, is decided here. In the browser nothing happens: the module is in
//! memory whole.

#![cfg_attr(not(any(unix, windows)), allow(dead_code))]

use std::ops::Range;

#[cfg(any(target_os = "macos", target_os = "ios"))]
#[path = "program/apple.rs"]
mod system;
#[cfg(any(target_os = "linux", target_os = "android"))]
#[path = "program/linux.rs"]
mod system;
#[cfg(windows)]
#[path = "program/windows.rs"]
mod system;
#[cfg(not(any(
    target_os = "linux",
    target_os = "android",
    target_os = "macos",
    target_os = "ios",
    windows
)))]
mod system {
    pub(super) fn modules() -> Vec<super::Module> {
        Vec::new()
    }

    pub(super) fn ask(_part: std::ops::Range<usize>) -> std::io::Result<super::Answer> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

/// A library bigger than this is left alone: the shader compiler a driver links and the text
/// tables are hundreds of megabytes that a race does not run. **Chosen, not measured.**
const LIBRARY_MAX_BYTES: usize = 24 << 20;

/// How much one request covers, so that none holds the process's memory map for long. **Chosen,
/// not measured.**
const STEP_BYTES: usize = 2 << 20;

/// The program or one library, as it lies in memory.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Module {
    /// The module this code is in, which is never unloaded.
    program: bool,
    /// Its parts that are read and never written.
    parts: Vec<Range<usize>>,
}

/// What a system did with a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // each system gives one or two of them
enum Answer {
    /// The pages are in memory.
    Loaded,
    /// The system has taken a hint and may act on it.
    Hinted,
}

/// Brings the program and its smaller libraries into memory, on the background worker. Call it
/// where a load starts that a time-critical stretch follows. Where everything is in memory already
/// it costs the worker a few milliseconds.
pub fn load_program_ahead() {
    #[cfg(not(target_arch = "wasm32"))]
    crate::background().detach(|| {
        let start = std::time::Instant::now();
        let bytes = load();
        log::debug!(
            "program pages: {} MiB asked for in {:?}",
            bytes >> 20,
            start.elapsed()
        );
    });
}

/// Asks for every wanted part and answers how many bytes the system accepted.
fn load() -> usize {
    let mut accepted = 0;
    for module in wanted(system::modules()) {
        for part in &module.parts {
            for start in part.clone().step_by(STEP_BYTES) {
                let step = start..part.end.min(start + STEP_BYTES);
                match system::ask(step.clone()) {
                    Ok(Answer::Loaded) => {}
                    // Only the program's own pages are read here: a library may be unloaded by
                    // another thread at any time.
                    Ok(Answer::Hinted) if module.program => read_each_page(step.clone()),
                    Ok(Answer::Hinted) => {}
                    Err(why) => {
                        log::debug!("program pages: one part left alone: {why}");
                        break;
                    }
                }
                accepted += step.len();
            }
        }
    }
    accepted
}

/// The program, and the libraries small enough.
fn wanted(modules: Vec<Module>) -> impl Iterator<Item = Module> {
    modules.into_iter().filter(|module| {
        module.program || module.parts.iter().map(Range::len).sum::<usize>() <= LIBRARY_MAX_BYTES
    })
}

/// Reads one byte of every page of `part`, which must be a readable part of the program itself.
#[allow(unsafe_code)]
fn read_each_page(part: Range<usize>) {
    /// The smallest page any of these systems has.
    const PAGE_BYTES: usize = 4096;
    for at in part.step_by(PAGE_BYTES) {
        // SAFETY: the caller's part is a readable segment of the module this code runs from, which
        // stays mapped for as long as the code runs and is never written.
        unsafe { std::ptr::with_exposed_provenance::<u8>(at).read_volatile() };
    }
}

/// An address inside this program's code, by which a system's list tells the program apart.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn address_in_program() -> usize {
    load_program_ahead as fn() as usize
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
