//! Mods received from LAN hosts, in a folder of their own that no mod search reads: one
//! `.oagmod` per mod, named by its content hash and the hash of the file.

use std::io::Read;
use std::path::PathBuf;
use std::time::SystemTime;

use oag_mod::Mod;
use oag_mod::share::{Limits, has_code, not_shareable, open_vetted, vet};
use oag_raceplay::race_mods::mounting::{changes_a_race, content_hash};
use oag_replay::ContentHash;

use super::host::sha256;
use super::wire::Offered;

/// What the folder may hold before the least recently used go. **Chosen.**
const BUDGET: u64 = 512 << 20;

const EXTENSION: &str = "oagmod";

/// The folder of received mods.
#[derive(Debug, Clone)]
pub struct Cache {
    /// Where it is.
    pub dir: PathBuf,
    /// What it may hold, in bytes.
    pub budget: u64,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<ContentHash> {
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    let mut out = [0; 32];
    for (at, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * at..2 * at + 2], 16).ok()?;
    }
    Some(out)
}

impl Cache {
    /// The cache in `dir`, at its default size.
    #[must_use]
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            budget: BUDGET,
        }
    }

    /// The packages held, as `(content hash in hex, path)`. Names only: nothing is read.
    fn held(&self) -> Vec<(String, PathBuf)> {
        let Ok(read) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut held: Vec<(String, PathBuf)> = read
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|e| e == EXTENSION))
            .filter_map(|path| {
                let (content, _) = path.file_stem()?.to_str()?.split_once('-')?;
                Some((content.to_string(), path.clone()))
            })
            .collect();
        held.sort();
        held
    }

    /// The content hashes the folder holds a file for, by name alone: for a list of hosts.
    /// [`Self::lookup`] checks the file before anything mounts it.
    #[must_use]
    pub fn all_named(&self) -> Vec<ContentHash> {
        self.held()
            .iter()
            .filter_map(|(content, _)| unhex(content))
            .collect()
    }

    /// The mod of content hash `hash`, read and checked again: the file hashes as its name
    /// says, passes [`vet`] and holds the files `hash` names. A file that does not is
    /// removed.
    #[must_use]
    pub fn lookup(&self, hash: ContentHash) -> Option<Mod> {
        let content = hex(&hash);
        for (_, path) in self.held().into_iter().filter(|(c, _)| *c == content) {
            match check(&path, hash) {
                Some(module) => {
                    // Used now, so the last to go.
                    if let Ok(file) = std::fs::File::options().write(true).open(&path) {
                        let _ = file.set_modified(SystemTime::now());
                    }
                    return Some(module);
                }
                None => {
                    log::warn!("lan: removing a received mod that no longer checks: {path:?}");
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
        None
    }

    /// Checks `bytes` against `offer` and keeps them; `keep` are the content hashes of the
    /// join under way, which making room never removes.
    ///
    /// # Errors
    ///
    /// Why the package is refused. Nothing is written then.
    pub(super) fn store(
        &self,
        offer: &Offered,
        bytes: Vec<u8>,
        keep: &[ContentHash],
    ) -> Result<Mod, String> {
        let package = offer
            .package
            .map_err(|_| "it was not offered".to_string())?;
        if bytes.len() as u64 != package.size || sha256(&bytes) != package.sha {
            return Err("the bytes are not the ones offered".into());
        }
        let shared: std::sync::Arc<[u8]> = bytes.as_slice().into();
        let module = open_vetted(&offer.name, shared, Limits::LAN).map_err(|e| e.to_string())?;
        if content_hash(&module) != offer.hash {
            return Err("its race files are not the ones the host races".into());
        }
        let manifest = &module.manifest;
        if manifest.name != offer.name
            || manifest.version.to_string() != offer.version
            || manifest.authors != offer.authors
            || has_code(&module) != package.code
        {
            return Err("it is not what the host said it was".into());
        }
        if not_shareable(&module).is_some() {
            return Err("it is not one a host may send".into());
        }
        if !manifest.network_races || !changes_a_race(&module) {
            return Err("it changes no network race".into());
        }
        if !semver::Version::parse(env!("CARGO_PKG_VERSION"))
            .is_ok_and(|version| module.manifest.works_with(&version))
        {
            return Err("it needs another version of the game".into());
        }
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let path = self.dir.join(format!(
            "{}-{}.{EXTENSION}",
            hex(&offer.hash),
            hex(&package.sha)
        ));
        oag_io::write(&path, &bytes).map_err(|e| e.to_string())?;
        self.make_room(keep, offer.hash);
        Mod::open(&path).map_err(|e| e.to_string())
    }

    /// Removes the least recently used packages until the folder is within budget, sparing
    /// `keep` and `new`.
    fn make_room(&self, keep: &[ContentHash], new: ContentHash) {
        let spared: Vec<String> = keep.iter().chain([&new]).map(|h| hex(h)).collect();
        let mut total = 0;
        let mut old: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
        for (content, path) in self.held() {
            let Ok(meta) = path.metadata() else {
                continue;
            };
            total += meta.len();
            if !spared.contains(&content) {
                let used = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                old.push((used, meta.len(), path));
            }
        }
        old.sort();
        for (_, len, path) in old {
            if total <= self.budget {
                break;
            }
            if std::fs::remove_file(&path).is_ok() {
                total -= len;
            }
        }
    }
}

/// The mod in `path`, when the file is still the one stored under its name.
fn check(path: &std::path::Path, hash: ContentHash) -> Option<Mod> {
    let limits = Limits::LAN;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(limits.package + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    let stored = path.file_stem()?.to_str()?.split_once('-')?.1;
    if stored != hex(&sha256(&bytes)) {
        return None;
    }
    vet(&bytes, limits).ok()?;
    let module = Mod::open(path).ok()?;
    (content_hash(&module) == hash).then_some(module)
}
