//! The card's writes, off the frame thread and one at a time, and the desktop's notice over
//! them (`docs/ui/save-notice.md`, "The consoles"). The queue, the notice and the question are
//! `n3ds_drive::saving`'s; here are the thread, the stick's painter and the program's one of
//! each. Every call is the main thread's.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use n3ds_drive::saving::{self, File, GRID, Queue, Rigged, Saving};
use n3ds_drive::ui::Screen;
use oag_core::buttons::Input;
use oag_records::copies::{self, Slot};
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui::menu::Skin;
use oag_ui::quads::HudStretch;
use psp::sys::{self, SceUid, ThreadAttributes};

use crate::pages::{self, Band};
use crate::records::{SAVE_TEST, Stick};
use crate::{platform, power, report};

/// A write handed to the other thread, which leaves its lines here.
struct Job {
    folder: &'static str,
    name: &'static str,
    text: String,
    rigged: Rigged,
    fail: bool,
    /// The write ends a test file, which is removed again.
    test: bool,
    written: bool,
    lines: Vec<String>,
    done: AtomicBool,
}

impl Job {
    fn run(&mut self) {
        let started = crate::now();
        let mut stick = Stick {
            folder: self.folder,
            name: self.name,
        };
        let name = self.name;
        let said = self.rigged.save(
            self.fail,
            &mut stick,
            &self.text,
            // SAFETY: a plain duration.
            |ms| unsafe {
                sys::sceKernelDelayThread(ms * 1000);
            },
            |line| screen_println!("{}", line),
        );
        self.lines = match said {
            Ok(mut lines) => {
                let took = crate::now().wrapping_sub(started);
                lines.push(format!("{name} written in {took} us, off the frame thread"));
                self.written = true;
                lines
            }
            Err(why) => alloc::vec![format!("{name} not written: {why}")],
        };
        if self.test {
            for slot in [Slot::Main, Slot::Second] {
                stick.remove(slot);
            }
        }
        self.done.store(true, Ordering::Release);
    }
}

struct Saver {
    queue: Queue,
    rigged: Rigged,
    writing: Option<(SceUid, File, *mut Job)>,
    /// A save test's file, waiting for the thread to be free.
    test: Option<String>,
    notice: Option<Notice>,
    lines: Vec<String>,
    last: u32,
}

struct Notice {
    saving: Saving,
    screen: Screen,
    sheet: Vec<Band>,
    /// The built-in face, read the first time the line is drawn.
    font: Vec<Band>,
}

static SAVER: AtomicPtr<Saver> = AtomicPtr::new(core::ptr::null_mut());

/// The program's one saver; made at the first use.
fn saver() -> &'static mut Saver {
    let mut at = SAVER.load(Ordering::Relaxed);
    if at.is_null() {
        let mut rigged = Rigged::default();
        for word in n3ds_drive::words::quick().iter() {
            rigged.take(word);
        }
        at = Box::into_raw(Box::new(Saver {
            queue: Queue::default(),
            rigged,
            writing: None,
            test: None,
            notice: None,
            lines: Vec::new(),
            last: crate::now(),
        }));
        SAVER.store(at, Ordering::Relaxed);
    }
    // SAFETY: only the main thread calls in here, and no call keeps the reference past its end.
    unsafe { &mut *at }
}

/// Loads the icon of the game at `source` and takes `quick.txt`'s words.
#[inline(never)]
pub fn begin(source: &str, title: &'static oag_title::Title) {
    let mut lines = Vec::new();
    let picture = oag_assets::Archives::open(source, title)
        .map_err(|e| format!("the disc: {e}"))
        .and_then(|mut archives| saving::stick(&mut archives, title, &mut lines));
    let sheet = saving::sheet(title, picture, &mut lines);
    let mut saving = Saving::new(title, sheet);
    let sheet = match pages::sheet_bands(saving.pictures()) {
        Ok(bands) => bands,
        Err(why) => {
            lines.push(format!("save icon: {why}"));
            Vec::new()
        }
    };
    saving.release_pixels();
    let saver = saver();
    saver.lines.extend(lines);
    saver.notice = Some(Notice {
        saving,
        screen: Screen::default(),
        sheet,
        font: Vec::new(),
    });
}

/// `text` is to be written; the write starts now or after the one that runs.
pub fn push(file: File, text: String) {
    let saver = saver();
    power::writing(true);
    saver.queue.push(file, text);
    saver.pump();
}

/// A save of `file` that cannot be made at all.
pub fn lost(file: File) {
    saver().queue.lost(file);
}

/// The text of `file` the card has not taken yet.
pub fn latest(file: File) -> Option<String> {
    saver().queue.latest(file).map(ToString::to_string)
}

/// A save test's file, written and removed once nothing else is.
pub fn test(text: String) {
    let saver = saver();
    saver.test = Some(text);
    power::writing(true);
    saver.pump();
}

/// Once a picture: ends a finished write, starts the next, and moves the notice's clock. The
/// lines to log.
pub fn frame() -> Vec<String> {
    let saver = saver();
    let now = crate::now();
    let us = now.wrapping_sub(core::mem::replace(&mut saver.last, now));
    saver.pump();
    if let Some(notice) = &mut saver.notice {
        notice.saving.advance(us, &saver.queue);
    }
    core::mem::take(&mut saver.lines)
}

/// Waits for every write, as the program is left.
pub fn flush() {
    saving::LEAVING.store(true, Ordering::Relaxed);
    let saver = saver();
    while saver.writing.is_some() || saver.queue.busy() || saver.test.is_some() {
        if let Some((thread, _, _)) = saver.writing {
            platform::join(thread);
        }
        saver.pump();
    }
}

/// Puts up the question about a failed save, where the menu is `free`; whether it is up, taking
/// the presses of `input`.
pub fn ask(free: bool, strings: &StringTable, input: &mut Input) -> bool {
    let saver = saver();
    let Some(notice) = &mut saver.notice else {
        return false;
    };
    let was = notice.saving.asks();
    notice.saving.ask(&saver.queue, free, strings);
    if !was && !notice.saving.asks() {
        return false;
    }
    if was {
        notice.saving.press(input, &mut saver.queue);
        saver.pump();
    }
    true
}

/// The question over the page, in the menu's own skin.
pub fn question(skin: &Skin) -> Vec<Draw> {
    saver()
        .notice
        .as_ref()
        .map_or_else(Vec::new, |notice| notice.saving.question(skin))
}

/// The icon or the failure's line into the frame being built, over everything drawn so far.
pub fn paint(racing: bool, footer: &[[f32; 4]], strings: &StringTable) {
    let Some(notice) = &mut saver().notice else {
        return;
    };
    let list = notice.saving.draws(racing, footer, strings);
    submit(notice, &list);
}

/// The boot notice's icon `ticks` after it came up.
pub fn paint_boot_icon(rect: [f32; 4], ticks: u32) {
    let Some(notice) = &mut saver().notice else {
        return;
    };
    let list: Vec<Draw> = notice.saving.boot_icon(rect, ticks).into_iter().collect();
    submit(notice, &list);
}

fn submit(notice: &mut Notice, list: &[Draw]) {
    if list.is_empty() {
        return;
    }
    if notice.font.is_empty() {
        notice.font = pages::glyph_bands(oag_ui::font::builtin()).unwrap_or_default();
    }
    notice.screen.clear();
    notice
        .screen
        .list(list, oag_ui::font::builtin(), 0, HudStretch::default());
    pages::submit(
        &notice.screen,
        GRID,
        [&notice.sheet, &notice.font, &[], &[]],
    );
}

impl Saver {
    /// Takes the finished write and starts the next.
    fn pump(&mut self) {
        if let Some((thread, file, job)) = self.writing {
            // SAFETY: the job lives until its thread is joined below.
            if !unsafe { (*job).done.load(Ordering::Acquire) } {
                return;
            }
            platform::join(thread);
            self.writing = None;
            // SAFETY: the writing thread has ended, so the job is this thread's again.
            let job = unsafe { Box::from_raw(job) };
            self.lines.extend(job.lines);
            if !job.test {
                self.queue.done(file, job.written);
            }
        }
        let folder = report::folder().unwrap_or_default();
        let next = if let Some(text) = self.test.take() {
            Some((File::Records, SAVE_TEST, text, true))
        } else {
            self.queue.start().map(|(file, text)| {
                let name = match file {
                    File::Records => crate::records::records_name(),
                    File::Settings => crate::records::SETTINGS,
                };
                (file, name, text, false)
            })
        };
        let Some((file, name, text, test)) = next else {
            power::writing(false);
            return;
        };
        let fail = !test && self.rigged.fails(file);
        let job = Box::into_raw(Box::new(Job {
            folder,
            name,
            text,
            rigged: self.rigged,
            fail,
            test,
            written: false,
            lines: Vec::new(),
            done: AtomicBool::new(false),
        }));
        // SAFETY: the kernel copies the pointer onto the new thread's stack; the job is that
        // thread's alone until it says it is done.
        unsafe {
            let thread = sys::sceKernelCreateThread(
                c"save".as_ptr().cast(),
                write_thread,
                // Behind the frame: it runs while the frame waits for the screen.
                48,
                0x10000,
                ThreadAttributes::empty(),
                core::ptr::null_mut(),
            );
            let started = thread.0 >= 0
                && sys::sceKernelStartThread(
                    thread,
                    size_of::<*mut Job>(),
                    (&raw const job).cast_mut().cast(),
                ) >= 0;
            if started {
                self.writing = Some((thread, file, job));
            } else {
                if thread.0 >= 0 {
                    sys::sceKernelDeleteThread(thread);
                }
                let mut job = Box::from_raw(job);
                job.run();
                self.lines.append(&mut job.lines);
                if !test {
                    self.queue.done(file, job.written);
                }
            }
        }
    }
}

/// Background worker for card writes. Must not touch `std::sync` primitives or `thread_local!`:
/// `real-std.py` builds them with `no_threads`, whereas the global allocator in `alloc_impl.rs`
/// is interrupt-guarded.
unsafe extern "C" fn write_thread(_: usize, args: *mut c_void) -> i32 {
    // SAFETY: the pointer `pump` copied here, live until this thread has ended.
    unsafe { (**args.cast::<*mut Job>()).run() };
    0
}
