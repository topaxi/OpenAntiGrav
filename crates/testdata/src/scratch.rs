//! Where a test writes: under this build's `target/tmp`, never the OS temp
//! directory, which on Linux is often a `tmpfs` with a per-user quota.
//!
//! [`dir`] is a directory of one test's own, removed when its guard drops,
//! which includes a panic unwinding. [`cache`] is a stable path that outlives
//! the run, for work later runs reuse (a decoded track). A test
//! killed from outside drops nothing; what it leaves stays under `target/` and
//! goes with `cargo clean`.
//!
//! `OAG_KEEP_SCRATCH=1` keeps every [`dir`] so its screenshots and logs can be
//! read afterwards.

use std::ffi::OsStr;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// A scratch directory that is removed when this value drops.
///
/// Bind it to a name for as long as the files are needed: a temporary
/// (`scratch::dir("x").join("a.png")`) is removed at the end of its statement.
#[derive(Debug)]
#[must_use = "the directory is removed as soon as this guard drops"]
pub struct TempDir {
    /// What is removed.
    root: PathBuf,
    /// What the value reads as: `root`, or a [`TempDir::child`] of it.
    path: PathBuf,
}

impl TempDir {
    /// The same guard reading as `name` inside the directory, for a helper that
    /// hands a test one file to use and keeps its directory alive with it.
    /// Nothing is created at `name`.
    pub fn child(mut self, name: impl AsRef<Path>) -> Self {
        self.path.push(name);
        self
    }

    /// The directory's path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Deref for TempDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

// On the reference only: handed to `Command::env` or `fs::write` by value, the
// guard would drop inside that call and take the directory with it.
impl AsRef<Path> for &TempDir {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

impl AsRef<OsStr> for &TempDir {
    fn as_ref(&self) -> &OsStr {
        self.path.as_os_str()
    }
}

impl Drop for TempDir {
    /// Kept, and its path printed, when the holder is unwinding from a failed assertion, so the
    /// pictures a failing test compared are there to look at. A test must hold the guard
    /// across its assertions for that, and not remove the directory itself.
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("scratch kept after the failure: {}", self.root.display());
        } else if std::env::var_os("OAG_KEEP_SCRATCH").is_none() {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }
}

/// A new, empty directory for this call alone, named after `label`.
///
/// # Panics
///
/// If it cannot be created.
pub fn dir(label: &str) -> TempDir {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    at(root().join("scratch").join(format!(
        "{label}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )))
}

/// [`dir`] at a path the caller names, for the work that measurably cannot live
/// under `target/` (say why at the call). Whatever is there goes first, so a
/// killed run's leftovers are not added to.
///
/// # Panics
///
/// If it cannot be created.
pub fn at(path: PathBuf) -> TempDir {
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("a scratch directory");
    TempDir {
        root: path.clone(),
        path,
    }
}

/// The directory `name` that every run of this checkout shares and none removes.
///
/// Only for work worth reusing, keyed so a second run overwrites rather than
/// adds. Anything else belongs in [`dir`].
///
/// # Panics
///
/// If it cannot be created.
#[must_use]
pub fn cache(name: &str) -> PathBuf {
    let path = root().join("cache").join(name);
    std::fs::create_dir_all(&path).expect("a cache directory under target/tmp");
    path
}

/// `file` under the name `link` without writing its gigabytes: a hard link, or a clone where the
/// two lie in different subvolumes of one drive, which no hard link crosses.
///
/// # Panics
///
/// When neither works: a test that went on without the file would pass having tested nothing.
pub fn share(file: &Path, link: &Path) {
    if std::fs::hard_link(file, link).is_ok() {
        return;
    }
    let cloned = std::process::Command::new("cp")
        .arg("--reflink=always")
        .args([file, link])
        .status();
    assert!(
        cloned.is_ok_and(|status| status.success()),
        "no hard link and no clone of {} at {}: scratch belongs on the images' drive",
        file.display(),
        link.display()
    );
}

/// `<target>/tmp` of the build that made the running test binary, the same
/// directory Cargo hands integration tests as `CARGO_TARGET_TMPDIR`.
///
/// Found at run time because unit tests are given no such variable: Cargo marks
/// a target directory's root with `CACHEDIR.TAG`.
#[must_use]
pub fn root() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| {
            exe.ancestors()
                .find(|dir| dir.join("CACHEDIR.TAG").is_file())
                .map(Path::to_path_buf)
        })
        .unwrap_or_else(|| crate::repo_root().join("target"))
        .join("tmp")
}

#[cfg(test)]
mod tests {
    use super::{cache, dir, root};

    #[test]
    fn the_root_is_inside_the_target_directory_and_not_the_os_temp_directory() {
        let root = root();
        let target = root.parent().expect("target/tmp has a parent");
        assert!(target.join("CACHEDIR.TAG").is_file(), "{}", root.display());
    }

    #[test]
    fn a_directory_and_its_files_are_removed_when_the_guard_drops() {
        let scratch = dir("drop");
        let path = scratch.path().to_path_buf();
        std::fs::write(scratch.join("file"), b"x").expect("write");
        assert!(path.starts_with(root()));
        drop(scratch);
        assert!(!path.exists(), "{} survived", path.display());
    }

    #[test]
    fn a_child_keeps_its_directory_alive_and_takes_it_along() {
        let file = dir("child").child("file");
        let parent = file.parent().expect("a parent").to_path_buf();
        std::fs::write(&file, b"x").expect("the directory is there");
        drop(file);
        assert!(!parent.exists(), "{} survived", parent.display());
    }

    #[test]
    fn a_failing_test_keeps_what_it_wrote() {
        let mut left = None;
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let scratch = dir("panic");
            std::fs::write(scratch.join("picture.png"), b"x").expect("write");
            left = Some(scratch.path().to_path_buf());
            panic!("a failing test");
        }));
        assert!(unwound.is_err());
        let left = left.expect("the directory was made");
        assert!(left.join("picture.png").is_file(), "{}", left.display());
        std::fs::remove_dir_all(&left).expect("the kept directory goes");
    }

    #[test]
    fn two_calls_with_one_label_do_not_share_a_directory() {
        let (first, second) = (dir("same"), dir("same"));
        assert_ne!(first.path(), second.path());
    }

    #[test]
    fn a_cache_has_one_stable_path() {
        let first = cache("testdata-selftest");
        assert!(first.is_dir());
        assert_eq!(first, cache("testdata-selftest"));
    }
}
