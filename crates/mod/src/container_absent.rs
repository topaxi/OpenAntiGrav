//! Stands in for `container.rs` on the console targets (`psp`, `horizon`), which read no
//! mods from files: only the ones embedded in the program open.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::Error;
use crate::origin::{Origin, Stamp};

/// The files of one embedded mod. A clone reads the same files.
#[derive(Debug, Clone)]
pub struct Container {
    label: String,
    files: &'static [(&'static str, &'static [u8])],
}

fn refused(label: &str) -> Error {
    Error::Io {
        origin: label.to_string(),
        source: std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "this build reads no mods from files",
        ),
    }
}

impl Container {
    /// Refuses every path.
    ///
    /// # Errors
    ///
    /// Always.
    pub fn open(path: &Path) -> Result<Self, Error> {
        Err(refused(&path.display().to_string()))
    }

    /// Refuses every zip.
    ///
    /// # Errors
    ///
    /// Always.
    pub fn zip_bytes(label: &str, _bytes: Arc<[u8]>) -> Result<Self, Error> {
        Err(refused(label))
    }

    /// Files compiled into the binary, as `(path, bytes)`.
    #[must_use]
    pub fn memory(label: &str, files: &'static [(&'static str, &'static [u8])]) -> Self {
        Self {
            label: label.to_string(),
            files,
        }
    }

    /// `None`: an embedded mod's files are not on disk.
    #[must_use]
    pub fn local_path(&self, _name: &str) -> Option<PathBuf> {
        None
    }

    /// `None`: an embedded mod's files do not change.
    #[must_use]
    pub fn stamp(&self) -> Option<Stamp> {
        None
    }

    /// The name of the embedded mod.
    #[must_use]
    pub fn label(&self) -> String {
        self.label.clone()
    }

    /// What kind of place it is.
    #[must_use]
    pub fn origin(&self) -> Origin {
        Origin::Builtin
    }

    /// Whether the mod holds this path.
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.files.iter().any(|(have, _)| *have == name)
    }

    /// Every file, by path inside the mod.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .files
            .iter()
            .map(|(name, _)| (*name).to_string())
            .collect();
        names.sort();
        names
    }

    /// One file, or `None` when the mod has none by that path.
    ///
    /// # Errors
    ///
    /// Never.
    pub fn read(&self, name: &str) -> Result<Option<Vec<u8>>, Error> {
        Ok(self
            .files
            .iter()
            .find(|(have, _)| *have == name)
            .map(|(_, bytes)| bytes.to_vec()))
    }

    /// [`Self::read`], cut one byte past `limit`.
    ///
    /// # Errors
    ///
    /// Never.
    pub fn read_up_to(&self, name: &str, limit: u64) -> Result<Option<Vec<u8>>, Error> {
        Ok(self.read(name)?.map(|mut bytes| {
            bytes.truncate(usize::try_from(limit.saturating_add(1)).unwrap_or(usize::MAX));
            bytes
        }))
    }
}
