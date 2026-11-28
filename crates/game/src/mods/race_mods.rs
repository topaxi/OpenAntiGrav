//! The race mods this machine lists, mounts for a network race and refuses a join over: the
//! composition root's half of `oag_net::race_mods`
//! (`docs/architecture/adr/0103-an-installed-mod-is-enough-to-join-and-the-race-mounts-the-hosts-set.md`).
//!
//! A race mod is an installed mod that changes a network race, **on or off**: what a host lists
//! is the ones it has on, what a joiner may mount is any of them. Mounting one never writes the
//! switches and never touches the layers every other load uses.

use std::collections::BTreeSet;
use std::fmt;

use oag_net::race_mods::{ContentHash, RaceMod, missing, overall_hash};
use oag_net::wire::RaceParams;
use oag_net::wire::online::Edition;
use oag_source::layers::{Layering, overrides_search_path, slug_of};
use sha2::{Digest, Sha256};

use super::{FALLBACK_DIR, Mods, changes_a_race, enabled_of, fallbacks_of};
use crate::settings::{self, mod_settings::ModSettings};

/// What this machine says of one title's race mods.
#[derive(Debug, Clone, Default)]
pub struct RaceFacts {
    /// The race mods it has on, with their sim picks: what a race it hosts mounts.
    pub mods: Vec<RaceMod>,
    /// The content hash of every installed race mod, on or off.
    pub installed: Vec<ContentHash>,
}

impl RaceFacts {
    /// The overall hash of [`Self::mods`].
    #[must_use]
    pub fn content(&self) -> u64 {
        overall_hash(&self.mods)
    }
}

/// A race lists mods this machine does not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing(pub Vec<String>);

impl fmt::Display for Missing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "you do not have the host's mods: {}", self.0.join(", "))
    }
}

impl std::error::Error for Missing {}

/// SHA-256 over the files of `m` that change a race: its modules, `fallback/`, `tracks/` and
/// `campaigns/`, and its `[weapon-stats]`. Nothing else in the mod (its id and version, its
/// menu, its strings) moves it.
#[must_use]
pub fn content_hash(m: &oag_mod::Mod) -> ContentHash {
    let folders = [
        format!("{FALLBACK_DIR}/"),
        "tracks/".to_string(),
        "campaigns/".to_string(),
    ];
    let mut files: BTreeSet<String> = m
        .names()
        .into_iter()
        .filter(|name| folders.iter().any(|folder| name.starts_with(folder)))
        .collect();
    if let Some(extension) = &m.manifest.extension {
        files.extend(extension.rules.iter().map(|r| r.module.clone()));
        if let Some(track) = &extension.track {
            files.extend([track.module.clone(), track.track.clone()]);
        }
    }
    let mut hash = Sha256::new();
    hash.update(b"OAG-RACE-MOD-1");
    let length = |n: usize| (n as u64).to_le_bytes();
    for name in &files {
        hash.update(length(name.len()));
        hash.update(name.as_bytes());
        match m.read(name) {
            Ok(Some(bytes)) => {
                hash.update(length(bytes.len()));
                hash.update(&bytes);
            }
            // Unreadable is not the same mod as one that reads: no bytes have this length.
            _ => hash.update(u64::MAX.to_le_bytes()),
        }
    }
    let mut patches: Vec<String> = m
        .manifest
        .weapon_stats
        .iter()
        .map(|patch| format!("{}={}", patch.path(), patch.value()))
        .collect();
    patches.sort();
    for patch in patches {
        hash.update(length(patch.len()));
        hash.update(patch.as_bytes());
    }
    hash.finalize().into()
}

impl Mods {
    /// Every installed race mod for the title `slug`, on or off, in id order: those that change
    /// a network race (`[mod] network-races`), the repository's examples left out as before
    /// ([`oag_mod::EXAMPLES`]).
    fn race_candidates(&self, slug: &str) -> Vec<&oag_mod::Mod> {
        let mut found: Vec<&oag_mod::Mod> = self
            .player
            .iter()
            .filter(|m| !std::path::Path::new(&m.label()).starts_with(oag_mod::EXAMPLES))
            .filter(|m| m.manifest.network_races && changes_a_race(m) && m.is_for(slug))
            .collect();
        found.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        found
    }

    /// This machine's race mods for the title named `title` (`oag_title::Title::name`), with
    /// the sim picks of `picks` on those it has on.
    #[must_use]
    pub fn race_facts(&self, title: &str, picks: &ModSettings) -> RaceFacts {
        let mut facts = RaceFacts::default();
        for m in self.race_candidates(&slug_of(title)) {
            let hash = content_hash(m);
            facts.installed.push(hash);
            if self.is_disabled(&m.manifest.id) {
                continue;
            }
            facts.mods.push(RaceMod {
                hash,
                picks: crate::mod_extensions::options_of(m, picks)
                    .identity()
                    .map(|(row, pick)| (u8::try_from(row).unwrap_or(u8::MAX), pick))
                    .collect(),
                id: m.manifest.id.clone(),
                name: m.manifest.name.clone(),
                version: m.manifest.version.to_string(),
                authors: m.manifest.authors.clone(),
                repository: m.manifest.repository.clone().unwrap_or_default(),
            });
        }
        facts
    }

    /// This machine's [`Edition`] of `title` for an online lobby.
    #[must_use]
    pub fn edition(&self, title: &str, platform: String, picks: &ModSettings) -> Edition {
        let facts = self.race_facts(title, picks);
        Edition {
            title: title.to_string(),
            platform,
            content: facts.content(),
            mods: facts.mods,
            installed: facts.installed,
            build: oag_net::BUILD_VERSION.to_string(),
        }
    }

    /// The layers a network race of `title` that lists `listed` mounts: those mods, each found
    /// among the installed by content hash, on or off, with the mods that are on and change no
    /// race. Every other race mod this machine has on is left out.
    ///
    /// # Errors
    ///
    /// [`Missing`], naming each listed mod that is not installed.
    pub fn race_layering(&self, title: &str, listed: &[RaceMod]) -> Result<Layering, Missing> {
        let candidates: Vec<(ContentHash, &oag_mod::Mod)> = self
            .race_candidates(&slug_of(title))
            .into_iter()
            .map(|m| (content_hash(m), m))
            .collect();
        let installed: Vec<ContentHash> = candidates.iter().map(|(hash, _)| *hash).collect();
        let absent = missing(listed, &installed);
        if !absent.is_empty() {
            return Err(Missing(absent.iter().map(|m| m.label()).collect()));
        }
        let mut mounted: Vec<&oag_mod::Mod> = listed
            .iter()
            .filter_map(|entry| {
                let same = || candidates.iter().filter(|(hash, _)| *hash == entry.hash);
                same()
                    .find(|(_, m)| m.manifest.id == entry.id)
                    .or_else(|| same().next())
                    .map(|(_, m)| *m)
            })
            .chain(self.player().filter(|m| !changes_a_race(m)))
            .collect();
        // One order on every machine: of two mods setting one value the first wins.
        mounted.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        mounted.dedup_by(|a, b| a.manifest.id == b.manifest.id);
        Ok(Layering {
            overrides: overrides_search_path(),
            mods: mounted.iter().flat_map(|m| fallbacks_of(m)).collect(),
            enabled: mounted.iter().map(|m| enabled_of(m)).collect(),
        }
        .for_network())
    }
}

/// [`Mods::race_layering`] of `params`' race over the mods `switches` see: what every machine
/// of a network race loads with.
///
/// # Errors
///
/// The mods will not open, or [`Missing`].
pub fn layering_for(switches: &settings::Mods, params: &RaceParams) -> anyhow::Result<Layering> {
    Ok(Mods::load(switches)?.race_layering(&params.title, &params.mods)?)
}
