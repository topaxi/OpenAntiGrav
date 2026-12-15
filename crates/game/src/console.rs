//! A Windows build is a window program (`windows_subsystem = "windows"`), so a double-click opens
//! no console beside the game. Started from a terminal it would print nothing, so [`attach_parent`]
//! joins the terminal that started it: `oag-game --help` and the log lines show there
//! (`docs/tools/oag-game.md`, "Windows: no console window").
//!
//! A terminal does not wait for a window program: the prompt returns at once and the output follows
//! it. Redirected output (`> file`, a pipe) is left as it is.

use std::ffi::c_void;
use std::os::windows::io::IntoRawHandle;

const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
const STD_ERROR_HANDLE: u32 = -12i32 as u32;

#[allow(unsafe_code)]
unsafe extern "system" {
    fn AttachConsole(process: u32) -> i32;
    fn GetStdHandle(which: u32) -> *mut c_void;
    fn SetStdHandle(which: u32, handle: *mut c_void) -> i32;
}

#[allow(unsafe_code)]
fn missing(which: u32) -> bool {
    // SAFETY: a plain query of this process's own standard handle.
    let handle = unsafe { GetStdHandle(which) };
    handle.is_null() || handle as isize == -1
}

/// Joins the parent's console and points the standard output and error at it, unless they already
/// go somewhere. Does nothing when there is no parent console (a double-click).
#[allow(unsafe_code)]
pub fn attach_parent() {
    if !missing(STD_OUTPUT_HANDLE) && !missing(STD_ERROR_HANDLE) {
        return;
    }
    // SAFETY: no pointers; fails when the parent has no console.
    if unsafe { AttachConsole(ATTACH_PARENT_PROCESS) } == 0 {
        return;
    }
    for which in [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        if !missing(which) {
            continue;
        }
        if let Ok(console) = std::fs::OpenOptions::new().write(true).open("CONOUT$") {
            // SAFETY: the handle is owned and kept open for the life of the process.
            unsafe { SetStdHandle(which, console.into_raw_handle()) };
        }
    }
}
