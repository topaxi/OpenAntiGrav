//! Telling an encrypted PS3 disc image from a decrypted one.
//!
//! A retail PS3 image keeps its content in encrypted sectors; this project does
//! not decrypt them (`docs/overview/legal.md`). What it does is recognise such
//! an image so it can be refused by name. Sector 0 lists the **plain** regions
//! and every gap between them is encrypted (`docs/formats/ps3-disc.md`), but a
//! *decrypted* image still declares the same table, so the table alone decides
//! nothing. [`classify`] decides by an oracle: a file that starts inside an
//! encrypted region must read as its own format's magic, or as the full first
//! sector of its plain twin. Only an image that passes is plain.

// Sector and block sizes arrive as slices from a `dyn SectorSource`.
#![allow(clippy::chunks_exact_to_as_chunks)]

use crate::error::Result;
use crate::image::Ps3State;
use crate::iso9660::Entry;
use crate::source::{SECTOR_SIZE, SectorSource};

/// Most plain-region pairs sector 0 may declare; a real disc has three.
const MAX_PLAIN_REGIONS: usize = 64;

/// Extensions whose first four bytes are known, for files inside an encrypted
/// region. Upper case.
const MAGIC_BY_EXT: [(&str, &[u8]); 5] = [
    (".PSARC", b"PSAR"),
    (".PNG", b"\x89PNG"),
    (".SPRX", b"SCE\0"),
    (".BIN", b"SCE\0"),
    (".PUP", b"SCEUF"),
];

/// The plain regions sector 0 declares; every gap between them is encrypted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regions {
    plain: Vec<(u32, u32)>,
}

impl Regions {
    /// Parses sector 0's table (big-endian: a count, a zero word, then
    /// inclusive `{first, last}` pairs), refusing anything that does not tile
    /// the whole image the way a real one does.
    #[must_use]
    pub fn parse(sector0: &[u8], sector_count: u32) -> Option<Self> {
        let count = u32::from_be_bytes(sector0.get(..4)?.try_into().ok()?) as usize;
        if count == 0 || count > MAX_PLAIN_REGIONS {
            return None;
        }
        let words = sector0.get(8..8 + 8 * count)?;
        let bounds: Vec<u32> = words
            .chunks_exact(4)
            .map(|w| u32::from_be_bytes([w[0], w[1], w[2], w[3]]))
            .collect();
        let ascending = bounds.windows(2).all(|w| w[0] < w[1]);
        if !ascending || bounds[0] != 0 || *bounds.last()? != sector_count.checked_sub(1)? {
            return None;
        }
        let plain = bounds.chunks_exact(2).map(|p| (p[0], p[1])).collect();
        Some(Self { plain })
    }

    /// Whether the table declares any encrypted span at all.
    #[must_use]
    pub fn has_encrypted(&self) -> bool {
        self.plain.len() > 1
    }

    /// Whether `lba` lies in an encrypted span.
    #[must_use]
    pub fn is_encrypted(&self, lba: u32) -> bool {
        !self.plain.iter().any(|&(a, b)| (a..=b).contains(&lba))
    }
}

/// Whether every oracle target on `source` reads as its predicted plaintext.
/// `false` when there is nothing to check, so a key is never accepted blind.
fn oracle_passes(source: &mut dyn SectorSource, entries: &[Entry], regions: &Regions) -> bool {
    let mut plain_twin: std::collections::HashMap<(String, u64), u32> =
        std::collections::HashMap::new();
    for e in entries.iter().filter(|e| !e.is_directory) {
        if !regions.is_encrypted(e.lba) {
            plain_twin
                .entry((e.name().to_ascii_uppercase(), e.size))
                .or_insert(e.lba);
        }
    }
    let mut checked = 0usize;
    let mut sector = vec![0u8; SECTOR_SIZE];
    for e in entries.iter().filter(|e| !e.is_directory) {
        if !regions.is_encrypted(e.lba) || e.size == 0 {
            continue;
        }
        let name = e.name().to_ascii_uppercase();
        let twin = plain_twin.get(&(name.clone(), e.size)).copied();
        let magic = MAGIC_BY_EXT
            .iter()
            .find(|(ext, _)| name.ends_with(ext))
            .map(|(_, m)| *m);
        let mut expect_twin = None;
        if let Some(twin_lba) = twin {
            let mut crib = vec![0u8; SECTOR_SIZE];
            if source.read_sector(twin_lba, &mut crib).is_err() {
                return false;
            }
            expect_twin = Some(crib);
        }
        if expect_twin.is_none() && magic.is_none() {
            continue;
        }
        if source.read_sector(e.lba, &mut sector).is_err() {
            return false;
        }
        let good = match (&expect_twin, magic) {
            (Some(crib), _) => sector == *crib,
            (None, Some(m)) => sector.starts_with(m),
            (None, None) => unreachable!("filtered above"),
        };
        if !good {
            return false;
        }
        checked += 1;
    }
    checked > 0
}

/// How `source` stands: not an encrypted PS3 image, a decrypted copy of one, or
/// still encrypted. `source` is read, never changed.
///
/// A directory walk that fails makes an image that declares encrypted regions
/// [`Ps3State::Encrypted`]: directories sit in plain regions on every real disc.
pub fn classify(source: &mut dyn SectorSource) -> Result<Ps3State> {
    let mut sector0 = vec![0u8; SECTOR_SIZE];
    source.read_sector(0, &mut sector0)?;
    let Some(regions) = Regions::parse(&sector0, source.sector_count()) else {
        return Ok(Ps3State::NotEncrypted);
    };
    if !regions.has_encrypted() {
        return Ok(Ps3State::NotEncrypted);
    }
    let Ok(entries) = crate::iso9660::walk(source) else {
        return Ok(Ps3State::Encrypted);
    };
    if oracle_passes(source, &entries, &regions) {
        Ok(Ps3State::AlreadyPlain)
    } else {
        Ok(Ps3State::Encrypted)
    }
}

#[cfg(test)]
mod tests;
