//! What goes along with an add without being able to cost it: a game's installed update, as a
//! folder or as one file. The caller says which and whether it still is what it was taken for;
//! nothing here knows what is in it.
//!
//! A folder is walked whole or not at all: a symbolic link, a special file, or more files or
//! levels than the bounds refuses it, so a part of a folder is never placed.

use std::io;
use std::path::{Path, PathBuf};

use super::{FileSource, Progress, Source, Stop, copy, same_volume};

/// The most files and folders one folder may hold.
const MAX_ENTRIES: usize = 4096;

/// The deepest a folder may nest.
const MAX_DEPTH: usize = 8;

/// A folder, or one file, to add beside the files.
#[allow(missing_debug_implementations)]
pub struct Folder<'a> {
    /// Where it is now.
    pub path: PathBuf,
    /// Whether the folder at this path (the original, or the staged copy) is what it was taken for.
    pub accept: &'a dyn Fn(&Path) -> bool,
}

/// What a folder holds, as paths relative to it.
pub(super) struct Tree {
    pub(super) root: PathBuf,
    /// Parents before children.
    dirs: Vec<PathBuf>,
    files: Vec<PathBuf>,
    pub(super) total: u64,
    /// `root` is a file of its own, with nothing to walk.
    file: bool,
}

impl Tree {
    pub(super) fn scan(root: &Path) -> io::Result<Self> {
        let own = std::fs::symlink_metadata(root)?;
        if !own.is_dir() && !own.is_file() {
            return Err(io::Error::other("not a folder or file of its own"));
        }
        let mut tree = Self {
            root: root.to_path_buf(),
            dirs: Vec::new(),
            files: Vec::new(),
            total: 0,
            file: own.is_file(),
        };
        if tree.file {
            tree.total = own.len();
        } else {
            tree.walk(Path::new(""), 0)?;
        }
        Ok(tree)
    }

    fn walk(&mut self, under: &Path, depth: usize) -> io::Result<()> {
        for entry in std::fs::read_dir(self.root.join(under))? {
            let entry = entry?;
            let path = under.join(entry.file_name());
            if self.files.len() + self.dirs.len() >= MAX_ENTRIES {
                return Err(io::Error::other("the folder holds too many files"));
            }
            // The entry's own type: a link is never followed.
            let kind = entry.file_type()?;
            if kind.is_dir() {
                if depth + 1 >= MAX_DEPTH {
                    return Err(io::Error::other("the folder is nested too deeply"));
                }
                self.dirs.push(path.clone());
                self.walk(&path, depth + 1)?;
            } else if kind.is_file() {
                self.total += entry.metadata()?.len();
                self.files.push(path);
            } else {
                return Err(io::Error::other(format!(
                    "{} is a link or a special file",
                    path.display()
                )));
            }
        }
        Ok(())
    }

    pub(super) fn on_volume_of(&self, dir: &Path) -> bool {
        same_volume(&self.root, dir)
    }

    /// The whole folder at `to`, which must not exist.
    pub(super) fn copy_to(&self, to: &Path, progress: &Progress) -> Result<(), Stop> {
        if self.file {
            let source = FileSource::new(self.root.clone())?;
            return copy(&source as &dyn Source, to, progress);
        }
        std::fs::create_dir(to)?;
        for dir in &self.dirs {
            std::fs::create_dir(to.join(dir))?;
        }
        for file in &self.files {
            let source = FileSource::new(self.root.join(file))?;
            copy(&source as &dyn Source, &to.join(file), progress)?;
        }
        Ok(())
    }

    /// Removes what was walked, and only that: a file that appeared since stays, and so does the
    /// folder that holds it. `false` when something is left.
    pub(super) fn remove(&self) -> bool {
        if self.file {
            return std::fs::remove_file(&self.root).is_ok();
        }
        for file in &self.files {
            let _ = std::fs::remove_file(self.root.join(file));
        }
        for dir in self.dirs.iter().rev() {
            let _ = std::fs::remove_dir(self.root.join(dir));
        }
        std::fs::remove_dir(&self.root).is_ok()
    }
}

/// `name` in `dir`, or `name (2)`, `name (3)`... when the folder already has one. A dot in a
/// folder's name starts no extension.
pub(super) fn free_folder_name(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if std::fs::symlink_metadata(&first).is_err() {
        return first;
    }
    (2..)
        .map(|n| dir.join(format!("{name} ({n})")))
        .find(|p| std::fs::symlink_metadata(p).is_err())
        .unwrap_or(first)
}

#[cfg(test)]
mod tests;
