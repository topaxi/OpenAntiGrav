//! A mod's files, read in place from a folder, a zip (on disk or in memory) or
//! the binary.

use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use zip::ZipArchive;

use crate::Error;

/// Which kind of place a mod is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// A directory.
    Folder,
    /// A `.zip`.
    Zip,
    /// A `.oagmod`.
    OagMod,
    /// Embedded in the binary.
    Builtin,
}

impl Origin {
    /// A word for the load report.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Folder => "folder",
            Self::Zip => "zip",
            Self::OagMod => "oagmod",
            Self::Builtin => "built in",
        }
    }
}

/// The files of one mod. A clone reads the same files.
#[derive(Debug, Clone)]
pub struct Container {
    label: String,
    origin: Origin,
    kind: Kind,
}

#[derive(Debug, Clone)]
enum Kind {
    Folder(PathBuf),
    Zip {
        source: ZipSource,
        /// Entry names as the zip spells them, files only.
        entries: Vec<String>,
        /// A single wrapping directory (`mymod/`) the zip's author zipped the
        /// folder with, stripped on every read; empty when there is none.
        prefix: String,
    },
    Memory(&'static [(&'static str, &'static [u8])]),
}

#[derive(Debug, Clone)]
enum ZipSource {
    File(Arc<Mutex<ZipArchive<BufReader<File>>>>),
    /// A zip held in memory, opened afresh for each read so no lock is held:
    /// the web build reads from the page's thread and a worker, and the page's
    /// thread may not wait.
    Bytes(Arc<[u8]>),
}

fn clean(origin: &str, name: &str) -> Result<String, Error> {
    let name = name.replace('\\', "/");
    let name = name.trim_start_matches("./");
    if name.starts_with('/')
        || name
            .split('/')
            .any(|part| part == ".." || part.contains(':'))
    {
        return Err(Error::BadName {
            origin: origin.to_string(),
            name: name.to_string(),
        });
    }
    Ok(name.to_string())
}

impl Container {
    /// A directory, `.zip` or `.oagmod`.
    ///
    /// # Errors
    ///
    /// The path will not open, or a zip's directory will not read.
    pub fn open(path: &Path) -> Result<Self, Error> {
        let label = path.display().to_string();
        if path.is_dir() {
            return Ok(Self {
                label,
                origin: Origin::Folder,
                kind: Kind::Folder(path.to_path_buf()),
            });
        }
        let file = File::open(path).map_err(|source| Error::Io {
            origin: label.clone(),
            source,
        })?;
        let origin = if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("oagmod"))
        {
            Origin::OagMod
        } else {
            Origin::Zip
        };
        let mut archive = open_zip(&label, BufReader::new(file))?;
        let entries = entry_names(&label, &mut archive)?;
        Ok(Self::zip(
            label,
            origin,
            ZipSource::File(Arc::new(Mutex::new(archive))),
            entries,
        ))
    }

    /// A `.zip` held in memory, for a build with no file system to read one from.
    ///
    /// # Errors
    ///
    /// The zip's directory will not read.
    pub fn zip_bytes(label: &str, bytes: Arc<[u8]>) -> Result<Self, Error> {
        let mut archive = open_zip(label, Cursor::new(bytes.clone()))?;
        let entries = entry_names(label, &mut archive)?;
        Ok(Self::zip(
            label.to_string(),
            Origin::Zip,
            ZipSource::Bytes(bytes),
            entries,
        ))
    }

    fn zip(label: String, origin: Origin, source: ZipSource, entries: Vec<String>) -> Self {
        let prefix = wrapper(&entries);
        Self {
            label,
            origin,
            kind: Kind::Zip {
                source,
                entries,
                prefix,
            },
        }
    }

    /// Files compiled into the binary, as `(path, bytes)`.
    #[must_use]
    pub fn memory(label: &str, files: &'static [(&'static str, &'static [u8])]) -> Self {
        Self {
            label: label.to_string(),
            origin: Origin::Builtin,
            kind: Kind::Memory(files),
        }
    }

    /// The file `name` on disk, for a folder mod; `None` for a zip, a
    /// `.oagmod` or an embedded mod, whose files are not on disk, and for a
    /// name that escapes the mod.
    #[must_use]
    pub fn local_path(&self, name: &str) -> Option<PathBuf> {
        let name = clean(&self.label, name).ok()?;
        match &self.kind {
            Kind::Folder(root) => Some(root.join(name)),
            Kind::Zip { .. } | Kind::Memory(_) => None,
        }
    }

    /// The path, or the name of an embedded mod.
    #[must_use]
    pub fn label(&self) -> String {
        self.label.clone()
    }

    /// What kind of place it is.
    #[must_use]
    pub fn origin(&self) -> Origin {
        self.origin
    }

    /// Whether the mod holds this path.
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.names().iter().any(|have| have == name)
    }

    /// Every file, by path inside the mod.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        let mut names = match &self.kind {
            Kind::Folder(root) => {
                let mut out = Vec::new();
                walk(root, root, &mut out);
                out
            }
            Kind::Zip {
                entries, prefix, ..
            } => entries
                .iter()
                .filter_map(|name| name.strip_prefix(prefix.as_str()))
                .map(str::to_string)
                .collect(),
            Kind::Memory(files) => files.iter().map(|(name, _)| (*name).to_string()).collect(),
        };
        names.sort();
        names
    }

    /// One file, or `None` when the mod has none by that path.
    ///
    /// # Errors
    ///
    /// The path escapes the mod, or the entry will not read (a method this
    /// build cannot decompress included).
    pub fn read(&self, name: &str) -> Result<Option<Vec<u8>>, Error> {
        let name = clean(&self.label, name)?;
        match &self.kind {
            Kind::Folder(root) => match std::fs::read(root.join(&name)) {
                Ok(bytes) => Ok(Some(bytes)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(source) => Err(Error::Io {
                    origin: self.label.clone(),
                    source,
                }),
            },
            Kind::Zip { source, prefix, .. } => {
                let full = format!("{prefix}{name}");
                match source {
                    ZipSource::File(archive) => {
                        let mut archive = archive.lock().unwrap_or_else(|p| p.into_inner());
                        read_entry(&self.label, &mut archive, &full)
                    }
                    ZipSource::Bytes(bytes) => {
                        let mut archive = open_zip(&self.label, Cursor::new(bytes.clone()))?;
                        read_entry(&self.label, &mut archive, &full)
                    }
                }
            }
            Kind::Memory(files) => Ok(files
                .iter()
                .find(|(have, _)| *have == name)
                .map(|(_, bytes)| bytes.to_vec())),
        }
    }
}

fn open_zip<R: Read + Seek>(label: &str, source: R) -> Result<ZipArchive<R>, Error> {
    ZipArchive::new(source).map_err(|source| Error::Zip {
        origin: label.to_string(),
        source,
    })
}

/// The zip's file entries, as it spells them.
fn entry_names<R: Read + Seek>(
    label: &str,
    archive: &mut ZipArchive<R>,
) -> Result<Vec<String>, Error> {
    archive
        .file_names()
        .filter_map(|name| match name {
            Ok(name) if name.ends_with('/') => None,
            Ok(name) => Some(Ok(name.into_owned())),
            Err(source) => Some(Err(source)),
        })
        .collect::<Result<_, _>>()
        .map_err(|source| Error::Zip {
            origin: label.to_string(),
            source,
        })
}

/// One entry's bytes, or `None` when the zip has none by that name.
fn read_entry<R: Read + Seek>(
    label: &str,
    archive: &mut ZipArchive<R>,
    full: &str,
) -> Result<Option<Vec<u8>>, Error> {
    let mut entry = match archive.by_name(full) {
        Ok(entry) => entry,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(source) => {
            return Err(Error::Zip {
                origin: label.to_string(),
                source,
            });
        }
    };
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes).map_err(|source| Error::Io {
        origin: format!("{label}: {full}"),
        source,
    })?;
    Ok(Some(bytes))
}

/// The one directory every entry sits under, when the manifest is under it and
/// not at the root: what zipping a mod's folder (rather than its contents) makes.
fn wrapper(entries: &[String]) -> String {
    let roots = [crate::MANIFEST, crate::texture_pack::INI];
    if entries.iter().any(|name| roots.contains(&name.as_str())) {
        return String::new();
    }
    let Some(first) = entries.first().and_then(|name| name.split_once('/')) else {
        return String::new();
    };
    let prefix = format!("{}/", first.0);
    if entries.iter().all(|name| name.starts_with(&prefix))
        && entries
            .iter()
            .any(|name| roots.iter().any(|root| name == &format!("{prefix}{root}")))
    {
        prefix
    } else {
        String::new()
    }
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(root, &path, out);
        } else if let Ok(relative) = path.strip_prefix(root) {
            out.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
}
