//! A bound on a log file's size inside a running process, shared by every
//! process that appends to it (`docs/architecture/logging.md`, "A server's
//! files are bounded").
//!
//! `x.log` is renamed to `x.log.1` when it reaches the limit, `.1` to `.2` and
//! so on up to [`Rotation::keep`], so one name never holds more than
//! `max_bytes * (keep + 1)` and no directory is ever scanned or emptied.
//!
//! Every failure is swallowed: a full disk, a read-only directory or a lock
//! another process holds must cost log lines at most, never the process.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The bound on one log file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rotation {
    /// The size at which the file is moved aside.
    pub max_bytes: u64,
    /// How many moved files are kept beside it.
    pub keep: u32,
}

/// What a server's files are held to: 32 MiB a name, so a lobby and its race
/// processes stay under 64 MiB. Chosen: weeks of a healthy lobby's lines, and
/// small beside any disk that holds the game image.
pub const SERVER: Rotation = Rotation {
    max_bytes: 8 << 20,
    keep: 3,
};

/// How often a writer looks at the path again: a sibling, `logrotate` or a
/// prune may have renamed the file it holds.
const RECHECK: Duration = Duration::from_secs(1);

fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(suffix);
    PathBuf::from(name)
}

pub(crate) fn open_append(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().create(true).append(true).open(path)
}

/// Runs `act` while this process alone may rename or rewrite `path`; does
/// nothing when another one is at it. A lock file that cannot be made (no
/// inode left) does not stop `act`: the size bound matters more.
pub(crate) fn locked(path: &Path, act: impl FnOnce()) {
    let lock = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(beside(path, "lock"));
    match lock.as_ref().map(File::try_lock) {
        Ok(Err(TryLockError::WouldBlock)) => {}
        _ => act(),
    }
}

/// Whether `path` is a regular file at or past the limit. A terminal, a pipe or
/// `/dev/null` named as the log file is never renamed.
fn over(path: &Path, rotation: Rotation) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() >= rotation.max_bytes)
}

/// Moves `path` aside if it is (still, under the lock) over the limit. When it
/// cannot be renamed it is emptied, so the limit holds either way.
pub(crate) fn rotate_if_over(path: &Path, rotation: Rotation) {
    if !over(path, rotation) {
        return;
    }
    locked(path, || {
        if !over(path, rotation) {
            return;
        }
        for n in (1..rotation.keep).rev() {
            let _ = fs::rename(
                beside(path, &n.to_string()),
                beside(path, &(n + 1).to_string()),
            );
        }
        if rotation.keep == 0 || fs::rename(path, beside(path, "1")).is_err() {
            let _ = OpenOptions::new().write(true).truncate(true).open(path);
        }
    });
}

/// The writer thread's file.
pub(crate) struct Appender {
    path: PathBuf,
    file: File,
    rotation: Option<Rotation>,
    unchecked: u64,
    checked: Instant,
}

impl Appender {
    pub(crate) fn new(path: &Path, file: File, rotation: Option<Rotation>) -> Self {
        Self {
            path: path.to_path_buf(),
            file,
            rotation,
            unchecked: 0,
            checked: Instant::now(),
        }
    }

    /// One `write_all` on an `O_APPEND` handle, so processes sharing the file
    /// interleave whole lines.
    pub(crate) fn write(&mut self, line: &str) {
        if let Some(rotation) = self.rotation {
            self.maintain(rotation, line.len() as u64);
        }
        let _ = self.file.write_all(line.as_bytes());
    }

    pub(crate) fn flush(&mut self) {
        let _ = self.file.flush();
    }

    fn maintain(&mut self, rotation: Rotation, coming: u64) {
        self.unchecked += coming;
        if self.unchecked < rotation.max_bytes / 64 && self.checked.elapsed() < RECHECK {
            return;
        }
        self.unchecked = 0;
        self.checked = Instant::now();
        rotate_if_over(&self.path, rotation);
        if let Ok(file) = open_append(&self.path) {
            self.file = file;
        }
    }
}
