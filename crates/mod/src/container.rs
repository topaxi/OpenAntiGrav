//! A mod's files, read in place from a folder, a zip (on disk or in memory) or
//! the binary.

use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek, SeekFrom};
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

/// What the file system says of a mod's files, `(path, length, modification time)`: equal
/// stamps of one label mean unchanged files, for a cache of what was read from them.
pub type Stamp = Vec<(String, u64, std::time::SystemTime)>;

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
    File(Arc<Mutex<ZipArchive<BufReader<Window>>>>),
    /// A zip held in memory, opened afresh for each read so no lock is held:
    /// the web build reads from the page's thread and a worker, and the page's
    /// thread may not wait.
    Bytes(Arc<[u8]>, u64),
}

/// Tells one zip held in memory from another, for its [`Stamp`].
static HELD: oag_thread::counter::Counter64 = oag_thread::counter::Counter64::new(0);

/// What joins a zip's path to a place inside it in a [`Container::open`] path.
pub const NESTED: &str = "!/";

/// A file's bytes `start..start + len`, read and sought as if they were a file of their own:
/// a zip stored inside another zip.
#[derive(Debug)]
struct Window {
    file: File,
    start: u64,
    len: u64,
    pos: u64,
}

impl Window {
    fn new(file: File, start: u64, len: u64) -> Self {
        Self {
            file,
            start,
            len,
            pos: 0,
        }
    }

    fn whole(file: File) -> std::io::Result<Self> {
        let len = file.metadata()?.len();
        Ok(Self::new(file, 0, len))
    }
}

impl Read for Window {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let left = self.len.saturating_sub(self.pos);
        let want = usize::try_from(left).unwrap_or(usize::MAX).min(buf.len());
        if want == 0 {
            return Ok(0);
        }
        self.file.seek(SeekFrom::Start(self.start + self.pos))?;
        let got = self.file.read(&mut buf[..want])?;
        self.pos += got as u64;
        Ok(got)
    }
}

impl Seek for Window {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let target = match to {
            SeekFrom::Start(n) => i128::from(n),
            SeekFrom::End(d) => i128::from(self.len) + i128::from(d),
            SeekFrom::Current(d) => i128::from(self.pos) + i128::from(d),
        };
        let target = u64::try_from(target).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "seek before the start")
        })?;
        self.pos = target;
        Ok(target)
    }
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
        if !path.exists()
            && let Some((outer, inside)) = label.split_once(NESTED)
        {
            return Self::open_inside(&label, Path::new(outer), inside);
        }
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
        let window = Window::whole(file).map_err(|source| Error::Io {
            origin: label.clone(),
            source,
        })?;
        let mut archive = open_zip(&label, BufReader::new(window))?;
        let entries = entry_names(&label, &mut archive)?;
        Ok(Self::zip(
            label,
            origin,
            ZipSource::File(Arc::new(Mutex::new(archive))),
            entries,
        ))
    }

    /// Something inside a `.zip`, named `<zip>!/<inside>`: a folder of it when `inside` ends
    /// in `/`, else a zip stored in it, read where it lies with nothing extracted (a zip that
    /// was compressed into the outer one is read into memory instead). This is how a download
    /// that holds several packs offers each as its own container.
    ///
    /// # Errors
    ///
    /// The outer zip will not open, holds nothing by that name, or the inner one will not read.
    pub fn open_inside(label: &str, outer: &Path, inside: &str) -> Result<Self, Error> {
        let io = |source| Error::Io {
            origin: label.to_string(),
            source,
        };
        let file = File::open(outer).map_err(io)?;
        let window = Window::whole(file).map_err(io)?;
        let mut archive = open_zip(label, BufReader::new(window))?;
        if inside.ends_with('/') {
            let entries = entry_names(label, &mut archive)?;
            return Ok(Self {
                label: label.to_string(),
                origin: Origin::Zip,
                kind: Kind::Zip {
                    source: ZipSource::File(Arc::new(Mutex::new(archive))),
                    entries,
                    prefix: inside.to_string(),
                },
            });
        }
        let missing = |source| Error::Zip {
            origin: label.to_string(),
            source,
        };
        let (start, len, stored) = {
            let entry = archive.by_name(inside).map_err(missing)?;
            (
                entry.data_start(),
                entry.compressed_size(),
                entry.compression() == zip::CompressionMethod::Stored,
            )
        };
        let Some(start) = start.filter(|_| stored) else {
            let bytes = read_entry(label, &mut archive, inside)?
                .ok_or_else(|| missing(zip::result::ZipError::FileNotFound))?;
            return Self::zip_bytes(label, bytes.into());
        };
        let window = Window::new(File::open(outer).map_err(io)?, start, len);
        let mut inner = open_zip(label, BufReader::new(window))?;
        let entries = entry_names(label, &mut inner)?;
        Ok(Self::zip(
            label.to_string(),
            Origin::Zip,
            ZipSource::File(Arc::new(Mutex::new(inner))),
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
            ZipSource::Bytes(bytes, HELD.add(1)),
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

    /// The [`Stamp`] of the files: each file of a folder, the one archive of a zip, or for a
    /// zip held in memory a number no other one has. `None` for an embedded mod and where the
    /// file system will not say.
    #[must_use]
    pub fn stamp(&self) -> Option<Stamp> {
        let of = |name: String, path: &Path| {
            let meta = path.metadata().ok()?;
            Some((name, meta.len(), meta.modified().ok()?))
        };
        match &self.kind {
            Kind::Folder(root) => self
                .names()
                .into_iter()
                .map(|name| {
                    let path = root.join(&name);
                    of(name, &path)
                })
                .collect(),
            Kind::Zip {
                source: ZipSource::File(_),
                ..
            } => {
                let outer = self
                    .label
                    .split_once(NESTED)
                    .map_or(self.label.as_str(), |(outer, _)| outer);
                of(String::new(), Path::new(outer)).map(|entry| vec![entry])
            }
            Kind::Zip {
                source: ZipSource::Bytes(bytes, held),
                ..
            } => Some(vec![(
                held.to_string(),
                bytes.len() as u64,
                std::time::SystemTime::UNIX_EPOCH,
            )]),
            Kind::Memory(_) => None,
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
                    ZipSource::Bytes(bytes, _) => {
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

impl Container {
    /// [`Self::read`] for a file that is a stranger's: no more than `limit` bytes and one past
    /// it are read, whatever the entry's header says of its size, so a caller sees by the length
    /// that it is too long. A link is `None`.
    ///
    /// # Errors
    ///
    /// As [`Self::read`].
    pub fn read_up_to(&self, name: &str, limit: u64) -> Result<Option<Vec<u8>>, Error> {
        let name = clean(&self.label, name)?;
        let Kind::Zip {
            source: ZipSource::File(archive),
            prefix,
            ..
        } = &self.kind
        else {
            return Ok(self.read(&name)?.map(|mut bytes| {
                bytes.truncate(usize::try_from(limit.saturating_add(1)).unwrap_or(usize::MAX));
                bytes
            }));
        };
        let full = format!("{prefix}{name}");
        let mut archive = archive.lock().unwrap_or_else(|p| p.into_inner());
        let entry = match archive.by_name(&full) {
            Ok(entry) => entry,
            Err(zip::result::ZipError::FileNotFound) => return Ok(None),
            Err(source) => {
                return Err(Error::Zip {
                    origin: self.label.clone(),
                    source,
                });
            }
        };
        if entry.is_symlink() {
            return Ok(None);
        }
        let mut bytes = Vec::new();
        entry
            .take(limit.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|source| Error::Io {
                origin: format!("{}: {full}", self.label),
                source,
            })?;
        Ok(Some(bytes))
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

/// Whether `name` (under any wrapper) shows a container's root: a manifest, or a texture pack.
fn is_root(name: &str) -> bool {
    name == crate::MANIFEST || crate::texture_pack::is_pack_entry(name)
}

/// The one directory every entry sits under, when the manifest or a pack is under it and
/// not at the root: what zipping a mod's folder (rather than its contents) makes.
fn wrapper(entries: &[String]) -> String {
    // What a file manager adds beside a mod is not the mod's: it neither counts as a root nor
    // breaks "everything is under one folder".
    let entries: Vec<String> = entries
        .iter()
        .filter(|name| !is_junk(name))
        .cloned()
        .collect();
    let entries = entries.as_slice();
    if entries.iter().any(|name| is_root(name)) {
        return String::new();
    }
    let Some(first) = entries.first().and_then(|name| name.split_once('/')) else {
        return String::new();
    };
    let prefix = format!("{}/", first.0);
    if entries.iter().all(|name| name.starts_with(&prefix))
        && entries
            .iter()
            .filter_map(|name| name.strip_prefix(&prefix))
            .any(is_root)
    {
        prefix
    } else {
        String::new()
    }
}

/// An entry a file manager adds to a zip: macOS's `__MACOSX/` tree, `.DS_Store`, `Thumbs.db`.
fn is_junk(name: &str) -> bool {
    let base = name.rsplit('/').next().unwrap_or(name);
    name.starts_with("__MACOSX/")
        || base.eq_ignore_ascii_case(".DS_Store")
        || base.eq_ignore_ascii_case("Thumbs.db")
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
