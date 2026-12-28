//! What a race mod is and what a load mounts of it, for every machine that races one: the
//! game (`oag_game::mods`, which adds the player's switches and saved picks) and the server
//! (`oag_net::server_mods`, a folder's mods at their own defaults). Both sides hash and layer
//! through here, so a server's race and its clients' are one race
//! (`docs/architecture/adr/0103-an-installed-mod-is-enough-to-join-and-the-race-mounts-the-hosts-set.md`,
//! `docs/architecture/adr/0117-a-server-room-races-the-servers-data-mods.md`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use oag_replay::{ContentHash, RaceMod};
use oag_source::layers::{Layering, overrides_search_path};
use sha2::{Digest, Sha256};

use super::modules::{SavedPicks, network_sources};
use crate::extensions::{Files, Finder};

/// The platform a texture pack of `format` is made for: PPSSPP's keys are the PSP's guest
/// memory and PCSX2's the PS2's GS memory, and Pulse PS2 and Pulse PSP are one title.
#[must_use]
pub fn pack_platform(format: oag_mod::PackFormat) -> oag_assets::Platform {
    match format {
        oag_mod::PackFormat::Ppsspp => oag_assets::Platform::Psp,
        oag_mod::PackFormat::Pcsx2 => oag_assets::Platform::Ps2,
    }
}

/// The folder a mod's fallback entries sit in, one sub-folder per title slug (ADR-0100).
pub const FALLBACK_DIR: &str = "fallback";

/// Whether a network race with `m` on differs from one without: it carries a simulation module,
/// a `tracks/*.track.toml`, a `campaigns/*.toml`, or fallback entries (`fallback/<title>/`, which
/// can hold a race's own tables) or `[weapon-stats]` patches that a network race applies
/// (`[mod] network-races`, ADR-0100, ADR-0102).
#[must_use]
pub fn changes_a_race(m: &oag_mod::Mod) -> bool {
    changes_a_sim(m) && (m.manifest.network_races || has_own_race_content(m))
}

/// Whether a race with `m` on can differ from one without, whatever `[mod] network-races`
/// says.
#[must_use]
pub fn changes_a_sim(m: &oag_mod::Mod) -> bool {
    changes_a_load(m) || has_own_race_content(m)
}

/// Whether `m` changes what a load reads with no module running: its fallback entries, its
/// `[weapon-stats]` or its `[ai-aim]`, which reach every race of their title.
#[must_use]
pub fn changes_a_load(m: &oag_mod::Mod) -> bool {
    has_fallback_entries(m) || !m.manifest.weapon_stats.is_empty() || !m.manifest.ai_aim.is_empty()
}

/// A simulation module, a custom track or a campaign: what every race with the mod on runs,
/// network ones too.
#[must_use]
pub fn has_own_race_content(m: &oag_mod::Mod) -> bool {
    m.manifest.extension.as_ref().is_some_and(|e| e.simulation)
        || m.files_under("tracks", "toml")
            .iter()
            .any(|name| name.ends_with(".track.toml"))
        || !m.files_under("campaigns", "toml").is_empty()
}

#[must_use]
pub fn has_fallback_entries(m: &oag_mod::Mod) -> bool {
    let folder = format!("{FALLBACK_DIR}/");
    m.names().iter().any(|name| name.starts_with(&folder))
}

/// `m`'s fallback entries for each title its `titles` admit, one [`oag_source::layers::ModFallback`]
/// per `fallback/<slug>/` folder that holds a file. A folder mod's entries are its files; a `.zip`
/// or `.oagmod` is read in place, entry by entry, when a load asks for one.
#[must_use]
pub fn fallbacks_of(m: &oag_mod::Mod) -> Vec<oag_source::layers::ModFallback> {
    use oag_assets::layers::{Kind, Layer};
    let folder = format!("{FALLBACK_DIR}/");
    let mut by_slug: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for name in m.names() {
        let Some(rest) = name.strip_prefix(&folder) else {
            continue;
        };
        if let Some((slug, path)) = rest.split_once('/')
            && !path.is_empty()
            && m.is_for(slug)
        {
            by_slug
                .entry(slug.to_string())
                .or_default()
                .push(name.clone());
        }
    }
    let label = format!("{} ({})", m.manifest.id, m.label());
    let shared = std::sync::Arc::new(m.clone());
    by_slug
        .into_iter()
        .filter_map(|(slug, names)| {
            let root = format!("{folder}{slug}");
            let layer = match m.local_path(&root) {
                Some(dir) => Layer::from_dir(Kind::Mod, &dir)?,
                None => {
                    let mut layer = Layer::new(Kind::Mod, label.clone());
                    for name in names {
                        let inner = name[root.len() + 1..].to_string();
                        let opened = std::sync::Arc::clone(&shared);
                        layer.insert_reader(
                            &inner,
                            std::sync::Arc::new(move || {
                                opened
                                    .read(&name)
                                    .map_err(std::io::Error::other)?
                                    .ok_or_else(|| {
                                        std::io::Error::from(std::io::ErrorKind::NotFound)
                                    })
                            }),
                        );
                    }
                    layer
                }
            };
            Some(oag_source::layers::ModFallback {
                slug,
                layer: layer.labelled(label.clone()),
                network: m.manifest.network_races,
            })
        })
        .collect()
}

/// `m` as a load's list of enabled mods holds it.
#[must_use]
pub fn enabled_of(m: &oag_mod::Mod) -> oag_source::layers::EnabledMod {
    oag_source::layers::EnabledMod {
        id: m.manifest.id.clone(),
        version: m.manifest.version.to_string(),
        titles: m.manifest.titles.clone(),
        only_platform: m
            .manifest
            .texture_pack
            .as_ref()
            .map(|pack| pack_platform(pack.format)),
        network: m.manifest.network_races,
        weapon_stats: m.manifest.weapon_stats.clone(),
        ai_aim: m.manifest.ai_aim.clone(),
        effects: taken_effects(m),
    }
}

/// The mod's `[effects]` that take over a disc trigger, for the enabled-mod list a load
/// reads ([`oag_source::layers::EnabledMod::effects`]).
#[must_use]
pub fn taken_effects(module: &oag_mod::Mod) -> Vec<oag_source::layers::TakenEffect> {
    module
        .manifest
        .effects
        .iter()
        .filter(|(_, effect)| !effect.takes.is_empty())
        .map(|(name, effect)| oag_source::layers::TakenEffect {
            name: name.clone(),
            file: effect.file.clone(),
            takes: effect.takes.clone(),
            files: oag_source::layers::ModFiles(files_reader(module)),
        })
        .collect()
}

#[must_use]
pub fn files_reader(module: &oag_mod::Mod) -> Files {
    // A clone, not the label: a mod held in memory has no path to open again.
    let module = module.clone();
    Arc::new(move |name| {
        module
            .read(name)
            .map_err(|e| format!("{name}: {e}"))?
            .ok_or_else(|| format!("{name}: not in the mod"))
    })
}

/// A race lists mods this machine does not have as they are listed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Missing {
    /// No mod of this id is installed.
    pub absent: Vec<RaceMod>,
    /// A mod of this id is installed, and it is not the one listed.
    pub differing: Vec<RaceMod>,
}

impl Missing {
    /// Every listed mod that cannot be mounted, either way.
    pub fn all(&self) -> impl Iterator<Item = &RaceMod> {
        self.differing.iter().chain(&self.absent)
    }
}

impl fmt::Display for Missing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let said: Vec<String> = [
            (
                "you have another version of the race's mods",
                &self.differing,
            ),
            ("you do not have the race's mods", &self.absent),
        ]
        .into_iter()
        .filter(|(_, mods)| !mods.is_empty())
        .map(|(sentence, mods)| {
            let names: Vec<String> = mods.iter().map(RaceMod::label).collect();
            format!("{sentence}: {}", names.join(", "))
        })
        .collect();
        f.write_str(&said.join("; "))
    }
}

impl std::error::Error for Missing {}

/// Which of a mod's two hashes is meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Identity {
    /// Over the files that change a race: what a replay compares.
    Content,
    /// Over every file a package holds: what a network race compares
    /// (`docs/architecture/adr/0119-a-network-race-takes-only-the-same-mod-and-keeps-none-it-was-sent.md`).
    Whole,
}

impl Identity {
    fn read(self, m: &oag_mod::Mod) -> ContentHash {
        match self {
            Self::Content => read_content_hash(m),
            Self::Whole => read_whole_hash(m),
        }
    }

    /// This hash of `m`. The first call reads every file it covers, so make it off the frame
    /// thread; a later one for unchanged files only stats them.
    #[must_use]
    pub fn of_mod(self, m: &oag_mod::Mod) -> ContentHash {
        let Some(stamp) = m.stamp() else {
            return self.read(m);
        };
        let key = (m.label(), self);
        let kept = READ.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, hash)) = kept.get(&key).filter(|(was, _)| *was == stamp) {
            return *hash;
        }
        drop(kept);
        let hash = self.read(m);
        READ.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, (stamp, hash));
        hash
    }

    fn of_entry(self, entry: &RaceMod) -> ContentHash {
        match self {
            Self::Content => entry.hash,
            Self::Whole => entry.whole,
        }
    }
}

/// Hashes read before, with the stamp of the files they were read from.
type Read = BTreeMap<(String, Identity), (oag_mod::Stamp, ContentHash)>;
static READ: Mutex<Read> = Mutex::new(BTreeMap::new());

/// [`Identity::Content`] of `m`.
#[must_use]
pub fn content_hash(m: &oag_mod::Mod) -> ContentHash {
    Identity::Content.of_mod(m)
}

/// [`Identity::Whole`] of `m`.
#[must_use]
pub fn whole_hash(m: &oag_mod::Mod) -> ContentHash {
    Identity::Whole.of_mod(m)
}

fn length(n: usize) -> [u8; 8] {
    (n as u64).to_le_bytes()
}

/// `name` and the bytes of `m`'s file of that name, into `hash`.
fn hash_file(hash: &mut Sha256, m: &oag_mod::Mod, name: &str) {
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

/// SHA-256 over every file a package of `m` holds ([`oag_mod::shipped_files`]), by
/// path and content: a folder, a `.zip` and an `.oagmod` of one mod hash the same.
fn read_whole_hash(m: &oag_mod::Mod) -> ContentHash {
    let mut hash = Sha256::new();
    hash.update(b"OAG-WHOLE-MOD-1");
    for name in oag_mod::shipped_files(m) {
        hash_file(&mut hash, m, &name);
    }
    hash.finalize().into()
}

/// SHA-256 over the files of `m` that change a race: its modules, `fallback/`, `tracks/` and
/// `campaigns/`, its `[weapon-stats]` and its `[ai-aim]`. Nothing else in the mod (its id and version, its
/// menu, its strings) moves it.
fn read_content_hash(m: &oag_mod::Mod) -> ContentHash {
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
    for name in &files {
        hash_file(&mut hash, m, name);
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

/// `m`'s entry: its hashes, `picks` (the sim picks that are not the default, as
/// `(row, pick)`) and what a player reads of it.
#[must_use]
pub fn entry(m: &oag_mod::Mod, picks: Vec<(u8, u8)>) -> RaceMod {
    RaceMod {
        hash: content_hash(m),
        whole: whole_hash(m),
        picks,
        id: m.manifest.id.clone(),
        name: m.manifest.name.clone(),
        version: m.manifest.version.to_string(),
        authors: m.manifest.authors.clone(),
        repository: m.manifest.repository.clone().unwrap_or_default(),
    }
}

/// Each of `listed` found among `candidates` by `identity`, preferring the one with the
/// entry's id, with `others`, in id order: one order on every machine, since of two mods
/// setting one value the first wins. An `others` mod of a listed id is left out.
pub fn found<'a>(
    candidates: &[&'a oag_mod::Mod],
    identity: Identity,
    listed: &[RaceMod],
    others: impl Iterator<Item = &'a oag_mod::Mod>,
) -> Result<Vec<&'a oag_mod::Mod>, Missing> {
    let candidates: Vec<(ContentHash, &oag_mod::Mod)> = candidates
        .iter()
        .map(|&m| (identity.of_mod(m), m))
        .collect();
    let mut missing = Missing::default();
    let mut mounted: Vec<&oag_mod::Mod> = Vec::new();
    for entry in listed {
        let wanted = identity.of_entry(entry);
        let same = || candidates.iter().filter(|(hash, _)| *hash == wanted);
        match same()
            .find(|(_, m)| m.manifest.id == entry.id)
            .or_else(|| same().next())
        {
            Some((_, m)) => mounted.push(m),
            None if candidates.iter().any(|(_, m)| m.manifest.id == entry.id) => {
                missing.differing.push(entry.clone());
            }
            None => missing.absent.push(entry.clone()),
        }
    }
    if missing != Missing::default() {
        return Err(missing);
    }
    mounted.extend(others.filter(|m| listed.iter().all(|entry| entry.id != m.manifest.id)));
    mounted.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    mounted.dedup_by(|a, b| a.manifest.id == b.manifest.id);
    Ok(mounted)
}

/// The layers `mounted` give a load.
#[must_use]
pub fn layering_of(mounted: &[&oag_mod::Mod]) -> Layering {
    Layering {
        overrides: overrides_search_path(),
        mods: mounted.iter().flat_map(|m| fallbacks_of(m)).collect(),
        enabled: mounted.iter().map(|m| enabled_of(m)).collect(),
    }
}

/// Of `mods`, those that change a network race of the title `slug` (`[mod] network-races`),
/// in id order, the repository's examples left out ([`oag_mod::EXAMPLES`]).
#[must_use]
pub fn race_candidates<'a>(
    mods: impl Iterator<Item = &'a oag_mod::Mod>,
    slug: &str,
) -> Vec<&'a oag_mod::Mod> {
    let mut found: Vec<&oag_mod::Mod> = mods
        .filter(|m| !std::path::Path::new(&m.label()).starts_with(oag_mod::EXAMPLES))
        .filter(|m| m.manifest.network_races && changes_a_race(m) && m.is_for(slug))
        .collect();
    found.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    found
}

/// Whether a race runs the simulation modules of its mods.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Modules {
    /// Every machine of the race runs them.
    Run,
    /// None does; the rest of each mod is mounted as it is.
    #[default]
    LeaveOut,
}

/// Whether `m` carries a rules module: code that every machine of a network race with `m` runs.
/// A track's module is not one, since a network race flies no custom track.
#[must_use]
pub fn has_rules_module(m: &oag_mod::Mod) -> bool {
    m.manifest
        .extension
        .as_ref()
        .is_some_and(|e| e.rules.is_some())
}

/// What a network race's load takes from the race's mods.
#[derive(Debug, Clone, Default)]
pub struct Mount {
    /// The layers its archives open with.
    pub layering: Layering,
    /// The simulation modules it runs, `None` where it runs none: nothing of a module is then
    /// read or compiled.
    pub modules: Option<Finder>,
}

/// What every machine of a network race that lists `listed` mounts: those mods, each found
/// among `candidates` by whole-mod hash, with `others` (the mods that change no race), and the
/// modules of the listed ones as `modules` says. `settings` gives this machine's picks on rows
/// that only its picture reads.
///
/// # Errors
///
/// [`Missing`], naming each listed mod that is not among `candidates`.
pub fn race_mount<'a>(
    candidates: &[&'a oag_mod::Mod],
    listed: &[RaceMod],
    others: impl Iterator<Item = &'a oag_mod::Mod>,
    modules: Modules,
    settings: &SavedPicks,
) -> Result<Mount, Missing> {
    let mounted = found(candidates, Identity::Whole, listed, others)?;
    let modules = (modules == Modules::Run).then(|| {
        let with_code: Vec<oag_mod::Mod> = mounted
            .iter()
            .filter(|m| m.manifest.extension.is_some())
            .map(|&m| m.clone())
            .collect();
        let (listed, settings) = (listed.to_vec(), settings.clone());
        Finder(Arc::new(move || {
            Ok(network_sources(&with_code, &listed, &settings))
        }))
    });
    Ok(Mount {
        layering: layering_of(&mounted).for_network(),
        modules,
    })
}

/// The layers of [`race_mount`] alone.
///
/// # Errors
///
/// [`Missing`], naming each listed mod that is not among `candidates`.
pub fn race_layering<'a>(
    candidates: &[&'a oag_mod::Mod],
    listed: &[RaceMod],
    others: impl Iterator<Item = &'a oag_mod::Mod>,
) -> Result<Layering, Missing> {
    race_mount(
        candidates,
        listed,
        others,
        Modules::LeaveOut,
        &SavedPicks::new(),
    )
    .map(|mount| mount.layering)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mod of pictures alone is never one a room lists, a ghost is kept apart by or a race's
    /// rules read (ADR-0135).
    #[test]
    fn a_texture_file_changes_no_race() {
        let dir = oag_testdata::scratch::dir("mounting-texture-file");
        std::fs::write(
            dir.join("oag-mod.toml"),
            "[toml-schema]\nlocation = \"https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd\"\nversion = \"1.0.0\"\n\
             [mod]\nid = \"test.pictures\"\nname = \"Pictures\"\nversion = \"1.0.0\"\nauthors = [\"test\"]\nlicense = \"MIT\"\ndescription = \"pictures\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("oag-textures.toml"),
            "[toml-schema]\nlocation = \"https://openantigrav.pages.dev/mods/schemas/v1/textures.tosd\"\nversion = \"1.0.0\"\n[wipeout-pulse]\n\"data/fe/images/pulse_logo\" = \"logo.png\"\n",
        )
        .unwrap();
        let module = oag_mod::Mod::open(&dir).expect("a mod");
        assert!(module.has_texture_file());
        assert!(!changes_a_sim(&module) && !changes_a_race(&module));
    }

    /// A shader is drawn only: it makes no mod one a room lists for it, and it is no part of the
    /// content a network race or a replay compares (`[mod]` identity of a track mod is its
    /// `tracks/`, as without a shader).
    #[test]
    fn a_shader_changes_no_race_and_no_content_hash() {
        let dir = oag_testdata::scratch::dir("mounting-shader");
        std::fs::create_dir_all(dir.join("fx")).unwrap();
        std::fs::write(
            dir.join("oag-mod.toml"),
            "toml-schema = { location = \"https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd\", version = \"1.0.0\" }\n\
             [mod]\nid = \"test.shaded\"\nname = \"Shaded\"\nversion = \"1.0.0\"\nauthors = [\"test\"]\nlicense = \"MIT\"\ndescription = \"shaded\"\n\
             [shaders]\nwindow = \"fx/window.wgsl\"\n",
        )
        .unwrap();
        std::fs::write(dir.join("fx/window.wgsl"), "// one").unwrap();
        let before = oag_mod::Mod::open(&dir).expect("a mod");
        assert!(!changes_a_sim(&before) && !changes_a_race(&before));
        let hash = content_hash(&before);
        std::fs::write(dir.join("fx/window.wgsl"), "// two, longer").unwrap();
        let after = oag_mod::Mod::open(&dir).expect("a mod");
        assert_eq!(content_hash(&after), hash);
    }
}
