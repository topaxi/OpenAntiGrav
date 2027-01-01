//! `records.toml` beside `EBOOT.PBP`, as the desktop writes it: read as a race loads, written
//! on a thread of its own when it ends (`docs/architecture/persistence.md`, "A port's records
//! file").

use std::format;
use std::string::{String, ToString};
use std::vec;
use std::vec::Vec;

use n3ds_drive::field::Field;
use n3ds_drive::records::Records;
use n3ds_drive::saving::File;
use oag_records::Store;
use oag_records::copies::{self, Card, Slot};
use psp::sys::{self, IoOpenFlags};

use crate::report::{self, Report};
use crate::{power, saver};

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
pub const SAVE_TEST: &str = "savetest";
/// `testrecords` in `quick.txt`: a race the autopilot flies is filed, in a file of the test's
/// own and never in the player's.
const TEST_RECORDS: &str = "testrecords";

/// The records file this run reads and writes.
pub fn records_name() -> &'static str {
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

    /// Takes a copy away, as after a save test.
    pub fn remove(&self, slot: Slot) {
        // SAFETY: the path ends in a nul.
        unsafe { sys::sceIoRemove(self.of(slot).as_ptr()) };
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
    /// Whether this race's results count and are to be written.
    counts: bool,
    /// Whether a card that gave no records has been said to lose this race's.
    told: bool,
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
        keeper.counts = counts || crate::has_word(TEST_RECORDS);
        if keeper.counts {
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
        for line in saver::frame() {
            report.say(line);
        }
        if power::leaving() {
            self.end(report, field);
            saver::flush();
            loop {
                // SAFETY: HOME's thread ends the program from here on.
                unsafe { sys::sceKernelSleepThread() };
            }
        }
        if field.race.core.sim.finished() {
            self.file(field);
        }
    }

    /// The race is left: filed, and the write handed to the other thread.
    #[inline(never)]
    pub fn end(&mut self, report: &mut Report, field: &mut Field) {
        self.file(field);
        for line in saver::frame() {
            report.say(line);
        }
        power::unsaved(false);
    }

    /// The race starts again: nothing is filed.
    #[inline(never)]
    pub fn drop_race(&mut self) {
        power::unsaved(false);
    }

    /// The card read for a menu screen that shows what it holds.
    pub fn open() -> (Self, Vec<String>) {
        let (records, lines) = match report::folder() {
            Some(folder) => Records::open_or(
                saver::latest(File::Records),
                &mut Stick {
                    folder,
                    name: records_name(),
                },
            ),
            None => (
                Records::default(),
                vec!["no records: no folder".to_string()],
            ),
        };
        (
            Self {
                records,
                counts: false,
                told: false,
                save_test: false,
            },
            lines,
        )
    }

    pub fn records(&self) -> &Records {
        &self.records
    }

    /// Lets `change` write on the records and hands the text to the writing thread.
    #[inline(never)]
    pub fn change(&mut self, change: impl FnOnce(&mut oag_records::Store)) {
        match self.records.edit(change) {
            Some(text) => saver::push(File::Records, text),
            None if self.records.locked() => saver::lost(File::Records),
            None => {}
        }
    }

    /// Files the race, once, and hands the card's text to the writing thread.
    fn file(&mut self, field: &mut Field) {
        if core::mem::take(&mut self.save_test) {
            saver::test("# a save test\n".repeat(SAVE_TEST_BYTES / 14));
            return;
        }
        match self.records.file(field) {
            Some(text) => saver::push(File::Records, text),
            None if self.records.locked() && self.counts && !self.told => {
                self.told = true;
                saver::lost(File::Records);
            }
            None => {}
        }
    }
}
