//! Where a seek index is kept, and finding it again.
//!
//! Natively `<cache>/<vpk path hash>/<key>.idx`, the key being the `.vpk`'s size
//! and modification time plus the entry's offset, sizes and CRC32, so a changed
//! `.vpk` is indexed again. A browser has no file system: its indexes are held in
//! memory under the same kind of key (without the time), which the page saves and
//! hands back ([`import_index`], [`export_index`]).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex, OnceLock};

use super::index::{Index, Of};
use super::{Member, ZipEntry};

static CACHE_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Says where seek indexes go, once for the process. The default is
/// `<user cache>/oag/vpk`.
pub fn set_cache_dir(dir: PathBuf) {
    let _ = CACHE_DIR.set(dir);
}

/// Where seek indexes go.
#[must_use]
pub fn cache_dir() -> PathBuf {
    CACHE_DIR.get().cloned().unwrap_or_else(|| {
        dirs::cache_dir().map_or_else(
            || PathBuf::from("data/cache/vpk"),
            |cache| cache.join("oag").join("vpk"),
        )
    })
}

/// Why indexing stopped.
#[derive(Debug, thiserror::Error)]
pub enum IndexError {
    /// The disk holding the cache is full.
    #[error("not enough disk space in {dir} for a seek index")]
    NoSpace {
        /// The cache directory.
        dir: PathBuf,
    },
    /// The player asked to stop.
    #[error("indexing was cancelled")]
    Cancelled,
    /// The data does not inflate to what the ZIP says it holds.
    #[error("{0}")]
    Damaged(String),
    /// The file system refused.
    #[error("{0}")]
    Io(String),
}

/// How an indexing pass reports and is stopped.
#[derive(Debug, Clone, Copy)]
pub struct Watch<'a> {
    /// Inflated bytes passed over so far, across every entry of the set.
    pub done: &'a AtomicU64,
    /// Set to stop at the next block.
    pub cancel: &'a AtomicBool,
}

/// FNV-1a: stable across builds, which `std`'s hasher does not promise.
fn fnv(parts: &[&[u8]]) -> u64 {
    parts
        .iter()
        .flat_map(|p| p.iter())
        .fold(0xcbf2_9ce4_8422_2325, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        })
}

/// Where one entry's index goes.
#[derive(Debug, Clone)]
pub(super) struct Slot {
    pub(super) path: PathBuf,
    of: Of,
}

#[cfg(target_arch = "wasm32")]
impl Slot {
    fn size(&self) -> u64 {
        self.of.size
    }
}

pub(super) fn of(entry: &ZipEntry) -> Of {
    Of {
        size: entry.size,
        packed: entry.packed,
        crc: entry.crc,
    }
}

/// Indexes already opened, shared by every reader of the process.
static OPEN: Mutex<Vec<(PathBuf, Arc<Index>)>> = Mutex::new(Vec::new());

fn opened(path: &Path) -> Option<Arc<Index>> {
    let open = oag_thread::lock(&OPEN).expect("the index lock");
    open.iter()
        .find(|(at, _)| at == path)
        .map(|(_, i)| Arc::clone(i))
}

fn keep(path: &Path, index: Index) -> Arc<Index> {
    let index = Arc::new(index);
    let mut open = oag_thread::lock(&OPEN).expect("the index lock");
    open.retain(|(at, _)| at != path);
    open.push((path.to_path_buf(), Arc::clone(&index)));
    index
}

pub(super) fn slot(cache: &Path, vpk: &Path, entry: &ZipEntry) -> Option<Slot> {
    let (length, modified) = identity(vpk)?;
    let key = fnv(&[
        &length.to_le_bytes(),
        &modified.to_le_bytes(),
        &entry.local.to_le_bytes(),
        &entry.size.to_le_bytes(),
        &entry.packed.to_le_bytes(),
        &entry.crc.to_le_bytes(),
    ]);
    let home = cache.join(format!("{:016x}", fnv(&[canonical(vpk).as_bytes()])));
    Some(Slot {
        path: home.join(format!("{key:016x}.idx")),
        of: of(entry),
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn identity(vpk: &Path) -> Option<(u64, u128)> {
    let meta = std::fs::metadata(vpk).ok()?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    Some((meta.len(), modified))
}

#[cfg(not(target_arch = "wasm32"))]
fn canonical(vpk: &Path) -> String {
    std::fs::canonicalize(vpk)
        .unwrap_or_else(|_| vpk.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

#[cfg(target_arch = "wasm32")]
fn identity(vpk: &Path) -> Option<(u64, u128)> {
    let file = crate::mount::open(vpk).ok()?;
    Some((crate::mount::len(&file).ok()?, 0))
}

#[cfg(target_arch = "wasm32")]
fn canonical(vpk: &Path) -> String {
    vpk.to_string_lossy().into_owned()
}

#[cfg(not(target_arch = "wasm32"))]
impl Slot {
    /// The index, if a whole one of this entry is there.
    pub(super) fn open(&self) -> Option<Arc<Index>> {
        // A file taken away since it was opened is not served from memory.
        if !self.path.is_file() {
            return None;
        }
        if let Some(index) = opened(&self.path) {
            return Some(index);
        }
        let file = std::fs::File::open(&self.path).ok()?;
        let index = Index::open(super::index::Backing::File(Mutex::new(file)), self.of)?;
        Some(keep(&self.path, index))
    }

    /// Drops an index that failed a read, so the next start builds it again.
    pub(super) fn forget(&self) {
        oag_thread::lock(&OPEN)
            .expect("the index lock")
            .retain(|(at, _)| *at != self.path);
        let _ = std::fs::remove_file(&self.path);
    }
}

#[cfg(target_arch = "wasm32")]
impl Slot {
    pub(super) fn open(&self) -> Option<Arc<Index>> {
        if let Some(index) = opened(&self.path) {
            return Some(index);
        }
        let bytes = memory::get(&self.path)?;
        let index = Index::open(super::index::Backing::Memory(bytes), self.of)?;
        Some(keep(&self.path, index))
    }

    pub(super) fn forget(&self) {
        oag_thread::lock(&OPEN)
            .expect("the index lock")
            .retain(|(at, _)| *at != self.path);
        memory::remove(&self.path);
    }
}

/// The browser's indexes: bytes in the module's memory, shared by its workers.
#[cfg(target_arch = "wasm32")]
mod memory {
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    static HELD: Mutex<Vec<(PathBuf, Arc<Vec<u8>>)>> = Mutex::new(Vec::new());

    pub(super) fn get(path: &Path) -> Option<Arc<Vec<u8>>> {
        let held = oag_thread::lock(&HELD).expect("the index lock");
        held.iter()
            .find(|(at, _)| at == path)
            .map(|(_, b)| Arc::clone(b))
    }

    pub(super) fn put(path: &Path, bytes: Vec<u8>) {
        let mut held = oag_thread::lock(&HELD).expect("the index lock");
        held.retain(|(at, _)| at != path);
        held.push((path.to_path_buf(), Arc::new(bytes)));
    }

    pub(super) fn remove(path: &Path) {
        oag_thread::lock(&HELD)
            .expect("the index lock")
            .retain(|(at, _)| at != path);
    }
}

/// Hands back an index the page saved under `key` ([`super::index_keys`]). It
/// is checked when it is first used.
#[cfg(target_arch = "wasm32")]
pub fn import_index(key: &str, bytes: Vec<u8>) {
    memory::put(Path::new(key), bytes);
}

/// The bytes of the index under `key`, for the page to save.
#[cfg(target_arch = "wasm32")]
#[must_use]
pub fn export_index(key: &str) -> Option<Vec<u8>> {
    memory::get(Path::new(key)).map(|bytes| bytes.to_vec())
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn write_error(error: &std::io::Error, dir: &Path) -> IndexError {
    match error.kind() {
        std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded => {
            IndexError::NoSpace {
                dir: dir.to_path_buf(),
            }
        }
        _ => IndexError::Io(format!("{}: {error}", dir.display())),
    }
}

/// Indexes one entry of `member` unless a whole index is already there.
pub(super) fn index_entry(
    member: &mut Member,
    entry: &ZipEntry,
    slot: &Slot,
    span: u64,
    watch: Watch<'_>,
) -> Result<(), IndexError> {
    if slot.open().is_some() {
        watch
            .done
            .fetch_add(entry.size, std::sync::atomic::Ordering::Relaxed);
        return Ok(());
    }
    let start = member
        .data_start(entry)
        .map_err(|e| IndexError::Damaged(e.to_string()))?;
    let source = member
        .stream(start, entry.packed)
        .map_err(|e| IndexError::Io(e.to_string()))?;
    write_index(source, slot, span, watch).map_err(|error| match error {
        IndexError::Damaged(why) => IndexError::Damaged(format!("{}: {why}", entry.name)),
        other => other,
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn write_index(
    source: impl std::io::Read,
    slot: &Slot,
    span: u64,
    watch: Watch<'_>,
) -> Result<(), IndexError> {
    let home = slot.path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(home).map_err(|e| write_error(&e, home))?;
    let part = slot
        .path
        .with_extension(format!("tmp-{}", std::process::id()));
    let written = std::fs::File::create(&part)
        .map_err(|e| write_error(&e, home))
        .and_then(|file| {
            let mut out = std::io::BufWriter::new(file);
            super::index::build(source, &mut out, slot.of, span, watch, |e| {
                write_error(e, home)
            })?;
            out.into_inner()
                .map_err(|e| write_error(e.error(), home))?
                .sync_all()
                .map_err(|e| write_error(&e, home))
        })
        .and_then(|()| std::fs::rename(&part, &slot.path).map_err(|e| write_error(&e, home)));
    if written.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    written
}

#[cfg(target_arch = "wasm32")]
fn write_index(
    source: impl std::io::Read,
    slot: &Slot,
    span: u64,
    watch: Watch<'_>,
) -> Result<(), IndexError> {
    // Held for good: sized once rather than doubled into.
    let mut out = Vec::with_capacity(super::index_bytes(slot.size()) as usize);
    super::index::build(source, &mut out, slot.of, span, watch, |e| {
        IndexError::Io(e.to_string())
    })?;
    memory::put(&slot.path, out);
    Ok(())
}

fn hex16(name: Option<&std::ffi::OsStr>) -> bool {
    name.and_then(|n| n.to_str())
        .is_some_and(|n| n.len() == 16 && n.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Deletes the whole-entry copies (`<key>.bin`, `.ok`, `.part-*`) an earlier
/// build unpacked, from every `.vpk`'s folder in `cache`: gigabytes nothing reads.
/// Only names this cache wrote are touched.
pub(super) fn sweep_unpacked(cache: &Path) {
    let Ok(homes) = std::fs::read_dir(cache) else {
        return;
    };
    for home in homes.flatten().map(|e| e.path()) {
        if !hex16(home.file_name()) {
            continue;
        }
        let Ok(files) = std::fs::read_dir(&home) else {
            continue;
        };
        for path in files.flatten().map(|e| e.path()) {
            let extension = path.extension().and_then(|x| x.to_str()).unwrap_or("");
            let old = extension == "bin" || extension == "ok" || extension.starts_with("part-");
            if old && hex16(path.file_stem()) {
                let _ = std::fs::remove_file(path);
            }
        }
        // Fails while anything is left in it, which is the point.
        let _ = std::fs::remove_dir(&home);
    }
}

/// Removes indexes a `.vpk` left behind from an earlier version of itself.
pub(super) fn forget_stale(keep: &[Slot]) {
    let Some(home) = keep.first().and_then(|s| s.path.parent()) else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(home) else {
        return;
    };
    for path in entries.flatten().map(|e| e.path()) {
        if !keep.iter().any(|s| s.path == path) {
            let _ = std::fs::remove_file(path);
        }
    }
}
