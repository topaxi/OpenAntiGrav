//! [`RaceMod`]: one race-changing mod, identified by its files (ADR-0103, ADR-0119). A network room lists these (`oag_net::race_mods`), and a replay header
//! carries them so a rebuild mounts the same set
//! (`docs/architecture/adr/0103-an-installed-mod-is-enough-to-join-and-the-race-mounts-the-hosts-set.md`,
//! `docs/formats/replay-file.md`, "Race mods").
//!
//! **This crate knows no mods.** `oag_raceplay::race_mods::mounting` hashes a mod's files and
//! resolves an entry to an installed one.

use serde::{Deserialize, Serialize};

/// SHA-256 over a mod's files: [`RaceMod::hash`] and [`RaceMod::whole`].
pub type ContentHash = [u8; 32];

/// One race-changing mod a race ran.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RaceMod {
    /// What a rebuild of a recording compares: the files that change a race. In a header, sixty-four lower-case hex
    /// digits under `sha256`.
    #[serde(rename = "sha256", with = "hex32")]
    pub hash: ContentHash,
    /// What a network race compares: every file of the mod. A recording does not keep it.
    #[serde(skip)]
    pub whole: ContentHash,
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

/// The entries of `listed` whose content hash is not among `installed`.
#[must_use]
pub fn missing<'a>(listed: &'a [RaceMod], installed: &[ContentHash]) -> Vec<&'a RaceMod> {
    listed
        .iter()
        .filter(|m| !installed.contains(&m.hash))
        .collect()
}

/// A content hash as sixty-four lower-case hex digits.
mod hex32 {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    use super::ContentHash;

    pub(super) fn serialize<S: Serializer>(hash: &ContentHash, out: S) -> Result<S::Ok, S::Error> {
        let mut text = String::with_capacity(64);
        for byte in hash {
            text.push_str(&format!("{byte:02x}"));
        }
        out.serialize_str(&text)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<ContentHash, D::Error> {
        let text = String::deserialize(from)?;
        let mut hash = [0; 32];
        if text.len() != 64 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(D::Error::custom("a content hash is 64 hex digits"));
        }
        for (byte, pair) in hash.iter_mut().zip(text.as_bytes().chunks(2)) {
            let pair = std::str::from_utf8(pair).map_err(D::Error::custom)?;
            *byte = u8::from_str_radix(pair, 16).map_err(D::Error::custom)?;
        }
        Ok(hash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, byte: u8) -> RaceMod {
        RaceMod {
            hash: [byte; 32],
            id: id.to_string(),
            ..RaceMod::default()
        }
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
}
