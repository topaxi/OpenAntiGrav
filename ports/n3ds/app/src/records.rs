//! `records.toml` in the console's own folder on the card, as the desktop writes it: read once
//! at the start, written on a thread of its own when a race ends
//! (`docs/architecture/persistence.md`, "A port's records file").

use n3ds_drive::field::Field;
use n3ds_drive::records::Records;
use n3ds_drive::saving::File;

use crate::saver;
use oag_records::copies::{self, Card, Slot};

/// One two-copy file of the port's folder on the card.
#[derive(Clone, Copy)]
pub struct Sd {
    name: &'static str,
    main: &'static str,
    second: &'static str,
    invalid: &'static str,
    reads: fn(&str) -> Result<(), String>,
}

macro_rules! sd {
    ($name:literal, $reads:expr) => {
        Sd {
            name: concat!($name, ".toml"),
            main: concat!("sdmc:/oag-n3ds/", $name, ".toml"),
            second: concat!("sdmc:/oag-n3ds/", $name, ".toml.new"),
            invalid: concat!("sdmc:/oag-n3ds/", $name, ".toml.invalid"),
            reads: $reads,
        }
    };
}

pub const RECORDS: Sd = sd!("records", records_file);
/// Where a test run files what its autopilot flies, apart from the player's.
const TEST_RECORDS: Sd = sd!("testrecords", records_file);
const SAVE_TEST: Sd = sd!("savetest", records_file);
pub const SETTINGS: Sd = sd!("settings", crate::picks::reads);

fn records_file(text: &str) -> Result<(), String> {
    oag_records::parse(text)
        .map(|_| ())
        .map_err(|e| format!("{e:#}"))
}

impl Sd {
    fn path(&self, slot: Slot) -> &'static str {
        match slot {
            Slot::Main => self.main,
            Slot::Second => self.second,
        }
    }
}

impl Card for Sd {
    fn read(&mut self, slot: Slot) -> Result<Option<Vec<u8>>, String> {
        match std::fs::read(self.path(slot)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{}: {e}", self.path(slot))),
        }
    }

    fn write(&mut self, slot: Slot, bytes: &[u8]) -> bool {
        std::fs::write(self.path(slot), bytes).is_ok()
    }

    fn set_aside(&mut self) -> bool {
        std::fs::rename(self.main, self.invalid).is_ok()
    }

    fn name(&self) -> &'static str {
        self.name
    }

    fn reads(&self, text: &str) -> Result<(), String> {
        (self.reads)(text)
    }
}

/// Writes a file as large as a full records file the way the records are written, for the
/// time it takes on this card, and removes it.
pub fn save_test() -> String {
    let text = "# a save test\n".repeat(8192 / 14);
    let started = std::time::Instant::now();
    let mut card = SAVE_TEST;
    let saved = copies::save(&mut card, &text);
    let took = started.elapsed().as_millis();
    for slot in [Slot::Main, Slot::Second] {
        std::fs::remove_file(SAVE_TEST.path(slot)).ok();
    }
    match saved {
        Ok(_) => format!("save test: {} bytes, two copies, {took} ms", text.len()),
        Err(why) => format!("save test: not written: {why}"),
    }
}

/// The records of this run.
pub struct Keeper {
    /// `None` in a test build, which neither reads nor writes.
    records: Option<Records>,
}

impl Keeper {
    /// Reads the card, unless this is a test build that keeps no records; `test_file` has a
    /// test build read and write a file of its own. The lines to log come with it.
    pub fn open(testing: bool, test_file: bool) -> (Self, Vec<String>) {
        let card = if test_file { TEST_RECORDS } else { RECORDS };
        saver::open(card);
        let (records, lines) = if testing && !test_file {
            (None, Vec::new())
        } else {
            let (records, lines) =
                Records::open_or(saver::latest(File::Records), &mut { card });
            (Some(records), lines)
        };
        (Self { records }, lines)
    }

    /// Gives the race's HUD the player's best to chase.
    pub fn chase(&self, field: &mut Field) {
        if let Some(records) = &self.records {
            records.chase(field);
        }
    }

    /// What the card holds, for the campaign's screens.
    pub fn store(&self) -> oag_records::Store {
        self.records
            .as_ref()
            .map_or_else(Default::default, |records| records.store().clone())
    }

    /// Lets `change` write on the records and hands the text to the writing thread, off any
    /// race.
    pub fn change(&mut self, change: impl FnOnce(&mut oag_records::Store)) {
        let Some(records) = &mut self.records else {
            return;
        };
        match records.edit(change) {
            Some(text) => saver::push(File::Records, text),
            None if records.locked() => saver::lost(File::Records),
            None => {}
        }
    }

    /// Files the race, once, and hands the card's text to the writing thread.
    pub fn file(&mut self, field: &mut Field) {
        let Some(records) = &mut self.records else {
            return;
        };
        let first = records.owes(field);
        match records.file(field) {
            Some(text) => saver::push(File::Records, text),
            None if first && records.locked() => saver::lost(File::Records),
            None => {}
        }
    }
}
