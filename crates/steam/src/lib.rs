//! Non-Steam shortcuts for a player's Steam library.
//!
//! [`Steam`] is one account's `config` folder on one install. [`Steam::add`]
//! registers a title there, [`Steam::remove`] takes it out, and both refuse
//! while Steam runs. The pieces are public so each can be tested alone:
//! [`install`] finds installs and accounts, [`running`] tells if Steam is up,
//! [`vdf`] is the binary format and [`shortcuts`] the list inside it.

pub mod install;
pub mod layout;
pub mod running;
pub mod shortcuts;
pub mod vdf;

#[cfg(test)]
mod fixtures;

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use shortcuts::crc32;

pub use install::{Account, Choice, Install};
pub use running::Probe;
pub use shortcuts::{Change, LAUNCH_FLAG, Shortcuts, Spec};

/// The suffix of the one-time copy of the shortcut list taken before our first change.
const BACKUP: &str = "oag-backup";

/// One artwork file: its bytes and the extension Steam finds it by (`png`, `jpg`, `ico`...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtFile {
    /// The file's content.
    pub bytes: Vec<u8>,
    /// The extension, without the dot.
    pub ext: String,
}

impl ArtFile {
    /// A PNG.
    #[must_use]
    pub fn png(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            ext: "png".into(),
        }
    }
}

/// Artwork for one shortcut. Every part is optional.
#[derive(Debug, Clone, Default)]
pub struct Artwork {
    /// 1920x620 library background (`<appid>_hero`).
    pub hero: Option<ArtFile>,
    /// 460x215 wide capsule (`<appid>`).
    pub wide: Option<ArtFile>,
    /// 600x900 portrait capsule (`<appid>p`), what Big Picture and the Deck's library draw.
    pub portrait: Option<ArtFile>,
    /// The shortcut's icon (`<appid>_icon`).
    pub icon: Option<ArtFile>,
}

impl Artwork {
    fn parts(&self) -> [(&Option<ArtFile>, &'static str); 4] {
        [
            (&self.hero, "_hero"),
            (&self.wide, ""),
            (&self.portrait, "p"),
            (&self.icon, "_icon"),
        ]
    }
}

/// Why an operation did not happen.
#[derive(Debug)]
pub enum Error {
    /// Steam is running and would overwrite the change.
    SteamRunning,
    /// The title id is empty.
    BadTitleId,
    /// The shortcut list is not a file this crate will rewrite.
    Vdf(vdf::Error),
    /// A file could not be read or written.
    Io {
        /// What was being done.
        what: &'static str,
        /// To which file.
        path: PathBuf,
        /// The system's reason.
        source: std::io::Error,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SteamRunning => write!(
                f,
                "Steam is running; close it completely (Steam menu, Exit), then try again"
            ),
            Self::BadTitleId => write!(f, "the title has no id"),
            Self::Vdf(why) => write!(
                f,
                "shortcuts.vdf is not in a form that is safe to rewrite ({why}); it was left alone"
            ),
            Self::Io { what, path, source } => {
                write!(f, "{what} {}: {source}", path.display())
            }
        }
    }
}

impl std::error::Error for Error {}

/// What an [`Steam::add`] did.
#[derive(Debug)]
pub struct Added {
    /// New, updated or already right.
    pub change: Change,
    /// The id Steam files the shortcut and its artwork under.
    pub appid: u32,
    /// The name the library shows the shortcut under, which is the player's if they renamed it.
    pub name: String,
    /// Artwork that could not be placed. The shortcut was still written.
    pub warnings: Vec<String>,
}

/// One account on one install.
#[derive(Debug, Clone)]
pub struct Steam {
    /// The install.
    pub install: Install,
    /// The account.
    pub account: Account,
    /// How to tell Steam is running.
    pub probe: Probe,
    /// Write even while Steam runs. Steam may overwrite the change when it
    /// exits; only an explicit request from the user sets this.
    pub allow_running: bool,
}

impl Steam {
    /// `config/shortcuts.vdf`.
    #[must_use]
    pub fn shortcuts_path(&self) -> PathBuf {
        self.account.dir.join("config/shortcuts.vdf")
    }

    /// `config/grid`, where artwork goes.
    #[must_use]
    pub fn grid_dir(&self) -> PathBuf {
        self.account.dir.join("config/grid")
    }

    fn load(&self) -> Result<Shortcuts, Error> {
        match fs::read(self.shortcuts_path()) {
            Ok(bytes) => Shortcuts::parse(&bytes).map_err(Error::Vdf),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Shortcuts::empty()),
            Err(source) => Err(Error::Io {
                what: "reading",
                path: self.shortcuts_path(),
                source,
            }),
        }
    }

    /// Whether `title_id` has a shortcut here. Reads only, so it works while
    /// Steam runs.
    ///
    /// # Errors
    /// The list cannot be read.
    pub fn registered(&self, title_id: &str) -> Result<bool, Error> {
        Ok(self.load()?.entry_of(title_id).is_some())
    }

    /// Registers `spec`, or updates its existing shortcut, and places `art`.
    ///
    /// # Errors
    /// Steam is running, the list is unreadable or cannot be written. Nothing
    /// is changed then. Artwork trouble is a warning in the result instead.
    pub fn add(&self, spec: &Spec, art: &Artwork) -> Result<Added, Error> {
        if spec.title_id.is_empty() {
            return Err(Error::BadTitleId);
        }
        if !self.allow_running && self.probe.steam_running() {
            return Err(Error::SteamRunning);
        }
        let mut list = self.load()?;
        let appid = list
            .appid_of(&spec.title_id)
            .unwrap_or_else(|| shortcuts::new_appid(&spec.exe, &spec.name));
        let mut spec = spec.clone();
        let mut warnings = Vec::new();
        let icon = place_art(&self.grid_dir(), appid, art, &mut warnings);
        if let Some(path) = icon {
            spec.icon = path.display().to_string();
        }
        let change = list.upsert(&spec);
        if change != Change::Unchanged {
            self.save(&list)?;
        }
        let name = list
            .entry_of(&spec.title_id)
            .and_then(|e| e.str("AppName"))
            .unwrap_or(&spec.name)
            .to_string();
        Ok(Added {
            change,
            appid,
            name,
            warnings,
        })
    }

    /// Removes `title_id`'s shortcut and the artwork we placed for it. Nothing
    /// else is touched; the title's own files are not ours to delete.
    ///
    /// Returns whether there was a shortcut.
    ///
    /// # Errors
    /// Steam is running, or the list is unreadable or cannot be written.
    pub fn remove(&self, title_id: &str) -> Result<bool, Error> {
        if !self.allow_running && self.probe.steam_running() {
            return Err(Error::SteamRunning);
        }
        let mut list = self.load()?;
        let Some(appid) = list.appid_of(title_id) else {
            return Ok(false);
        };
        let name = list
            .entry_of(title_id)
            .and_then(|e| e.str("AppName"))
            .map(str::to_string);
        if !list.remove(title_id) {
            return Ok(false);
        }
        self.save(&list)?;
        remove_art(&self.grid_dir(), appid);
        if let Some(name) = name {
            layout::remove(&self.install.root, self.account.id, &name);
        }
        Ok(true)
    }

    fn save(&self, list: &Shortcuts) -> Result<(), Error> {
        let path = self.shortcuts_path();
        let bytes = list.to_bytes().map_err(Error::Vdf)?;
        let io = |what, source| Error::Io {
            what,
            path: path.clone(),
            source,
        };
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| io("creating the folder of", e))?;
        }
        let existing = fs::metadata(&path).ok();
        if existing.is_some() {
            let backup = path.with_extension(format!("vdf.{BACKUP}"));
            if !backup.exists() {
                fs::copy(&path, &backup).map_err(|e| io("backing up", e))?;
            }
        }
        oag_io::write_bytes(&path, bytes).map_err(|e| io("writing", e))?;
        if let Some(meta) = existing {
            let _ = fs::set_permissions(&path, meta.permissions());
        }
        Ok(())
    }
}

fn manifest(grid: &Path, appid: u32) -> PathBuf {
    grid.join(format!("{appid}.oag-art"))
}

/// One line of the art list: a file we wrote, and the CRC-32 of what we wrote, so a picture
/// the player put over it (Steam's own "set custom artwork" keeps the name) reads as theirs.
struct Placed {
    name: String,
    /// `None` on a line written before the list kept sums: taken as ours.
    sum: Option<u32>,
}

impl Placed {
    fn still_ours(&self, grid: &Path) -> bool {
        self.sum.is_none_or(|sum| {
            fs::read(grid.join(&self.name)).map_or(true, |bytes| crc32(&bytes) == sum)
        })
    }

    fn line(&self) -> String {
        match self.sum {
            Some(sum) => format!("{}\t{sum:08x}", self.name),
            None => self.name.clone(),
        }
    }
}

fn read_manifest(grid: &Path, appid: u32) -> Vec<Placed> {
    fs::read_to_string(manifest(grid, appid))
        .unwrap_or_default()
        .lines()
        .map(|line| match line.split_once('\t') {
            Some((name, sum)) => Placed {
                name: name.to_string(),
                sum: u32::from_str_radix(sum, 16).ok(),
            },
            None => Placed {
                name: line.to_string(),
                sum: None,
            },
        })
        .collect()
}

/// Writes each part of `art` under `grid` unless a file for that part exists that we did not
/// place (the player's own artwork wins). A part we placed before is replaced, and so is its
/// file of another extension. Returns the icon's path when the icon is in place.
fn place_art(
    grid: &Path,
    appid: u32,
    art: &Artwork,
    warnings: &mut Vec<String>,
) -> Option<PathBuf> {
    if art.parts().iter().all(|(file, _)| file.is_none()) {
        return None;
    }
    let mut placed = read_manifest(grid, appid);
    let mut icon = None;
    if let Err(e) = fs::create_dir_all(grid) {
        warnings.push(format!(
            "artwork skipped, cannot create {}: {e}",
            grid.display()
        ));
        return None;
    }
    for (file, suffix) in art.parts() {
        let Some(file) = file else { continue };
        let stem = format!("{appid}{suffix}");
        let name = format!("{stem}.{}", file.ext);
        let path = grid.join(&name);
        let is_ours = placed.iter().any(|p| p.name == name && p.still_ours(grid));
        // The player's file for this part under either name Steam reads, or ours.
        let theirs = ["png", "jpg", "jpeg"]
            .iter()
            .map(|ext| format!("{stem}.{ext}"))
            .find(|other| {
                (*other != name || !is_ours)
                    && grid.join(other).exists()
                    && !placed
                        .iter()
                        .any(|p| p.name == *other && p.still_ours(grid))
            });
        if theirs.is_none() {
            // An earlier file of ours for this part under another extension would shadow this one.
            let same_part = |n: &str| {
                n.strip_prefix(&stem)
                    .is_some_and(|rest| rest.starts_with('.') && !rest[1..].contains('.'))
            };
            for old in placed
                .iter()
                .filter(|p| same_part(&p.name) && p.name != name && p.still_ours(grid))
            {
                let _ = fs::remove_file(grid.join(&old.name));
            }
            placed.retain(|p| !same_part(&p.name));
            match oag_io::write_bytes(&path, &file.bytes) {
                Ok(()) => placed.push(Placed {
                    name: name.clone(),
                    sum: Some(crc32(&file.bytes)),
                }),
                Err(e) => {
                    warnings.push(format!("artwork {name} not written: {e}"));
                    continue;
                }
            }
        }
        if suffix == "_icon" {
            icon = Some(theirs.map_or(path, |theirs| grid.join(theirs)));
        }
    }
    let list: Vec<String> = placed.iter().map(Placed::line).collect();
    if let Err(e) = oag_io::write(manifest(grid, appid), list.join("\n")) {
        warnings.push(format!("artwork list not written: {e}"));
    }
    icon
}

fn remove_art(grid: &Path, appid: u32) {
    let list = manifest(grid, appid);
    if !list.exists() {
        return;
    }
    for placed in read_manifest(grid, appid) {
        if placed.name.contains('/') || placed.name.contains("..") || !placed.still_ours(grid) {
            continue;
        }
        let _ = fs::remove_file(grid.join(&placed.name));
    }
    let _ = fs::remove_file(list);
}

#[cfg(test)]
mod tests;
