//! `records.toml` in the console's own folder on the card, as the desktop writes it: read once
//! at the start, written on a thread of its own when a race ends
//! (`docs/architecture/persistence.md`, "A port's records file").

use std::thread::JoinHandle;

use n3ds_drive::field::Field;
use n3ds_drive::records::Records;
use oag_records::copies::{self, Card, Slot};

const MAIN: &str = "sdmc:/oag-n3ds/records.toml";
const SECOND: &str = "sdmc:/oag-n3ds/records.toml.new";
const INVALID: &str = "sdmc:/oag-n3ds/records.toml.invalid";

struct Sd;

fn path(slot: Slot) -> &'static str {
    match slot {
        Slot::Main => MAIN,
        Slot::Second => SECOND,
    }
}

impl Card for Sd {
    fn read(&mut self, slot: Slot) -> Result<Option<Vec<u8>>, String> {
        match std::fs::read(path(slot)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{}: {e}", path(slot))),
        }
    }

    fn write(&mut self, slot: Slot, bytes: &[u8]) -> bool {
        std::fs::write(path(slot), bytes).is_ok()
    }

    fn set_aside(&mut self) -> bool {
        std::fs::rename(MAIN, INVALID).is_ok()
    }
}

/// A save test's two files, removed again.
struct SaveTest;

fn test_path(slot: Slot) -> &'static str {
    match slot {
        Slot::Main => "sdmc:/oag-n3ds/savetest.toml",
        Slot::Second => "sdmc:/oag-n3ds/savetest.toml.new",
    }
}

impl Card for SaveTest {
    fn read(&mut self, slot: Slot) -> Result<Option<Vec<u8>>, String> {
        match std::fs::read(test_path(slot)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{}: {e}", test_path(slot))),
        }
    }

    fn write(&mut self, slot: Slot, bytes: &[u8]) -> bool {
        std::fs::write(test_path(slot), bytes).is_ok()
    }

    fn set_aside(&mut self) -> bool {
        std::fs::remove_file(test_path(Slot::Main)).is_ok()
    }
}

/// Writes a file as large as a full records file the way the records are written, for the
/// time it takes on this card, and removes it.
pub fn save_test() -> String {
    let text = "# a save test\n".repeat(8192 / 14);
    let started = std::time::Instant::now();
    let saved = copies::save(&mut SaveTest, &text);
    let took = started.elapsed().as_millis();
    for slot in [Slot::Main, Slot::Second] {
        std::fs::remove_file(test_path(slot)).ok();
    }
    match saved {
        Ok(_) => format!("save test: {} bytes, two copies, {took} ms", text.len()),
        Err(why) => format!("save test: not written: {why}"),
    }
}

/// The records of this run and the thread writing them.
pub struct Keeper {
    /// `None` in a test build, which neither reads nor writes.
    records: Option<Records>,
    writer: Option<JoinHandle<Vec<String>>>,
}

impl Keeper {
    /// Reads the card, unless this is a test build. The lines to log come with it.
    pub fn open(testing: bool) -> (Self, Vec<String>) {
        let (records, lines) = if testing {
            (None, Vec::new())
        } else {
            let (records, lines) = Records::open(&mut Sd);
            (Some(records), lines)
        };
        (
            Self {
                records,
                writer: None,
            },
            lines,
        )
    }

    /// Gives the race's HUD the player's best to chase.
    pub fn chase(&self, field: &mut Field) {
        if let Some(records) = &self.records {
            records.chase(field);
        }
    }

    /// Files the race, once, and writes the card off this thread. The lines of the write
    /// before this one.
    pub fn file(&mut self, field: &mut Field) -> Vec<String> {
        let Some(text) = self.records.as_mut().and_then(|records| records.file(field)) else {
            return Vec::new();
        };
        let lines = self.settle();
        self.writer = Some(std::thread::spawn(move || {
            let started = std::time::Instant::now();
            match copies::save(&mut Sd, &text) {
                Ok(mut lines) => {
                    let took = started.elapsed().as_millis();
                    lines.push(format!("records written in {took} ms"));
                    lines
                }
                Err(why) => vec![format!("records not written: {why}")],
            }
        }));
        lines
    }

    /// Waits for a write that is still going; its lines.
    pub fn settle(&mut self) -> Vec<String> {
        self.writer
            .take()
            .map(|writer| {
                writer
                    .join()
                    .unwrap_or_else(|_| vec!["records not written".into()])
            })
            .unwrap_or_default()
    }
}
