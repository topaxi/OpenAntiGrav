//! The race-changing mods a room races, one entry each, and the overall hash two machines
//! compare (`docs/architecture/adr/0103-an-installed-mod-is-enough-to-join-and-the-race-mounts-the-hosts-set.md`).
//!
//! **This crate knows no mods.** It carries the entries and compares hashes; the composition
//! root hashes a mod's files and resolves an entry to an installed one.

use oag_bytes::{Le, Reader};

use crate::wire::{Malformed, ReaderExt, put_string};

/// The most entries a message carries. **Chosen.**
pub const MAX_MODS: usize = 32;

/// The most authors one entry carries. **Chosen.**
const MAX_AUTHORS: usize = 8;

/// The most bytes one descriptive string carries. **Chosen.**
const MAX_TEXT: usize = 128;

/// A mod's content hash: SHA-256 over the files that change a race. The identity of an entry.
pub type ContentHash = [u8; 32];

/// One race-changing mod a room races.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RaceMod {
    /// The identity: what a joiner's installed copy must match.
    pub hash: ContentHash,
    /// The simulation option picks that are not the default, as `(row, value)`.
    pub picks: Vec<(u8, u8)>,
    /// The manifest's id. Descriptive: shown, never compared.
    pub id: String,
    /// Descriptive.
    pub name: String,
    /// Descriptive.
    pub version: String,
    /// Descriptive.
    pub authors: Vec<String>,
    /// Descriptive; empty for none.
    pub repository: String,
}

impl RaceMod {
    /// How a refusal names the mod: `Rebalance (oag.rebalance) 1.0.0`.
    #[must_use]
    pub fn label(&self) -> String {
        format!("{} ({}) {}", self.name, self.id, self.version)
    }
}

/// The overall hash of a room's entries: FNV-1a over each entry's content hash and picks,
/// sorted, so the order of a search path does not matter. Equal means join with nothing more to
/// check. No entries is [`crate::discovery::NO_MODS`].
#[must_use]
pub fn overall_hash(mods: &[RaceMod]) -> u64 {
    let mut keys: Vec<Vec<u8>> = mods
        .iter()
        .map(|m| {
            let mut key = m.hash.to_vec();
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

/// The entries of `listed` whose content hash is not among `installed`.
#[must_use]
pub fn missing<'a>(listed: &'a [RaceMod], installed: &[ContentHash]) -> Vec<&'a RaceMod> {
    listed
        .iter()
        .filter(|m| !installed.contains(&m.hash))
        .collect()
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
        other.hash = [3; 32];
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
    fn a_missing_mod_is_one_whose_content_hash_is_not_installed() {
        let listed = [entry("a", 1), entry("b", 2)];
        let names: Vec<&str> = missing(&listed, &[[1; 32]])
            .iter()
            .map(|m| m.id.as_str())
            .collect();
        assert_eq!(names, ["b"]);
        assert!(missing(&listed, &[[2; 32], [1; 32], [7; 32]]).is_empty());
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
