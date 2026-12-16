//! The race-changing mods a room races, one entry each, and the overall hash two machines
//! compare (`docs/architecture/adr/0119-a-network-race-takes-only-the-same-mod-and-keeps-none-it-was-sent.md`).
//!
//! The entry is `oag_replay::RaceMod`, which a replay header carries too. This module carries
//! the entries and compares hashes; hashing a mod's files and resolving an entry to an installed
//! one is `oag_raceplay::race_mods::mounting`.

use oag_bytes::{Le, Reader};
use oag_replay::{ContentHash, RaceMod};

use crate::wire::{Malformed, ReaderExt, put_string};

/// The most entries a message carries. **Chosen.**
pub const MAX_MODS: usize = 32;

/// The most authors one entry carries. **Chosen.**
const MAX_AUTHORS: usize = 8;

/// The most bytes one descriptive string carries. **Chosen.**
const MAX_TEXT: usize = 128;

/// An installed race mod, as a network join compares it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    /// Its manifest's id.
    pub id: String,
    /// Its whole-mod hash.
    pub whole: ContentHash,
}

/// The listed mods a machine cannot mount, in list order.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Lacking<'a> {
    /// No mod of this id is installed.
    pub absent: Vec<&'a RaceMod>,
    /// A mod of this id is installed, and a file of it differs.
    pub differing: Vec<&'a RaceMod>,
}

impl Lacking<'_> {
    /// Whether every listed mod is installed as listed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.absent.is_empty() && self.differing.is_empty()
    }

    /// Every entry that is lacking, either way: what a joiner asks a LAN host to send.
    #[must_use]
    pub fn wanted(&self) -> Vec<RaceMod> {
        self.differing
            .iter()
            .chain(&self.absent)
            .map(|&m| m.clone())
            .collect()
    }
}

/// Sorts the entries of `listed` that no mod of `installed` is, file for file.
#[must_use]
pub fn lacking<'a>(listed: &'a [RaceMod], installed: &[Installed]) -> Lacking<'a> {
    let mut lacking = Lacking::default();
    for entry in listed {
        if installed.iter().any(|m| m.whole == entry.whole) {
            continue;
        }
        if installed.iter().any(|m| m.id == entry.id) {
            lacking.differing.push(entry);
        } else {
            lacking.absent.push(entry);
        }
    }
    lacking
}

/// Appends `installed`, at most 255 of them.
pub(crate) fn put_installed(out: &mut Vec<u8>, installed: &[Installed]) {
    let installed = &installed[..installed.len().min(usize::from(u8::MAX))];
    out.push(u8::try_from(installed.len()).unwrap_or(u8::MAX));
    for m in installed {
        put_text(out, &m.id);
        out.extend_from_slice(&m.whole);
    }
}

/// Reads what [`put_installed`] wrote.
pub(crate) fn take_installed(r: &mut Reader<'_, Le>) -> Result<Vec<Installed>, Malformed> {
    (0..r.u8()?)
        .map(|_| {
            let id = r.string()?;
            let mut whole = [0; 32];
            whole.copy_from_slice(r.take(32)?);
            Ok(Installed { id, whole })
        })
        .collect()
}

/// The overall hash of a room's entries: FNV-1a over each entry's whole-mod hash and picks,
/// sorted, so the order of a search path does not matter. Equal means join with nothing more to
/// check. No entries is [`crate::discovery::NO_MODS`].
#[must_use]
pub fn overall_hash(mods: &[RaceMod]) -> u64 {
    let mut keys: Vec<Vec<u8>> = mods
        .iter()
        .map(|m| {
            let mut key = m.whole.to_vec();
            let mut picks = m.picks.clone();
            picks.sort_unstable();
            for (row, pick) in picks {
                key.extend_from_slice(&[row, pick]);
            }
            key
        })
        .collect();
    keys.sort();
    let mut hash = crate::discovery::NO_MODS;
    for key in &keys {
        // The length first, so no two lists share a byte stream.
        for byte in [u8::try_from(key.len()).unwrap_or(u8::MAX)]
            .iter()
            .chain(key)
        {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}

fn put_text(out: &mut Vec<u8>, text: &str) {
    let mut end = text.len().min(MAX_TEXT);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    put_string(out, &text[..end]);
}

/// Appends `mods`, at most [`MAX_MODS`] of them.
pub(crate) fn put(out: &mut Vec<u8>, mods: &[RaceMod]) {
    let count = mods.len().min(MAX_MODS);
    out.push(u8::try_from(count).unwrap_or(u8::MAX));
    for m in &mods[..count] {
        out.extend_from_slice(&m.hash);
        out.extend_from_slice(&m.whole);
        let picks = &m.picks[..m.picks.len().min(usize::from(u8::MAX))];
        out.push(u8::try_from(picks.len()).unwrap_or(u8::MAX));
        for &(row, pick) in picks {
            out.extend_from_slice(&[row, pick]);
        }
        for text in [&m.id, &m.name, &m.version, &m.repository] {
            put_text(out, text);
        }
        let authors = &m.authors[..m.authors.len().min(MAX_AUTHORS)];
        out.push(u8::try_from(authors.len()).unwrap_or(u8::MAX));
        for author in authors {
            put_text(out, author);
        }
    }
}

/// Reads what [`put`] wrote.
pub(crate) fn take(r: &mut Reader<'_, Le>) -> Result<Vec<RaceMod>, Malformed> {
    let count = usize::from(r.u8()?);
    if count > MAX_MODS {
        return Err(Malformed("too many race mods"));
    }
    (0..count)
        .map(|_| {
            let mut hash = [0; 32];
            hash.copy_from_slice(r.take(32)?);
            let mut whole = [0; 32];
            whole.copy_from_slice(r.take(32)?);
            let picks = (0..r.u8()?)
                .map(|_| Ok((r.u8()?, r.u8()?)))
                .collect::<Result<Vec<_>, Malformed>>()?;
            let id = r.string()?;
            let name = r.string()?;
            let version = r.string()?;
            let repository = r.string()?;
            let authors = (0..r.u8()?)
                .map(|_| r.string())
                .collect::<Result<Vec<_>, Malformed>>()?;
            Ok(RaceMod {
                hash,
                whole,
                picks,
                id,
                name,
                version,
                authors,
                repository,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::NO_MODS;

    fn entry(id: &str, byte: u8) -> RaceMod {
        RaceMod {
            hash: [byte; 32],
            whole: [byte; 32],
            picks: Vec::new(),
            id: id.to_string(),
            name: id.to_uppercase(),
            version: "1.0.0".into(),
            authors: vec!["A. Modder".into()],
            repository: "https://example.org/mods".into(),
        }
    }

    #[test]
    fn the_overall_hash_is_order_independent_and_moves_with_a_content_hash_or_a_pick() {
        assert_eq!(overall_hash(&[]), NO_MODS);
        let (a, b) = (entry("a", 1), entry("b", 2));
        let both = overall_hash(&[a.clone(), b.clone()]);
        assert_eq!(both, overall_hash(&[b.clone(), a.clone()]));
        assert_ne!(both, NO_MODS);
        assert_ne!(both, overall_hash(std::slice::from_ref(&a)));
        let mut other = b.clone();
        other.whole = [3; 32];
        assert_ne!(both, overall_hash(&[a.clone(), other]), "another build");
        let mut picked = b.clone();
        picked.picks = vec![(1, 2)];
        assert_ne!(both, overall_hash(&[a.clone(), picked]), "another pick");
    }

    #[test]
    fn descriptive_fields_never_move_the_overall_hash() {
        let a = entry("a", 1);
        let renamed = RaceMod {
            id: "z".into(),
            name: "Z".into(),
            version: "9.9.9".into(),
            authors: Vec::new(),
            repository: String::new(),
            ..a.clone()
        };
        assert_eq!(overall_hash(&[a]), overall_hash(&[renamed]));
    }

    #[test]
    fn entries_come_back_off_the_wire_as_they_went() {
        let mut mods = vec![entry("a", 1)];
        mods[0].picks = vec![(0, 2), (3, 1)];
        let mut out = Vec::new();
        put(&mut out, &mods);
        let mut r = Reader::new(&out);
        assert_eq!(take(&mut r).unwrap(), mods);
        r.end().unwrap();
    }
}
