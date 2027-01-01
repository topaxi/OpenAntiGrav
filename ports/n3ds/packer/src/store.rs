//! Where the converter's files go: a folder on a disk, or whatever a caller without one
//! keeps them in. Every path is relative to the data folder.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};

pub trait Store {
    /// Writes a file, making the folders above it.
    fn write(&self, path: &Path, bytes: &[u8]) -> Result<()>;
    /// Makes a folder, which may stay empty.
    fn folder(&self, path: &Path) -> Result<()>;
    /// A file written before.
    fn read(&self, path: &Path) -> Result<Vec<u8>>;
    fn exists(&self, path: &Path) -> bool;
    /// Takes a file away; one that is not there is not an error.
    fn remove(&self, path: &Path) -> Result<()>;
    /// The source the race reads the extracted `disc/` back from: the extraction itself,
    /// or `image` where there is no folder to open.
    fn readback(&self, image: &str) -> String;
    /// A folder the music decoder may use and the caller removes after.
    fn cache(&self) -> PathBuf;
}

/// A data folder on a disk. An empty root takes paths as they are given.
pub struct Folder(pub PathBuf);

impl Folder {
    fn at(&self, path: &Path) -> PathBuf {
        self.0.join(path)
    }
}

impl Store for Folder {
    fn write(&self, path: &Path, bytes: &[u8]) -> Result<()> {
        let to = self.at(path);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&to, bytes).with_context(|| format!("writing {}", to.display()))
    }

    fn folder(&self, path: &Path) -> Result<()> {
        Ok(std::fs::create_dir_all(self.at(path))?)
    }

    fn read(&self, path: &Path) -> Result<Vec<u8>> {
        let from = self.at(path);
        std::fs::read(&from).with_context(|| format!("reading {}", from.display()))
    }

    fn exists(&self, path: &Path) -> bool {
        self.at(path).exists()
    }

    fn remove(&self, path: &Path) -> Result<()> {
        match std::fs::remove_file(self.at(path)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                Err(error).with_context(|| format!("removing {}", path.display()))
            }
            _ => Ok(()),
        }
    }

    fn readback(&self, _image: &str) -> String {
        self.0.join("disc").to_string_lossy().into_owned()
    }

    fn cache(&self) -> PathBuf {
        self.0.join(".music-cache")
    }
}
