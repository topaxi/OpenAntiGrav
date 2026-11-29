//! A movie's own bytes written as a file under the movie directory: what a
//! container-hosted audio track is decoded from, and what the `ffmpeg`
//! executable reads where it decodes the pictures ([`super::child`]).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// Runs `write` against a temporary file beside `output` and renames it into
/// place when `write` succeeds, so a reader (or a second writer of the same
/// key) sees a complete file or none. The temporary is removed on failure.
pub(super) fn write_atomically(
    output: &Path,
    write: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut name = output.file_name().unwrap_or_default().to_os_string();
    name.push(format!(
        ".{}-{}.part",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let part = output.with_file_name(name);
    let result = write(&part).and_then(|()| {
        std::fs::rename(&part, output)
            .with_context(|| format!("moving {} into place", part.display()))
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result
}

/// Writes `blob` under `cache_dir` as `{key}.{ext}`, unless a file already
/// there is already the right length: what the executable reads a movie from,
/// and what a container-hosted audio track is decoded from.
pub(super) fn ensure_source(
    cache_dir: &Path,
    key: &str,
    ext: &str,
    blob: &[u8],
) -> Result<PathBuf> {
    std::fs::create_dir_all(cache_dir)
        .with_context(|| format!("creating {}", cache_dir.display()))?;
    let path = cache_dir.join(format!("{key}.{ext}"));
    let already_written = std::fs::metadata(&path).is_ok_and(|m| m.len() == blob.len() as u64);
    if !already_written {
        write_atomically(&path, |part| {
            std::fs::write(part, blob).with_context(|| format!("writing {}", part.display()))
        })?;
    }
    Ok(path)
}
