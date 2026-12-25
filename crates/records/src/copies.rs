//! The records file on a filesystem that cannot replace a file in one step: two copies, each
//! sealed by its first and last line (`docs/architecture/persistence.md`, "A port's records
//! file").
//!
//! The port supplies the three file operations as a [`Card`]; the order they happen in, and what
//! each pair of files means, are here.

use crate::{Store, parse};

/// The first line of every copy a port writes. A desktop save drops comments, so a file without
/// its end that does not start as ours does was copied in.
const HEAD: &str = "# written by a console\n";

/// The last line of a whole copy, with the newline before it.
const TAIL: &str = "\n# complete\n";

/// Which of the two files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// `records.toml`.
    Main,
    /// `records.toml.new`, written first.
    Second,
}

/// The files a port writes its records to.
pub trait Card {
    /// The whole file, `Ok(None)` where there is none.
    ///
    /// # Errors
    ///
    /// A file that is there and cannot be read.
    fn read(&mut self, which: Slot) -> Result<Option<Vec<u8>>, String>;

    /// Creates or truncates the file and writes `bytes`; whether all of it was written.
    fn write(&mut self, which: Slot, bytes: &[u8]) -> bool;

    /// Moves the main file aside to `records.toml.invalid`; whether it went.
    fn set_aside(&mut self) -> bool;
}

/// `text` as a copy a port writes.
#[must_use]
pub fn seal(text: &str) -> String {
    let newline = if text.ends_with('\n') { "" } else { "\n" };
    // TAIL's own newline is the one the text already ends with.
    format!("{HEAD}{text}{newline}{}", &TAIL[1..])
}

fn sealed(bytes: &[u8]) -> bool {
    bytes.ends_with(TAIL.as_bytes())
}

/// What the two files amount to.
#[derive(Debug, PartialEq, Eq)]
enum State {
    /// Nothing kept yet.
    Fresh,
    /// The main file stands: sealed, or copied in.
    Main(Vec<u8>),
    /// The second copy stands and the main one has to be written from it: a cut left the main
    /// file a start of it, or there is no main file.
    Restore(Vec<u8>),
    /// The main file is neither ours nor a records file.
    Broken(String),
}

fn state(main: Option<Vec<u8>>, second: Option<Vec<u8>>) -> State {
    let whole_second = second.filter(|bytes| sealed(bytes) && read_store(bytes).is_ok());
    let Some(main) = main else {
        return whole_second.map_or(State::Fresh, State::Restore);
    };
    // The seal says the write was whole, not that a later hand edit left it readable.
    if sealed(&main) {
        return match read_store(&main) {
            Ok(_) => State::Main(main),
            Err(error) => State::Broken(error),
        };
    }
    if let Some(second) = whole_second.filter(|second| second.starts_with(&main)) {
        return State::Restore(second);
    }
    // A cut first write of all: there was never a main file to keep.
    if HEAD.as_bytes().starts_with(&main) {
        return State::Fresh;
    }
    match read_store(&main) {
        Ok(_) => State::Main(main),
        Err(error) => State::Broken(error),
    }
}

fn read_store(bytes: &[u8]) -> Result<(Store, Vec<String>), String> {
    let text = core::str::from_utf8(bytes).map_err(|e| e.to_string())?;
    parse(text).map_err(|e| format!("{e:#}"))
}

/// Writes `bytes` and reads them back.
fn put(card: &mut impl Card, which: Slot, bytes: &[u8]) -> Result<(), String> {
    if !card.write(which, bytes) {
        return Err(format!("the {which:?} copy was not written"));
    }
    match card.read(which)? {
        Some(read) if read == bytes => Ok(()),
        _ => Err(format!("the {which:?} copy does not read back")),
    }
}

/// Leaves a main file that may be written beside: restored from the second copy, or moved aside
/// where it is no records file. The kept text, `None` with nothing kept.
fn settle(card: &mut impl Card, notes: &mut Vec<String>) -> Result<Option<Vec<u8>>, String> {
    let main = card.read(Slot::Main)?;
    let second = card.read(Slot::Second)?;
    match state(main, second.clone()) {
        State::Fresh => Ok(None),
        State::Main(bytes) => Ok(Some(bytes)),
        State::Restore(bytes) => {
            put(card, Slot::Main, &bytes)?;
            notes.push("records.toml restored from records.toml.new".into());
            Ok(Some(bytes))
        }
        State::Broken(error) => {
            if !card.set_aside() {
                return Err(format!(
                    "records.toml does not parse ({error}) and could not be moved aside"
                ));
            }
            notes.push(format!(
                "records.toml does not parse ({error}); moved to records.toml.invalid"
            ));
            match state(None, second) {
                State::Restore(bytes) => {
                    put(card, Slot::Main, &bytes)?;
                    notes.push("records.toml restored from records.toml.new".into());
                    Ok(Some(bytes))
                }
                _ => Ok(None),
            }
        }
    }
}

/// The records the card holds, with the lines to log.
///
/// # Errors
///
/// Why the files are left alone: nothing may be written this run.
pub fn open(card: &mut impl Card) -> Result<(Store, Vec<String>), String> {
    let mut notes = Vec::new();
    let Some(bytes) = settle(card, &mut notes)? else {
        return Ok((Store::default(), notes));
    };
    let (store, parsed) = read_store(&bytes)?;
    notes.extend(parsed);
    Ok((store, notes))
}

/// Writes `text` ([`Store::to_text`]): the second copy, then the main one, each read back. The
/// second copy is only written while the main one is whole, so at every moment one of them is.
///
/// # Errors
///
/// What was not written; the records kept before are still on the card.
pub fn save(card: &mut impl Card, text: &str) -> Result<Vec<String>, String> {
    let mut notes = Vec::new();
    settle(card, &mut notes)?;
    let sealed = seal(text);
    put(card, Slot::Second, sealed.as_bytes())?;
    put(card, Slot::Main, sealed.as_bytes())?;
    Ok(notes)
}

#[cfg(test)]
mod tests;
