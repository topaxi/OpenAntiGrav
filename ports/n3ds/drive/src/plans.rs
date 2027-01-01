//! The speed plans this console learned, in files of its own folder on the card, so a choice is
//! learned once. A file is taken only whole and only by the program and the game data that
//! wrote it: anything else is learned again (ADR-0133, section 5).

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use oag_core::hash::StateHasher;

/// The file's kind and the shape of its header.
const MAGIC: &[u8; 8] = b"OAGPLAN1";
/// Magic, key, length, checksum.
const HEADER: usize = 8 + 8 + 4 + 8;
/// No plan file is read past this. The largest measured is about 1 MiB.
const MOST: u64 = 8 << 20;
/// The sources of the crates the plans are learned by, hashed at build time (`build.rs`).
const PLANNER: &str = env!("OAG_PLANNER");

/// What a file has to have been written with: this program's planner and `data`, the game
/// data the plans are learned from.
#[must_use]
pub fn key(data: &[Vec<u8>]) -> u64 {
    let mut hasher = StateHasher::new();
    hasher.write(PLANNER.as_bytes());
    for blob in data {
        hasher.write(&(blob.len() as u64).to_le_bytes());
        hasher.write(blob);
    }
    hasher.finish()
}

/// The parts of one race's plan file name. Each mode learns its own plans (the field's size
/// and the mode's laws differ), and the weapons pick counts only where the mode lets it.
#[must_use]
pub fn parts<'a>(
    circuit: &'a str,
    class: &'a str,
    team: &'a str,
    mode: oag_race::Mode,
    weapons: &'a str,
) -> [&'a str; 5] {
    let weapons = if mode.weapons_choosable() {
        weapons
    } else {
        "fixed"
    };
    [circuit, class, team, mode.name(), weapons]
}

/// The file of one choice in `folder`. The parts come from the data folder's list, so anything
/// but a letter, a digit, `_` or `-` is flattened.
#[must_use]
pub fn path(folder: &Path, parts: [&str; 5]) -> PathBuf {
    let name = parts.map(|part| {
        part.replace(
            |c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'),
            "_",
        )
    });
    folder.join(format!("{}.bin", name.join("-")))
}

/// The bytes of the file at `path`, or `None` where it is larger than any plan.
#[must_use]
pub fn read_capped(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let file = fs::File::open(path).ok()?;
    file.take(MOST + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MOST).then_some(bytes)
}

/// The plans saved at `path` under `key`; `None` where there is no file or it is not that.
#[must_use]
pub fn load(path: &Path, key: u64) -> Option<Vec<u8>> {
    let mut bytes = read_capped(path)?;
    let header: [u8; HEADER] = *bytes.first_chunk()?;
    let number = |at: usize| u64::from_le_bytes(std::array::from_fn(|i| header[at + i]));
    let length = u32::from_le_bytes(std::array::from_fn(|i| header[16 + i]));
    let plans = bytes.split_off(HEADER);
    let whole = header.starts_with(MAGIC)
        && number(8) == key
        && usize::try_from(length).is_ok_and(|length| length == plans.len())
        && number(20) == checksum(&plans);
    whole.then_some(plans)
}

/// Writes `plans` under `key` at `path`: under a temporary name first, so a file that is cut
/// off never takes the name.
///
/// # Errors
///
/// No card or no room on it; nothing is left behind.
pub fn save(path: &Path, key: u64, plans: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let length = u32::try_from(plans.len()).map_err(io::Error::other)?;
    let mut bytes = Vec::with_capacity(HEADER + plans.len());
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&key.to_le_bytes());
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(&checksum(plans).to_le_bytes());
    bytes.extend_from_slice(plans);
    let temporary = path.with_extension("tmp");
    let written = fs::write(&temporary, bytes).and_then(|()| {
        // The console's card does not rename onto a file that is there.
        match fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => fs::rename(&temporary, path),
        }
    });
    if written.is_err() {
        fs::remove_file(&temporary).ok();
    }
    written
}

fn checksum(plans: &[u8]) -> u64 {
    let mut hasher = StateHasher::new();
    hasher.write(plans);
    hasher.finish()
}
