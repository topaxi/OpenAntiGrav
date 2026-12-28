//! A port's files on a filesystem that cannot replace one in one step: two copies, each sealed
//! by its first and last line (`docs/architecture/persistence.md`, "A port's records file").
//! The records file is one, the settings file another ([`text`], [`save`]).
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

    /// Moves the main file aside, under its name with `.invalid` after it; whether it went.
    fn set_aside(&mut self) -> bool;

    /// The main file's name, for the notes.
    fn name(&self) -> &'static str {
        "records.toml"
    }

    /// Whether `text` is a file of this kind.
    ///
    /// # Errors
    ///
    /// Why it is not.
    fn reads(&self, text: &str) -> Result<(), String> {
        parse(text).map(|_| ()).map_err(|e| format!("{e:#}"))
    }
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

/// `bytes` without the lines [`seal`] added.
fn unseal(bytes: &[u8]) -> Result<String, String> {
    let text = core::str::from_utf8(bytes).map_err(|e| e.to_string())?;
    let text = text.strip_prefix(HEAD).unwrap_or(text);
    Ok(text.strip_suffix(&TAIL[1..]).unwrap_or(text).to_owned())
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

fn state(
    main: Option<Vec<u8>>,
    second: Option<Vec<u8>>,
    reads: impl Fn(&[u8]) -> Result<(), String>,
) -> State {
    let whole_second = second.filter(|bytes| sealed(bytes) && reads(bytes).is_ok());
    let Some(main) = main else {
        return whole_second.map_or(State::Fresh, State::Restore);
    };
    // The seal says the write was whole, not that a later hand edit left it readable.
    if sealed(&main) {
        return match reads(&main) {
            Ok(()) => State::Main(main),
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
    match reads(&main) {
        Ok(()) => State::Main(main),
        Err(error) => State::Broken(error),
    }
}

fn read_store(bytes: &[u8]) -> Result<(Store, Vec<String>), String> {
    let text = core::str::from_utf8(bytes).map_err(|e| e.to_string())?;
    parse(text).map_err(|e| format!("{e:#}"))
}

fn checked(card: &impl Card, bytes: &[u8]) -> Result<(), String> {
    core::str::from_utf8(bytes)
        .map_err(|e| e.to_string())
        .and_then(|text| card.reads(text))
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

/// What [`settle`] found.
struct Settled {
    /// The kept text, `None` with nothing kept.
    kept: Option<Vec<u8>>,
    /// Why nothing may be written: the files could not be left as a save needs them, and what
    /// is kept is loaded from the one whole copy.
    locked: Option<String>,
}

impl Settled {
    fn whole(kept: Option<Vec<u8>>) -> Self {
        Self { kept, locked: None }
    }

    fn locked(kept: Vec<u8>, why: String) -> Self {
        Self {
            kept: Some(kept),
            locked: Some(why),
        }
    }
}

/// Writes the main file from `bytes`, the whole second copy, which is what is loaded even where
/// that fails.
fn restore(card: &mut impl Card, bytes: Vec<u8>, notes: &mut Vec<String>) -> Settled {
    let name = card.name();
    match put(card, Slot::Main, &bytes) {
        Ok(()) => {
            notes.push(format!("{name} restored from {name}.new"));
            Settled::whole(Some(bytes))
        }
        Err(why) => Settled::locked(bytes, why),
    }
}

/// The second copy alone, where it is whole.
fn second_alone(card: &impl Card, second: Option<Vec<u8>>) -> Option<Vec<u8>> {
    match state(None, second, |bytes| checked(card, bytes)) {
        State::Restore(bytes) => Some(bytes),
        _ => None,
    }
}

/// Leaves a main file that may be written beside: restored from the second copy, or moved aside
/// where it is no records file. A copy that cannot be opened or written costs the next save, not
/// what the other copy holds whole.
fn settle(card: &mut impl Card, notes: &mut Vec<String>) -> Result<Settled, String> {
    let main = match card.read(Slot::Main) {
        Ok(main) => main,
        Err(why) => {
            let second = card.read(Slot::Second).ok().flatten();
            return match second_alone(card, second) {
                Some(bytes) => Ok(Settled::locked(bytes, why)),
                None => Err(why),
            };
        }
    };
    let second = match card.read(Slot::Second) {
        Ok(second) => second,
        Err(why) => {
            return match main {
                Some(main) if sealed(&main) && checked(card, &main).is_ok() => {
                    Ok(Settled::locked(main, why))
                }
                _ => Err(why),
            };
        }
    };
    let name = card.name();
    let found = state(main, second.clone(), |bytes| checked(card, bytes));
    Ok(match found {
        State::Fresh => Settled::whole(None),
        State::Main(bytes) => Settled::whole(Some(bytes)),
        State::Restore(bytes) => restore(card, bytes, notes),
        State::Broken(error) => {
            if !card.set_aside() {
                let why = format!(
                    "{name} does not parse ({error}) and could not be moved aside"
                );
                return match second_alone(card, second) {
                    Some(bytes) => Ok(Settled::locked(bytes, why)),
                    None => Err(why),
                };
            }
            notes.push(format!(
                "{name} does not parse ({error}); moved to {name}.invalid"
            ));
            match second_alone(card, second) {
                Some(bytes) => restore(card, bytes, notes),
                None => Settled::whole(None),
            }
        }
    })
}

/// The records the card holds, with the lines to log.
///
/// # Errors
///
/// Why the files are left alone: nothing may be written this run.
pub fn open(card: &mut impl Card) -> Result<(Store, Vec<String>), String> {
    let mut notes = Vec::new();
    let found = settle(card, &mut notes)?;
    notes.extend(found.locked);
    let Some(bytes) = found.kept else {
        return Ok((Store::default(), notes));
    };
    let (store, parsed) = read_store(&bytes)?;
    notes.extend(parsed);
    Ok((store, notes))
}

/// The kept file's own text, empty with nothing kept, restored or set aside as [`open`] does.
///
/// # Errors
///
/// Why the files are left alone: nothing may be written this run.
pub fn text(card: &mut impl Card) -> Result<(String, Vec<String>), String> {
    let mut notes = Vec::new();
    let found = settle(card, &mut notes)?;
    notes.extend(found.locked);
    let kept = match found.kept {
        Some(bytes) => unseal(&bytes)?,
        None => String::new(),
    };
    Ok((kept, notes))
}

/// Writes `text` ([`Store::to_text`], or a settings file's): the second copy, then the main one, each read back. The
/// second copy is only written while the main one is whole, so at every moment one of them is.
///
/// # Errors
///
/// What was not written; the records kept before are still on the card.
pub fn save(card: &mut impl Card, text: &str) -> Result<Vec<String>, String> {
    let mut notes = Vec::new();
    if let Some(why) = settle(card, &mut notes)?.locked {
        return Err(why);
    }
    let sealed = seal(text);
    put(card, Slot::Second, sealed.as_bytes())?;
    put(card, Slot::Main, sealed.as_bytes())?;
    Ok(notes)
}

#[cfg(test)]
mod tests;
