//! `records.toml` beside `EBOOT.PBP`, as the desktop writes it: read as a race loads, written
//! on a thread of its own when it ends (`docs/architecture/persistence.md`, "A port's records
//! file").

use core::ffi::c_void;
use std::boxed::Box;
use std::format;
use std::string::{String, ToString};
use std::vec;
use std::vec::Vec;

use n3ds_drive::field::Field;
use n3ds_drive::records::Records;
use oag_records::Store;
use oag_records::copies::{self, Card, Slot};
use psp::sys::{self, IoOpenFlags, SceUid, ThreadAttributes};

use crate::power;
use crate::report::{self, Report};

/// What the firmware answers for a file that is not there.
const NOT_FOUND: u32 = 0x8001_0002;

pub struct Stick {
    /// The program's folder, with its slash: a new thread has no working directory.
    pub folder: &'static str,
    /// The file name before `.toml`.
    pub name: &'static str,
}

/// The records' own name, and the one a save test writes and removes again.
const RECORDS: &str = "records";
pub const SETTINGS: &str = "settings";
const SAVE_TEST: &str = "savetest";
/// `testrecords` in `quick.txt`: a race the autopilot flies is filed, in a file of the test's
/// own and never in the player's.
const TEST_RECORDS: &str = "testrecords";

/// The records file this run reads and writes.
fn records_name() -> &'static str {
    if crate::has_word(TEST_RECORDS) {
        TEST_RECORDS
    } else {
        RECORDS
    }
}
/// The size of a save test's file: a records file with some forty rows.
const SAVE_TEST_BYTES: usize = 8192;

impl Stick {
    fn path(&self, name: &str) -> Vec<u8> {
        format!("{}{name}\0", self.folder).into_bytes()
    }

    fn of(&self, slot: Slot) -> Vec<u8> {
        self.path(&match slot {
            Slot::Main => format!("{}.toml", self.name),
            Slot::Second => format!("{}.toml.new", self.name),
        })
    }
}

impl Card for Stick {
    fn read(&mut self, slot: Slot) -> Result<Option<Vec<u8>>, String> {
        let path = self.of(slot);
        // SAFETY: the path ends in a nul, each read stays within `chunk`, and the handle is
        // closed.
        unsafe {
            let file = sys::sceIoOpen(path.as_ptr(), IoOpenFlags::RD_ONLY, 0);
            if file.0 < 0 {
                return if file.0 as u32 == NOT_FOUND {
                    Ok(None)
                } else {
                    Err(format!("{slot:?} copy: error {:#x}", file.0))
                };
            }
            let mut bytes = Vec::new();
            let mut chunk = vec![0_u8; 4096];
            let read = loop {
                let read = sys::sceIoRead(file, chunk.as_mut_ptr().cast(), chunk.len() as u32);
                if read <= 0 {
                    break read;
                }
                bytes.extend_from_slice(&chunk[..read as usize]);
            };
            sys::sceIoClose(file);
            if read < 0 {
                return Err(format!("{slot:?} copy: read error {read:#x}"));
            }
            Ok(Some(bytes))
        }
    }

    fn write(&mut self, slot: Slot, bytes: &[u8]) -> bool {
        let path = self.of(slot);
        // SAFETY: the path ends in a nul and the handle is closed.
        unsafe {
            let file = sys::sceIoOpen(
                path.as_ptr(),
                IoOpenFlags::WR_ONLY | IoOpenFlags::CREAT | IoOpenFlags::TRUNC,
                0o777,
            );
            if file.0 < 0 {
                return false;
            }
            let written = sys::sceIoWrite(file, bytes.as_ptr().cast(), bytes.len());
            let closed = sys::sceIoClose(file);
            usize::try_from(written).is_ok_and(|written| written == bytes.len()) && closed >= 0
        }
    }

    fn name(&self) -> &'static str {
        match self.name {
            SETTINGS => "settings.toml",
            SAVE_TEST => "savetest.toml",
            TEST_RECORDS => "testrecords.toml",
            _ => "records.toml",
        }
    }

    fn reads(&self, text: &str) -> Result<(), String> {
        if self.name == SETTINGS {
            toml::from_str::<toml::Table>(text)
                .map(|_| ())
                .map_err(|e| e.to_string())
        } else {
            oag_records::parse(text)
                .map(|_| ())
                .map_err(|e| format!("{e:#}"))
        }
    }

    fn set_aside(&mut self) -> bool {
        let from = self.of(Slot::Main);
        let to = self.path(&format!("{}.toml.invalid", self.name));
        // SAFETY: both paths end in a nul.
        unsafe { sys::sceIoRename(from.as_ptr(), to.as_ptr()) >= 0 }
    }
}

/// A write handed to the other thread, which leaves its lines here.
struct Job {
    folder: &'static str,
    name: &'static str,
    text: String,
    lines: Vec<String>,
}

impl Job {
    fn run(&mut self) {
        let started = crate::now();
        let mut stick = Stick {
            folder: self.folder,
            name: self.name,
        };
        self.lines = match copies::save(&mut stick, &self.text) {
            Ok(mut lines) => {
                let took = crate::now().wrapping_sub(started);
                lines.push(format!("{} written in {took} us, off the race", self.name));
                lines
            }
            Err(why) => vec![format!("{} not written: {why}", self.name)],
        };
        if self.name == SAVE_TEST {
            for slot in [Slot::Main, Slot::Second] {
                // SAFETY: the path ends in a nul.
                unsafe { sys::sceIoRemove(stick.of(slot).as_ptr()) };
            }
        }
        power::unsaved(false);
    }
}

/// What the card holds, for the menu, with the lines to log.
#[inline(never)]
pub fn stored(report: &mut Report) -> Store {
    let (keeper, lines) = Keeper::open();
    for line in lines {
        report.say(line);
    }
    keeper.records.store().clone()
}

/// One race's records, from its load to its end.
pub struct Keeper {
    records: Records,
    /// `None` where the program does not know its own folder.
    folder: Option<&'static str>,
    writing: Option<(SceUid, *mut Job)>,
    /// `savetest` in `quick.txt`: a race that leaves no record still writes a file as large as
    /// a full one when it ends, for the time that takes on the card.
    save_test: bool,
}

impl Keeper {
    /// The card read for a race that is about to run, its HUD given the player's best. A race
    /// `counts` for the records where the person starts and drives it.
    #[inline(never)]
    pub fn begin(report: &mut Report, field: &mut Field, counts: bool) -> Self {
        let (mut keeper, lines) = Self::open();
        keeper.save_test = !counts && crate::has_word(SAVE_TEST);
        for line in lines {
            report.say(line);
        }
        if counts || crate::has_word(TEST_RECORDS) {
            power::unsaved(true);
        } else {
            field.leave_no_record();
        }
        keeper.records.chase(field);
        keeper
    }

    /// Once a picture: a finished race is filed, and a confirmed HOME files and waits for the
    /// end.
    #[inline(never)]
    pub fn frame(&mut self, report: &mut Report, field: &mut Field) {
        if power::leaving() {
            self.end(report, field);
            loop {
                // SAFETY: HOME's thread ends the program from here on.
                unsafe { sys::sceKernelSleepThread() };
            }
        }
        if field.race.core.sim.finished() {
            self.file(report, field);
        }
    }

    /// The race is left: filed, and the card written.
    #[inline(never)]
    pub fn end(&mut self, report: &mut Report, field: &mut Field) {
        self.file(report, field);
        self.settle(report);
    }

    /// The race starts again: nothing is filed, and a write still going is waited for.
    #[inline(never)]
    pub fn drop_race(&mut self, report: &mut Report) {
        self.settle(report);
    }

    /// The card read for a menu screen that shows what it holds.
    pub fn open() -> (Self, Vec<String>) {
        let folder = report::folder();
        let (records, lines) = match folder {
            Some(folder) => Records::open(&mut Stick {
                folder,
                name: records_name(),
            }),
            None => (
                Records::default(),
                vec!["no records: no folder".to_string()],
            ),
        };
        (
            Self {
                records,
                folder,
                writing: None,
                save_test: false,
            },
            lines,
        )
    }

    pub fn records(&self) -> &Records {
        &self.records
    }

    /// Lets `change` write on the records and writes the card here, off any race.
    #[inline(never)]
    pub fn change(&mut self, change: impl FnOnce(&mut oag_records::Store)) -> Vec<String> {
        let (Some(text), Some(folder)) = (self.records.edit(change), self.folder) else {
            return Vec::new();
        };
        power::unsaved(true);
        let lines = match copies::save(
            &mut Stick {
                folder,
                name: records_name(),
            },
            &text,
        ) {
            Ok(lines) => lines,
            Err(why) => vec![format!("{} not written: {why}", records_name())],
        };
        power::unsaved(false);
        lines
    }

    /// Files the race, once, and writes the card off this thread.
    fn file(&mut self, report: &mut Report, field: &mut Field) {
        let (text, name) = if core::mem::take(&mut self.save_test) {
            (
                Some("# a save test\n".repeat(SAVE_TEST_BYTES / 14)),
                SAVE_TEST,
            )
        } else {
            (self.records.file(field), records_name())
        };
        let (Some(text), Some(folder)) = (text, self.folder) else {
            return;
        };
        self.wait(report);
        power::unsaved(true);
        let job = Box::into_raw(Box::new(Job {
            folder,
            name,
            text,
            lines: Vec::new(),
        }));
        // SAFETY: the kernel copies the pointer onto the new thread's stack; the job is that
        // thread's alone until `settle` has waited for its end.
        unsafe {
            let thread = sys::sceKernelCreateThread(
                c"records".as_ptr().cast(),
                write_thread,
                // Behind the race: it runs while the race waits for the screen.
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
                self.writing = Some((thread, job));
            } else {
                let mut job = Box::from_raw(job);
                job.run();
                for line in job.lines {
                    report.say(line);
                }
            }
        }
    }

    /// Waits for a write that is still going.
    fn wait(&mut self, report: &mut Report) {
        let Some((thread, job)) = self.writing.take() else {
            return;
        };
        // SAFETY: the thread's own id; once it has ended the job is this thread's again.
        let lines = unsafe {
            sys::sceKernelWaitThreadEnd(thread, core::ptr::null_mut());
            Box::from_raw(job).lines
        };
        for line in lines {
            report.say(line);
        }
    }

    /// Nothing of this race is left to write.
    fn settle(&mut self, report: &mut Report) {
        self.wait(report);
        power::unsaved(false);
    }
}

unsafe extern "C" fn write_thread(_: usize, args: *mut c_void) -> i32 {
    // SAFETY: the pointer `file` copied here, live until this thread has ended.
    unsafe {
        (**args.cast::<*mut Job>()).run();
        sys::sceKernelExitDeleteThread(0);
    }
    0
}
