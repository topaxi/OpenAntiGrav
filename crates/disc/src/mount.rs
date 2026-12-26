//! Where an image's bytes come from: a file, or a registered source.
//!
//! Every reader that opens the image itself (the CHD and raw-ISO sources, the
//! `.vpk` and PS4 package readers, the container sniff) opens it through
//! [`open`], finds the files beside it through [`files_in`] and asks what it is
//! through [`is_file`] and [`identity`], so the rest of the engine keeps one
//! path-based shape on every target.
//!
//! A [`Blob`] is random-access and synchronous, and is registered under a path
//! with [`register`]. The web page registers the files the player picked, which
//! has no filesystem (`docs/tools/web.md`). Android registers the games it
//! reads in place through a descriptor ([`VIRTUAL_ROOT`], `docs/tools/android.md`,
//! "Playing a game where it is"). On native a path nothing is registered under
//! is an ordinary file.

use std::io;
use std::path::{Path, PathBuf};

mod registry;

pub use registry::{Blob, BlobCursor, register, unregister};

#[cfg(unix)]
pub use registry::Deferred;

/// The folder every path a descriptor is registered under starts with. No file
/// system has it, so a registered path cannot shadow a real file, and one that
/// is not registered is gone rather than looked for on disk.
pub const VIRTUAL_ROOT: &str = "/oag-mounted";

/// Whether `path` names a registered source rather than a file.
#[must_use]
pub fn is_virtual(path: &Path) -> bool {
    path.starts_with(VIRTUAL_ROOT)
}

/// The folders directly holding a registered source under [`VIRTUAL_ROOT`], in
/// the order they were first registered: the search path a scan walks beside
/// the real one.
#[must_use]
pub fn virtual_folders() -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = Vec::new();
    for path in registry::paths() {
        if let Some(folder) = path.parent()
            && is_virtual(folder)
            && !folders.iter().any(|f| f == folder)
        {
            folders.push(folder.to_path_buf());
        }
    }
    folders
}

/// The handle a reader holds on the image.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
pub enum ImageFile {
    /// An ordinary file.
    File(std::fs::File),
    /// A registered source.
    Blob(BlobCursor),
}

/// The handle a reader holds on the image.
#[cfg(target_arch = "wasm32")]
pub type ImageFile = BlobCursor;

/// Opens the image at `path`.
///
/// # Errors
/// As [`std::fs::File::open`]; [`io::ErrorKind::NotFound`] for a path under
/// [`VIRTUAL_ROOT`] with nothing registered.
#[cfg(not(target_arch = "wasm32"))]
pub fn open(path: &Path) -> io::Result<ImageFile> {
    if let Some(cursor) = registry::cursor(path) {
        return Ok(ImageFile::Blob(cursor));
    }
    if is_virtual(path) {
        return Err(not_registered());
    }
    std::fs::File::open(path).map(ImageFile::File)
}

/// Opens the source registered at `path`.
///
/// # Errors
/// [`io::ErrorKind::NotFound`] when nothing is registered there.
#[cfg(target_arch = "wasm32")]
pub fn open(path: &Path) -> io::Result<ImageFile> {
    registry::cursor(path).ok_or_else(not_registered)
}

fn not_registered() -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, "no image registered here")
}

/// The image's length in bytes.
///
/// # Errors
/// As [`std::fs::File::metadata`].
#[cfg(not(target_arch = "wasm32"))]
pub fn len(file: &ImageFile) -> io::Result<u64> {
    match file {
        ImageFile::File(file) => file.metadata().map(|metadata| metadata.len()),
        ImageFile::Blob(cursor) => Ok(cursor.size()),
    }
}

/// The source's length in bytes.
///
/// # Errors
/// Never; the signature matches the native twin.
#[cfg(target_arch = "wasm32")]
#[allow(clippy::unnecessary_wraps)]
pub fn len(file: &ImageFile) -> io::Result<u64> {
    Ok(file.size())
}

/// Whether `path` is a file that can be opened: registered, or on disk.
#[must_use]
pub fn is_file(path: &Path) -> bool {
    registry::cursor(path).is_some() || (!is_virtual(path) && path.is_file())
}

/// The size and modification time (nanoseconds since the epoch, 0 when the
/// source does not say) of what is at `path`: what a cache keyed by a file
/// notices a replaced one by.
#[must_use]
pub fn identity(path: &Path) -> Option<(u64, u128)> {
    if let Some(cursor) = registry::cursor(path) {
        return Some((cursor.size(), cursor.modified()));
    }
    if is_virtual(path) {
        return None;
    }
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    Some((meta.len(), modified))
}

/// The one spelling of `path` a cache keys by: canonical for a real file, the
/// path itself for a registered source.
#[must_use]
pub fn canonical(path: &Path) -> PathBuf {
    if is_virtual(path) {
        return path.to_path_buf();
    }
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The files directly in the folder `dir`, in no particular order: how a
/// package reader finds the patch or DLC beside the file it was given. Nothing
/// for a folder that does not read.
#[must_use]
pub fn files_in(dir: &Path) -> Vec<PathBuf> {
    let registered = registry::paths()
        .into_iter()
        .filter(|at| at.parent() == Some(dir));
    #[cfg(target_arch = "wasm32")]
    return registered.collect();
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut found: Vec<PathBuf> = registered.collect();
        if !is_virtual(dir) {
            found.extend(
                std::fs::read_dir(dir)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|entry| entry.path())
                    .filter(|path| path.is_file()),
            );
        }
        found
    }
}

/// Everything at `path`, through [`open`].
///
/// # Errors
/// As [`open`], or the read failed.
pub fn read_all(path: &Path) -> io::Result<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    open(path)?.read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[cfg(not(target_arch = "wasm32"))]
impl io::Read for ImageFile {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::File(file) => file.read(buf),
            Self::Blob(cursor) => cursor.read(buf),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl io::Seek for ImageFile {
    fn seek(&mut self, from: io::SeekFrom) -> io::Result<u64> {
        match self {
            Self::File(file) => file.seek(from),
            Self::Blob(cursor) => cursor.seek(from),
        }
    }
}

#[cfg(test)]
mod tests;
