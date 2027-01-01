//! The buttons from a PC, for a program started over USB by `PSPLINK` (`ports/psp/README.md`,
//! "Tests over USB"). A program started off the memory stick never reads them.

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};

use psp::sys::{self, CtrlButtons, IoOpenFlags, IoWhence, SceCtrlData, ThreadAttributes};

/// The PC's folder, as `PSPLINK` names it.
const HOST: &str = "host0:";
/// How often the file is read again.
const EVERY_US: u32 = 30_000;
/// A stick at rest, on both axes.
const REST: u32 = 0x8080;

static BUTTONS: AtomicU32 = AtomicU32::new(0);
/// The stick, x in the low byte and y above it.
static STICK: AtomicU32 = AtomicU32::new(REST);

/// Whether the program was started from the PC. Its races are silent: the firmware's mixer waits
/// for the Media Engine for ever there (`ports/psp/README.md`, "Tests over USB").
pub fn over_usb() -> bool {
    crate::report::folder().is_some_and(|folder| folder.starts_with(HOST))
}

/// Follows `pad.bin` in the program's own folder when that folder is the PC's and has one:
/// the buttons as the firmware's own 32 bits, then the stick's x and y, one byte each.
pub fn start() {
    let Some(folder) = crate::report::folder().filter(|folder| folder.starts_with(HOST)) else {
        return;
    };
    let path = format!("{folder}pad.bin\0");
    // SAFETY: `path` ends in a nul and outlives the call; the thread is handed its own copy of
    // the file's number.
    unsafe {
        let file = sys::sceIoOpen(path.as_ptr(), IoOpenFlags::RD_ONLY, 0);
        if file.0 < 0 {
            return;
        }
        let thread = sys::sceKernelCreateThread(
            c"oag_remote".as_ptr().cast(),
            follow,
            // Ahead of the race: it waits for the cable almost all the time.
            24,
            0x1000,
            ThreadAttributes::empty(),
            core::ptr::null_mut(),
        );
        if thread.0 >= 0 {
            sys::sceKernelStartThread(
                thread,
                size_of_val(&file),
                (&raw const file).cast_mut().cast(),
            );
        }
    }
}

unsafe extern "C" fn follow(_: usize, file: *mut c_void) -> i32 {
    // SAFETY: `start` handed the thread the open file's number.
    let file = unsafe { *file.cast::<sys::SceUid>() };
    loop {
        let mut state = [0u8; 6];
        // SAFETY: reads at most `state`'s own length into it.
        let read = unsafe {
            sys::sceIoLseek32(file, 0, IoWhence::Set);
            sys::sceIoRead(file, state.as_mut_ptr().cast(), state.len() as u32)
        };
        if read == state.len() as i32 {
            let [a, b, c, d, x, y] = state;
            BUTTONS.store(u32::from_le_bytes([a, b, c, d]), Ordering::Relaxed);
            STICK.store(u32::from(x) | u32::from(y) << 8, Ordering::Relaxed);
        }
        // SAFETY: a wait of this thread's own.
        unsafe { sys::sceKernelDelayThread(EVERY_US) };
    }
}

/// Adds what the PC holds down to what the hand does.
pub fn add_to(data: &mut SceCtrlData) {
    data.buttons |= CtrlButtons::from_bits_truncate(BUTTONS.load(Ordering::Relaxed));
    let stick = STICK.load(Ordering::Relaxed);
    if stick != REST {
        [data.lx, data.ly, ..] = stick.to_le_bytes();
    }
}
