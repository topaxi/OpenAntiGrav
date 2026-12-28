//! The player's choice between a fast processor and a long battery, and the processor's
//! clock, which goes back to what it was on leaving.

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use psp::sys::{self, ThreadAttributes};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Power {
    /// 333 MHz, a picture at every blank it is ready for.
    Performance,
    /// 222 MHz, a picture at every second blank.
    Battery,
}

impl Power {
    pub fn other(self) -> Self {
        match self {
            Self::Performance => Self::Battery,
            Self::Battery => Self::Performance,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Performance => "Performance (333 MHz, up to 60 pictures a second)",
            Self::Battery => "Battery (222 MHz, 30 pictures a second)",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::Performance => "PERFORMANCE",
            Self::Battery => "BATTERY",
        }
    }

    pub fn mhz(self) -> i32 {
        match self {
            Self::Performance => 333,
            Self::Battery => 222,
        }
    }

    /// The fewest blanks a picture stays on the screen.
    pub fn blanks(self) -> u32 {
        match self {
            Self::Performance => 1,
            Self::Battery => 2,
        }
    }
}

/// Sets the clock to one of the two the firmware offers games, and says what it is then.
pub fn set_clock(mhz: i32) -> i32 {
    // SAFETY: plain values.
    unsafe {
        sys::scePowerSetClockFrequency(mhz, mhz, mhz / 2);
        sys::scePowerGetCpuClockFrequencyInt()
    }
}

/// The clock at the program's start.
static FOUND: AtomicI32 = AtomicI32::new(0);
/// HOME was confirmed, and the program is about to end.
static LEAVING: AtomicBool = AtomicBool::new(false);
/// A race is running that has not been filed, or the records are being written.
static UNSAVED: AtomicBool = AtomicBool::new(false);
/// How long HOME waits for that, in 10 ms steps: then the program ends anyway.
const PATIENCE: u32 = 200;

/// A write to the card is running or waiting.
static WRITING: AtomicBool = AtomicBool::new(false);

/// Whether HOME asked the program to end: the race files what it has.
pub fn leaving() -> bool {
    LEAVING.load(Ordering::Relaxed)
}

/// Whether there is something HOME should wait for.
pub fn unsaved(is: bool) {
    UNSAVED.store(is, Ordering::Relaxed);
}

/// Whether the writing thread has work, which HOME waits for too.
pub fn writing(is: bool) {
    WRITING.store(is, Ordering::Relaxed);
}

/// Lets HOME end the program, which first puts back the clock found now. Call before the
/// first [`set_clock`].
pub fn restore_on_leaving() -> i32 {
    // SAFETY: the kernel copies the names; the two functions live as long as the program.
    unsafe {
        let found = sys::scePowerGetCpuClockFrequencyInt();
        FOUND.store(found, Ordering::Relaxed);
        let thread = sys::sceKernelCreateThread(
            c"exit_thread".as_ptr().cast(),
            wait_for_home,
            // Ahead of the race's thread, so that it cannot keep the program from ending.
            17,
            0x1000,
            ThreadAttributes::empty(),
            core::ptr::null_mut(),
        );
        sys::sceKernelStartThread(thread, 0, core::ptr::null_mut());
        found
    }
}

unsafe extern "C" fn wait_for_home(_: usize, _: *mut c_void) -> i32 {
    // SAFETY: registers this thread's own callback and sleeps, taking callbacks.
    unsafe {
        let id = sys::sceKernelCreateCallback(
            c"exit_callback".as_ptr().cast(),
            leave,
            core::ptr::null_mut(),
        );
        sys::sceKernelRegisterExitCallback(id);
        sys::sceKernelSleepThreadCB();
    }
    0
}

unsafe extern "C" fn leave(_: i32, _: i32, _: *mut c_void) -> i32 {
    LEAVING.store(true, Ordering::Relaxed);
    exit_program()
}

/// Ends the program from any thread: waits a while for a write of the save, puts the clock
/// back and returns to the system menu.
pub(crate) fn exit_program() -> ! {
    for _ in 0..PATIENCE {
        if !UNSAVED.load(Ordering::Relaxed) && !WRITING.load(Ordering::Relaxed) {
            break;
        }
        // SAFETY: a plain duration.
        unsafe { sys::sceKernelDelayThread(10_000) };
    }
    let found = FOUND.load(Ordering::Relaxed);
    if found > 0 {
        set_clock(found);
    }
    // SAFETY: ends the program.
    unsafe { sys::sceKernelExitGame() };
    loop {
        // SAFETY: the program is on its way out.
        unsafe { sys::sceKernelSleepThread() };
    }
}
