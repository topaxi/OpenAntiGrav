//! The table of registered sources and the cursor a reader holds on one.

use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Random-access, synchronous bytes: what a registered source is.
pub trait Blob: Send + Sync {
    /// Total length in bytes.
    fn size(&self) -> u64;
    /// Copies bytes from `offset` into `buf`, returning how many; fewer
    /// than `buf.len()` only at the end. Any number of readers call this at
    /// once, so it holds no cursor.
    ///
    /// # Errors
    /// The backing store failed.
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<usize>;
    /// When the bytes last changed, in nanoseconds since the epoch; 0 when the
    /// source does not say.
    fn modified(&self) -> u128 {
        0
    }
}

impl Blob for Vec<u8> {
    fn size(&self) -> u64 {
        self.len() as u64
    }

    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
        let start = usize::try_from(offset)
            .unwrap_or(usize::MAX)
            .min(self.len());
        let n = buf.len().min(self.len() - start);
        buf[..n].copy_from_slice(&self[start..start + n]);
        Ok(n)
    }
}

/// Reads `file` at `offset` without relying on the descriptor's own position,
/// so one descriptor serves every reader.
fn file_read_at(file: &std::fs::File, buf: &mut [u8], offset: u64) -> io::Result<usize> {
    #[cfg(unix)]
    return std::os::unix::fs::FileExt::read_at(file, buf, offset);
    // Moves the position, which no reader here uses: each passes its offset.
    #[cfg(windows)]
    return std::os::windows::fs::FileExt::seek_read(file, buf, offset);
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (file, buf, offset);
        Err(io::ErrorKind::Unsupported.into())
    }
}

impl Blob for std::fs::File {
    fn size(&self) -> u64 {
        self.metadata().map_or(0, |m| m.len())
    }

    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
        file_read_at(self, buf, offset)
    }

    fn modified(&self) -> u128 {
        self.metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos())
    }
}

/// A file that is opened on its first read: a folder of hundreds of games is
/// listed without holding a descriptor for each.
pub struct Deferred {
    size: u64,
    modified: u128,
    open: Box<dyn Fn() -> io::Result<std::fs::File> + Send + Sync>,
    file: std::sync::OnceLock<std::fs::File>,
}

impl std::fmt::Debug for Deferred {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Deferred")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl Deferred {
    /// `size` and `modified` are what the lister said; `open` is asked once,
    /// and again after it failed.
    pub fn new(
        size: u64,
        modified: u128,
        open: impl Fn() -> io::Result<std::fs::File> + Send + Sync + 'static,
    ) -> Self {
        Self {
            size,
            modified,
            open: Box::new(open),
            file: std::sync::OnceLock::new(),
        }
    }

    fn file(&self) -> io::Result<&std::fs::File> {
        if let Some(file) = self.file.get() {
            return Ok(file);
        }
        let opened = (self.open)()?;
        // Another reader may have opened it meanwhile; one of the two is closed.
        Ok(self.file.get_or_init(|| opened))
    }
}

impl Blob for Deferred {
    fn size(&self) -> u64 {
        self.size
    }

    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
        file_read_at(self.file()?, buf, offset)
    }

    fn modified(&self) -> u128 {
        self.modified
    }
}

/// Each entry: where, what, and the number of this registration.
type Mounts = Vec<(PathBuf, Arc<dyn Blob>, u64)>;
static MOUNTS: Mutex<Mounts> = Mutex::new(Vec::new());
static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

/// Spinning rather than waiting on a browser page's thread, where a worker
/// opening an image at the same moment would otherwise make it trap.
fn mounts() -> MutexGuard<'static, Mounts> {
    oag_thread::lock(&MOUNTS).unwrap_or_else(PoisonError::into_inner)
}

/// Makes `blob` openable at `path`, replacing whatever was there.
pub fn register(path: impl Into<PathBuf>, blob: Arc<dyn Blob>) {
    let path = path.into();
    let mut mounts = mounts();
    mounts.retain(|(at, ..)| *at != path);
    let serial = u64::from(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    mounts.push((path, blob, serial));
}

/// Forgets the source at `path`. A reader already holding it keeps it.
pub fn unregister(path: &Path) {
    mounts().retain(|(at, ..)| at != path);
}

pub(super) fn paths() -> Vec<PathBuf> {
    mounts().iter().map(|(at, ..)| at.clone()).collect()
}

pub(super) fn cursor(path: &Path) -> Option<BlobCursor> {
    mounts()
        .iter()
        .find(|(at, ..)| at == path)
        .map(|(_, blob, serial)| BlobCursor {
            blob: Arc::clone(blob),
            serial: *serial,
            pos: 0,
        })
}

/// A cursor over a registered source.
pub struct BlobCursor {
    blob: Arc<dyn Blob>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    serial: u64,
    pos: u64,
}

impl BlobCursor {
    /// Which registration this reads: a path registered again is another one.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn registration(&self) -> u64 {
        self.serial
    }

    pub(super) fn size(&self) -> u64 {
        self.blob.size()
    }

    pub(super) fn modified(&self) -> u128 {
        self.blob.modified()
    }
}

impl std::fmt::Debug for BlobCursor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BlobCursor")
            .field("size", &self.blob.size())
            .field("pos", &self.pos)
            .finish()
    }
}

impl Read for BlobCursor {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.blob.read_at(self.pos, buf)?;
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for BlobCursor {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let target = match from {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(delta) => self.blob.size().checked_add_signed(delta),
            SeekFrom::Current(delta) => self.pos.checked_add_signed(delta),
        };
        self.pos = target
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "seek before the start"))?;
        Ok(self.pos)
    }
}
