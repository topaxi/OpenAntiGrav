//! Unpacking an over-limit deflated entry to disk, once, and finding it again.
//!
//! A deflate stream has no random access without a seek index, and building one
//! (zlib's `zran`) needs `inflatePrime`, which the pure-Rust inflater this crate
//! uses does not offer. So the entry is written out whole, verified against the
//! central directory's size and CRC32, and then read at random like a stored one.
//!
//! The copy lives at `<cache>/<vpk path hash>/<entry key>.bin` with a `.ok`
//! beside it. The key is the `.vpk`'s size and modification time plus the entry's
//! offset, size and CRC, so a changed `.vpk` unpacks again. A copy is read only
//! while its `.ok` names the file's own size, modification time and CRC: anything
//! that wrote to it, or a truncated copy, is unpacked again. A bit flipped by
//! the disk under an unchanged modification time is not caught (re-hashing
//! gigabytes on every launch was the price of catching it).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use super::{Member, ZipEntry};

static CACHE_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Says where unpacked entries go, once for the process. The default is
/// `<user cache>/oag/vpk`.
pub fn set_cache_dir(dir: PathBuf) {
    let _ = CACHE_DIR.set(dir);
}

/// Where unpacked entries go.
#[must_use]
pub fn cache_dir() -> PathBuf {
    CACHE_DIR.get().cloned().unwrap_or_else(|| {
        dirs::cache_dir().map_or_else(
            || PathBuf::from("data/cache/vpk"),
            |cache| cache.join("oag").join("vpk"),
        )
    })
}

/// Why an unpack stopped.
#[derive(Debug, thiserror::Error)]
pub enum UnpackError {
    /// The disk holding the cache is full.
    #[error("not enough disk space in {dir} to unpack {needed} bytes")]
    NoSpace {
        /// The cache directory.
        dir: PathBuf,
        /// Bytes still to be written.
        needed: u64,
    },
    /// The player asked to stop.
    #[error("unpacking was cancelled")]
    Cancelled,
    /// The data does not inflate to what the ZIP says it holds.
    #[error("{0}")]
    Damaged(String),
    /// The file system refused.
    #[error("{0}")]
    Io(String),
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

fn mtime_nanos(meta: &std::fs::Metadata) -> u128 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos())
}

/// Where one entry's copy goes.
#[derive(Debug, Clone)]
pub(super) struct Slot {
    pub(super) bin: PathBuf,
    ok: PathBuf,
    size: u64,
    crc: u32,
}

pub(super) fn slot(cache: &Path, vpk: &Path, entry: &ZipEntry) -> Option<Slot> {
    let meta = std::fs::metadata(vpk).ok()?;
    let real = std::fs::canonicalize(vpk).unwrap_or_else(|_| vpk.to_path_buf());
    let home = cache.join(format!(
        "{:016x}",
        fnv(&[real.to_string_lossy().as_bytes()])
    ));
    let key = fnv(&[
        &meta.len().to_le_bytes(),
        &mtime_nanos(&meta).to_le_bytes(),
        &entry.local.to_le_bytes(),
        &entry.size.to_le_bytes(),
        &entry.crc.to_le_bytes(),
    ]);
    Some(Slot {
        bin: home.join(format!("{key:016x}.bin")),
        ok: home.join(format!("{key:016x}.ok")),
        size: entry.size,
        crc: entry.crc,
    })
}

impl Slot {
    fn stamp(&self, meta: &std::fs::Metadata) -> String {
        format!("{} {:08x} {}", meta.len(), self.crc, mtime_nanos(meta))
    }

    /// Whether the copy is there and untouched since it was verified.
    pub(super) fn is_valid(&self) -> bool {
        let Ok(meta) = std::fs::metadata(&self.bin) else {
            return false;
        };
        meta.len() == self.size
            && std::fs::read_to_string(&self.ok).is_ok_and(|ok| ok == self.stamp(&meta))
    }
}

/// How an unpack reports and is stopped.
#[derive(Debug, Clone, Copy)]
pub struct Watch<'a> {
    /// Unpacked bytes written so far, across every entry of the set.
    pub done: &'a AtomicU64,
    /// Set to stop at the next block.
    pub cancel: &'a AtomicBool,
}

fn write_error(error: &std::io::Error, dir: &Path, needed: u64) -> UnpackError {
    match error.kind() {
        std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded => {
            UnpackError::NoSpace {
                dir: dir.to_path_buf(),
                needed,
            }
        }
        _ => UnpackError::Io(format!("{}: {error}", dir.display())),
    }
}

/// Inflates `reader` into `writer`, checking the size and CRC32 the ZIP states.
pub(super) fn inflate_into(
    reader: impl std::io::Read,
    writer: &mut impl std::io::Write,
    entry: &ZipEntry,
    dir: &Path,
    watch: Watch<'_>,
) -> Result<(), UnpackError> {
    use std::io::Read;
    let mut inflater = flate2::read::DeflateDecoder::new(reader);
    let mut crc = flate2::Crc::new();
    let mut block = vec![0u8; 1 << 20];
    let mut total = 0u64;
    loop {
        if watch.cancel.load(Ordering::Relaxed) {
            return Err(UnpackError::Cancelled);
        }
        let n = inflater
            .read(&mut block)
            .map_err(|e| UnpackError::Damaged(format!("{}: inflate failed: {e}", entry.name)))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > entry.size {
            break;
        }
        crc.update(&block[..n]);
        writer
            .write_all(&block[..n])
            .map_err(|e| write_error(&e, dir, entry.size - total + n as u64))?;
        watch.done.fetch_add(n as u64, Ordering::Relaxed);
    }
    writer.flush().map_err(|e| write_error(&e, dir, 0))?;
    if total != entry.size || crc.sum() != entry.crc {
        return Err(UnpackError::Damaged(format!(
            "{} inflated to {total} bytes with CRC {:08x}, the ZIP says {} and {:08x}",
            entry.name,
            crc.sum(),
            entry.size,
            entry.crc
        )));
    }
    Ok(())
}

/// Unpacks one entry of `member` unless a valid copy is already there.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn unpack_entry(
    member: &mut Member,
    entry: &ZipEntry,
    cache: &Path,
    watch: Watch<'_>,
) -> Result<(), UnpackError> {
    use std::io::{Read, Seek, SeekFrom};
    let slot = slot(cache, &member.path, entry)
        .ok_or_else(|| UnpackError::Io(format!("{} cannot be read", member.path.display())))?;
    if slot.is_valid() {
        watch.done.fetch_add(entry.size, Ordering::Relaxed);
        return Ok(());
    }
    let start = member
        .data_start(entry)
        .map_err(|e| UnpackError::Damaged(e.to_string()))?;
    let home = slot.bin.parent().unwrap_or(cache);
    std::fs::create_dir_all(home).map_err(|e| write_error(&e, home, entry.size))?;
    let _ = std::fs::remove_file(&slot.ok);
    let mut source =
        std::fs::File::open(&member.path).map_err(|e| UnpackError::Io(e.to_string()))?;
    source
        .seek(SeekFrom::Start(start))
        .map_err(|e| UnpackError::Io(e.to_string()))?;
    let part = slot
        .bin
        .with_extension(format!("part-{}", std::process::id()));
    let written = std::fs::File::create(&part)
        .map_err(|e| write_error(&e, home, entry.size))
        .and_then(|file| {
            let mut out = std::io::BufWriter::new(file);
            inflate_into(
                std::io::BufReader::new(source.take(entry.packed)),
                &mut out,
                entry,
                home,
                watch,
            )?;
            out.into_inner()
                .map_err(|e| write_error(e.error(), home, 0))?
                .sync_all()
                .map_err(|e| write_error(&e, home, 0))
        })
        .and_then(|()| {
            std::fs::rename(&part, &slot.bin).map_err(|e| write_error(&e, home, entry.size))
        });
    if let Err(error) = written {
        let _ = std::fs::remove_file(&part);
        return Err(error);
    }
    let meta = std::fs::metadata(&slot.bin).map_err(|e| UnpackError::Io(e.to_string()))?;
    oag_io::write(&slot.ok, slot.stamp(&meta)).map_err(|e| write_error(&e, home, 0))?;
    Ok(())
}

#[cfg(target_arch = "wasm32")]
pub(super) fn unpack_entry(
    _member: &mut Member,
    entry: &ZipEntry,
    _cache: &Path,
    _watch: Watch<'_>,
) -> Result<(), UnpackError> {
    Err(UnpackError::Io(format!(
        "{} cannot be unpacked in a browser: re-pack the .vpk stored",
        entry.name
    )))
}

/// Removes what a `.vpk` left unpacked from an earlier version of itself.
pub(super) fn forget_stale(keep: &[Slot]) {
    let Some(home) = keep.first().and_then(|s| s.bin.parent()) else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(home) else {
        return;
    };
    for path in entries.flatten().map(|e| e.path()) {
        if !keep.iter().any(|s| s.bin == path || s.ok == path) {
            let _ = std::fs::remove_file(path);
        }
    }
}
