//! The player's choice between a fast processor and a long battery, kept in `settings.toml`
//! beside `EBOOT.PBP`, and the processor's clock, which goes back to what it was on leaving.

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, Ordering};

use psp::sys::{self, ThreadAttributes};

const FILE: &core::ffi::CStr = c"settings.toml";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Power {
    /// 333 MHz, a picture at every blank it is ready for.
    Performance,
    /// 222 MHz, a picture at every second blank.
    Battery,
}

impl Power {
    /// The choice kept on the card; [`Power::Performance`] where there is none to read.
    pub fn kept() -> Self {
        let text = std::fs::read_to_string("settings.toml").unwrap_or_default();
        let battery = text.lines().any(|line| {
            line.split_once('=').is_some_and(|(key, value)| {
                key.trim() == "power" && value.trim().trim_matches('"') == "battery"
            })
        });
        if battery {
            Self::Battery
        } else {
            Self::Performance
        }
    }

    /// Writes the choice to the card. A card that takes nothing leaves the choice for this
    /// run alone.
    pub fn keep(self) {
        let word = match self {
            Self::Performance => "performance",
            Self::Battery => "battery",
        };
        let text = std::format!("power = \"{word}\"\n");
        // SAFETY: the path ends in a nul and the handle is closed.
        unsafe {
            let file = sys::sceIoOpen(
                FILE.as_ptr().cast(),
                sys::IoOpenFlags::WR_ONLY | sys::IoOpenFlags::CREAT | sys::IoOpenFlags::TRUNC,
                0o777,
            );
            if file.0 >= 0 {
                sys::sceIoWrite(file, text.as_ptr().cast(), text.len());
                sys::sceIoClose(file);
            }
        }
    }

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
            32,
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
    let found = FOUND.load(Ordering::Relaxed);
    if found > 0 {
        set_clock(found);
    }
    // SAFETY: ends the program.
    unsafe { sys::sceKernelExitGame() };
    0
}
