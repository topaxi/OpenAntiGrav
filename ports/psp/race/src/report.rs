//! The lines a run says, on the screen and in a file on the card.
//!
//! A race's report is appended, one block a race, so an earlier race's figures stay. While a
//! race runs, the card is written on a thread of its own: opening, writing and closing a file
//! on a Memory Stick takes longer than a picture.

use alloc::boxed::Box;
use core::ffi::{CStr, c_void};
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::format;
use std::string::String;
use std::sync::OnceLock;
use std::vec::Vec;

use psp::sys::{self, IoOpenFlags, SceUid, ThreadAttributes};

use crate::{Second, now, platform, quick, vblank};

/// What the last write of the other thread took, in microseconds.
static LAST_WRITE: AtomicU32 = AtomicU32::new(0);

/// Whether the last write of the other thread failed.
static FAILED: AtomicBool = AtomicBool::new(false);

/// The program's own folder, with its slash. A new thread of the PSP has no working directory,
/// so the other thread opens the file by its whole path.
static FOLDER: OnceLock<String> = OnceLock::new();

/// The program's own folder, where the firmware said it.
pub fn folder() -> Option<&'static str> {
    FOLDER.get().map(String::as_str)
}

/// Takes the folder from the path the program was started by, which the firmware hands `main`.
pub fn set_folder(started_by: &[u8]) {
    let path = started_by
        .split(|byte| *byte == 0)
        .next()
        .unwrap_or_default();
    if let Some(end) = path.iter().rposition(|byte| *byte == b'/')
        && let Ok(folder) = core::str::from_utf8(&path[..=end])
    {
        FOLDER.set(folder.into()).ok();
    }
}

/// Lines on the screen and, at every save, in a file.
pub struct Report {
    pub lines: Vec<String>,
    file: &'static CStr,
    /// A player's run: its lines go to the file and leave the screen alone.
    quiet: bool,
    /// Whether a save adds the new lines to the file instead of writing it anew.
    appends: bool,
    /// The lines already in the file, for an appended one.
    saved: usize,
    /// The thread writing the file, while it does, where its lines begin, and the job it writes.
    writing: Option<(SceUid, usize, *mut Write)>,
}

/// A write handed to the other thread.
struct Write {
    /// Ends in a nul.
    path: Vec<u8>,
    appends: bool,
    text: String,
}

impl Report {
    /// A report into `file`. A `quick.txt` with a tick count is a run that measures, whose
    /// lines the screen shows as well.
    pub fn new(file: &'static CStr) -> Self {
        Self {
            lines: Vec::new(),
            file,
            quiet: quick().0 == 0,
            appends: false,
            saved: 0,
            writing: None,
        }
    }

    /// A report whose saves add to what `file` holds.
    pub fn appending(file: &'static CStr) -> Self {
        let mut report = Self::new(file);
        report.appends = true;
        report
    }

    pub fn say(&mut self, line: String) {
        if !self.quiet {
            screen_println!("{}", line);
        }
        self.lines.push(line);
    }

    /// The rows of `seconds` from `written` on.
    pub fn table(&mut self, seconds: &[Second], written: &mut usize) {
        for (at, second) in seconds.iter().enumerate().skip(*written) {
            self.lines.push(second.line(at));
        }
        *written = seconds.len();
    }

    /// Waits for a write that is still going.
    fn settle(&mut self) {
        if let Some((thread, from, job)) = self.writing.take() {
            platform::join(thread);
            // SAFETY: `write_thread` has joined and only borrowed `job`; ownership returns here.
            unsafe { drop(Box::from_raw(job)) };
            // What did not reach the card goes with the next save.
            if FAILED.swap(false, Ordering::Relaxed) {
                self.saved = from;
                self.lines.push("a write to the card failed".into());
            }
        }
    }

    fn pending(&mut self, folder: &str) -> Write {
        let from = if self.appends { self.saved } else { 0 };
        let mut text = String::new();
        for line in &self.lines[from..] {
            text.push_str(line);
            text.push('\n');
        }
        self.saved = self.lines.len();
        let name = self.file.to_str().unwrap_or_default();
        let mut path = format!("{folder}{name}").into_bytes();
        path.push(0);
        Write {
            path,
            appends: self.appends,
            text,
        }
    }

    /// Writes now, on this thread.
    pub fn save(&mut self) {
        self.settle();
        // Relative: this thread stands in the program's folder.
        write(&self.pending(""));
    }

    /// Writes on another thread, for a race that is being drawn. What it took is in the next
    /// block of lines.
    pub fn save_aside(&mut self) {
        self.settle();
        let last = LAST_WRITE.swap(0, Ordering::Relaxed);
        if last > 0 {
            self.lines.push(format!(
                "the last write to the card took {last} us, off the race"
            ));
        }
        let Some(folder) = FOLDER.get() else {
            self.save();
            return;
        };
        let asked = now();
        let from = self.saved;
        let job = Box::into_raw(Box::new(self.pending(folder)));
        // SAFETY: the kernel copies the pointer onto the new thread's stack; `write_thread` only
        // borrows it until `settle` joins and drops it.
        unsafe {
            let thread = sys::sceKernelCreateThread(
                c"report".as_ptr().cast(),
                write_thread,
                // Behind the race: it runs while the race waits for the screen.
                48,
                0x4000,
                ThreadAttributes::empty(),
                core::ptr::null_mut(),
            );
            let started = thread.0 >= 0
                && sys::sceKernelStartThread(
                    thread,
                    size_of::<*mut Write>(),
                    (&raw const job).cast_mut().cast(),
                ) >= 0;
            if started {
                self.writing = Some((thread, from, job));
            } else {
                if thread.0 >= 0 {
                    sys::sceKernelDeleteThread(thread);
                }
                if !write(&Box::from_raw(job)) {
                    self.saved = from;
                }
            }
        }
        let handed = now().wrapping_sub(asked);
        self.lines
            .push(format!("handing that write over took {handed} us"));
    }

    pub fn stop(&mut self, why: &str) -> ! {
        self.quiet = false;
        self.say(why.into());
        self.say("HOME quits.".into());
        self.save();
        loop {
            vblank();
        }
    }
}

impl Drop for Report {
    fn drop(&mut self) {
        self.settle();
    }
}

/// Whether the whole of it was written.
fn write(job: &Write) -> bool {
    let mode = if job.appends {
        IoOpenFlags::APPEND
    } else {
        IoOpenFlags::TRUNC
    };
    // SAFETY: the path ends in a nul and the handle is closed.
    unsafe {
        let file = sys::sceIoOpen(
            job.path.as_ptr(),
            IoOpenFlags::WR_ONLY | IoOpenFlags::CREAT | mode,
            0o777,
        );
        if file.0 < 0 {
            return false;
        }
        let written = sys::sceIoWrite(file, job.text.as_ptr().cast(), job.text.len());
        sys::sceIoClose(file);
        usize::try_from(written).is_ok_and(|written| written == job.text.len())
    }
}

unsafe extern "C" fn write_thread(_: usize, args: *mut c_void) -> i32 {
    let started = now();
    // SAFETY: the pointer `save_aside` copied here stays live until `settle` joins this thread;
    // borrowing avoids any allocation or deallocation off the main thread.
    let job = unsafe { &*(*args.cast::<*mut Write>()) };
    FAILED.store(!write(job), Ordering::Relaxed);
    LAST_WRITE.store(now().wrapping_sub(started).max(1), Ordering::Relaxed);
    0
}
