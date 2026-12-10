//! The race mods this machine lists, mounts for a network race and refuses a join over: the
//! composition root's half of `oag_net::race_mods`
//! (`docs/architecture/adr/0103-an-installed-mod-is-enough-to-join-and-the-race-mounts-the-hosts-set.md`).
//!
//! A race mod is an installed mod that changes a network race, **on or off**: what a host lists
//! is the ones it has on, what a joiner may mount is any of them. Mounting one never writes the
//! switches and never touches the layers every other load uses.
//!
//! A replay records the same entries ([`Header::race_mods`], `docs/formats/replay-file.md`,
//! "Race mods") and is rebuilt the same way: [`mount_for_replay`]. A single-player recording
//! lists the mods that can change what a rebuild computes: those that change a load
//! (`network-races` or not) and those whose simulation module ran.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use oag_net::race_mods::{missing, overall_hash};
use oag_net::wire::RaceParams;
use oag_net::wire::online::Edition;
use oag_replay::{ActiveMod, ContentHash, Header, RaceMod};
use oag_source::layers::{Layering, overrides_search_path, slug_of};
use sha2::{Digest, Sha256};

use super::{
    FALLBACK_DIR, Mods, changes_a_load, changes_a_race, changes_a_sim, enabled_of, fallbacks_of,
};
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
pub struct Missing(pub Vec<RaceMod>);

impl fmt::Display for Missing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<String> = self.0.iter().map(RaceMod::label).collect();
        write!(f, "you do not have the race's mods: {}", names.join(", "))
    }
}

impl std::error::Error for Missing {}

/// SHA-256 over the files of `m` that change a race: its modules, `fallback/`, `tracks/` and
/// `campaigns/`, its `[weapon-stats]` and its `[ai-aim]`. Nothing else in the mod (its id and version, its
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
    // `ai-aim:` keeps an aim value from ever spelling a weapon-stats path.
    patches.extend(
        m.manifest
            .ai_aim
            .iter()
            .map(|patch| format!("ai-aim:{}={}", patch.path(), patch.value())),
    );
    patches.sort();
    for patch in patches {
        hash.update(length(patch.len()));
        hash.update(patch.as_bytes());
    }
    hash.finalize().into()
}

/// `m`'s entry, with its content hash and the sim picks of `picks` that are not the default.
fn entry(m: &oag_mod::Mod, hash: ContentHash, picks: &ModSettings) -> RaceMod {
    RaceMod {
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
    }
}

/// Each of `listed` found among `candidates` by content hash, preferring the one with the
/// entry's id, with `others`, in id order: one order on every machine, since of two mods
/// setting one value the first wins.
fn found<'a>(
    candidates: &[&'a oag_mod::Mod],
    listed: &[RaceMod],
    others: impl Iterator<Item = &'a oag_mod::Mod>,
) -> Result<Vec<&'a oag_mod::Mod>, Missing> {
    let candidates: Vec<(ContentHash, &oag_mod::Mod)> =
        candidates.iter().map(|&m| (content_hash(m), m)).collect();
    let installed: Vec<ContentHash> = candidates.iter().map(|(hash, _)| *hash).collect();
    let absent = missing(listed, &installed);
    if !absent.is_empty() {
        return Err(Missing(absent.into_iter().cloned().collect()));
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
        .chain(others)
        .collect();
    mounted.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    mounted.dedup_by(|a, b| a.manifest.id == b.manifest.id);
    Ok(mounted)
}

/// The layers `mounted` give a load.
fn layering_of(mounted: &[&oag_mod::Mod]) -> Layering {
    Layering {
        overrides: overrides_search_path(),
        mods: mounted.iter().flat_map(|m| fallbacks_of(m)).collect(),
        enabled: mounted.iter().map(|m| enabled_of(m)).collect(),
    }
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
            facts.mods.push(entry(m, hash, picks));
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
        let mounted = found(
            &self.race_candidates(&slug_of(title)),
            listed,
            self.player().filter(|m| !changes_a_race(m)),
        )?;
        Ok(layering_of(&mounted).for_network())
    }

    /// The entries a recording of a race lists: of the `mounted` mod ids, those that change a
    /// load or whose module is among the `ran` ones, in id order, with the sim picks of
    /// `picks`. A track or campaign the race did not use is not listed.
    #[must_use]
    pub fn replay_entries(
        &self,
        mounted: &[String],
        ran: &[String],
        picks: &ModSettings,
    ) -> Vec<RaceMod> {
        let mut found: Vec<&oag_mod::Mod> = self
            .player
            .iter()
            .filter(|m| {
                mounted.contains(&m.manifest.id)
                    && (changes_a_load(m) || ran.contains(&m.manifest.id))
            })
            .collect();
        found.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        found
            .into_iter()
            .map(|m| entry(m, content_hash(m), picks))
            .collect()
    }

    /// The mods a rebuild of a replay mounts: each of `listed`, found by content hash among
    /// every installed mod, on or off, with the mods that are on and change no load. A mod
    /// that is on, changes one and is not listed is left out, as the recorded race was
    /// without it.
    ///
    /// # Errors
    ///
    /// [`Missing`], naming each listed mod that is not installed.
    pub fn replay_set(&self, listed: &[RaceMod]) -> Result<Vec<&oag_mod::Mod>, Missing> {
        let installed: Vec<&oag_mod::Mod> =
            self.player.iter().filter(|m| changes_a_sim(m)).collect();
        found(
            &installed,
            listed,
            self.player().filter(|m| !changes_a_load(m)),
        )
    }
}

impl Mods {
    /// The layers a rebuild of a replay listing `listed` mounts ([`Self::replay_set`]); a
    /// room's recording mounts them as the room did (`Layering::for_network`). They are mounted
    /// in the order of `recorded`, the recording's own load order
    /// ([`oag_replay::Header::active_mods`]): of two mods setting one value the first wins, so
    /// another order can be another race. A mod `recorded` does not name goes last, in id order.
    ///
    /// # Errors
    ///
    /// [`Missing`], naming each listed mod that is not installed.
    pub fn replay_layering(
        &self,
        listed: &[RaceMod],
        recorded: &[ActiveMod],
        network: bool,
    ) -> Result<Layering, Missing> {
        let mut mounted = self.replay_set(listed)?;
        mounted.sort_by_key(|m| {
            recorded
                .iter()
                .position(|on| on.id == m.manifest.id)
                .unwrap_or(recorded.len())
        });
        let layering = layering_of(&mounted);
        Ok(if network {
            layering.for_network()
        } else {
            layering
        })
    }
}

/// Sets `options.find_race_mods` for a race: the load thread hashes the mods mounted for it,
/// for a recording's header. Nothing is read here.
pub fn attach(options: &mut oag_raceplay::Options, switches: &settings::Mods, picks: &ModSettings) {
    let (switches, picks) = (switches.clone(), picks.clone());
    options.find_race_mods = Some(oag_raceplay::race_mods::Finder(Arc::new(
        move |mounted, ran| {
            Mods::load(&switches)
                .map(|mods| mods.replay_entries(mounted, ran, &picks))
                .map_err(|e| format!("{e:#}"))
        },
    )));
}

/// Makes `options`, already carrying `header`'s launch request ([`oag_raceplay::Options::apply_replay`]),
/// mount the race mods the header lists instead of the player's switches, and run the
/// simulation modules of those mods. A room's recording mounts them as the room did
/// (`Layering::for_network`).
///
/// # Errors
///
/// The mods will not open, or [`Missing`] for a listed mod that is not installed.
pub fn mount_for_replay(
    options: &mut oag_raceplay::Options,
    header: &Header,
    switches: &settings::Mods,
    picks: &ModSettings,
) -> anyhow::Result<()> {
    let mods = Mods::load(switches)?;
    options.race_layering =
        Some(mods.replay_layering(&header.race_mods, &header.active_mods, options.network)?);
    #[cfg(feature = "extensions")]
    crate::mod_extensions::attach_listed(options, switches, picks, &header.race_mods);
    #[cfg(not(feature = "extensions"))]
    let _ = picks;
    Ok(())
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
