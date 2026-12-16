//! Adding a game file to the games folder (`docs/overview/installing.md`, "Adding a game").
//!
//! [`plan`] says what an add costs before anything is written; [`add`] does it. The order inside
//! [`add`] is the rule: every file is staged under [`STAGING`] in the target folder, the caller's
//! `accept` looks at the staged files, they are renamed into place, and only then is an original
//! removed, and only for [`Mode::Move`]. Nothing in the target folder is ever a half-written game,
//! because the folder's own listing never sees the staging folder's files.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// The folder inside the target where files are written until they are whole and recognised. A
/// folder, not a name: the search path lists files, never the folders under it.
pub const STAGING: &str = ".oag-adding";

/// Removes what an add that never finished left in `target`: the staging folder, with whatever
/// half-written files it holds. For the start of the app, after a kill or a crash mid-copy; a
/// running add cleans its own. Never touches a file of the games folder itself.
pub fn clean_leftovers(target: &Path) {
    let _ = std::fs::remove_dir_all(target.join(STAGING));
}

const CHUNK: usize = 4 << 20;

/// A file to add. A path on a file system is [`FileSource`]; a platform whose files are not
/// paths (a document picker) supplies its own reader, and cannot be moved by rename.
pub trait Source: Send + Sync {
    /// The file's name as the player knows it.
    fn name(&self) -> String;
    /// Its size in bytes.
    fn len(&self) -> u64;
    /// Whether it has no bytes.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// A reader over the whole file.
    ///
    /// # Errors
    /// The file cannot be opened.
    fn open(&self) -> io::Result<Box<dyn Read + Send>>;
    /// The file's own path, when it is one on a file system: only such a file can be renamed.
    fn path(&self) -> Option<&Path> {
        None
    }
}

/// A file on a file system.
#[derive(Debug, Clone)]
pub struct FileSource {
    path: PathBuf,
    len: u64,
}

impl FileSource {
    /// # Errors
    /// The path is not a readable file.
    pub fn new(path: impl Into<PathBuf>) -> io::Result<Self> {
        let path = path.into();
        let meta = std::fs::metadata(&path)?;
        if !meta.is_file() {
            return Err(io::Error::other("not a file"));
        }
        Ok(Self {
            path,
            len: meta.len(),
        })
    }
}

impl Source for FileSource {
    fn name(&self) -> String {
        self.path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    }
    fn len(&self) -> u64 {
        self.len
    }
    fn open(&self) -> io::Result<Box<dyn Read + Send>> {
        Ok(Box::new(std::fs::File::open(&self.path)?))
    }
    fn path(&self) -> Option<&Path> {
        Some(&self.path)
    }
}

/// A file that is a stream: a name, a length the provider reported, and a way to open it. A
/// document picker's file is this (no path, so never renamed or moved).
#[allow(missing_debug_implementations)]
pub struct StreamSource {
    name: String,
    len: u64,
    open: Box<dyn Fn() -> io::Result<Box<dyn Read + Send>> + Send + Sync>,
}

impl StreamSource {
    /// A source called `name` of `len` bytes, read by whatever `open` returns each time.
    pub fn new(
        name: impl Into<String>,
        len: u64,
        open: impl Fn() -> io::Result<Box<dyn Read + Send>> + Send + Sync + 'static,
    ) -> Self {
        Self {
            name: name.into(),
            len,
            open: Box::new(open),
        }
    }
}

impl Source for StreamSource {
    fn name(&self) -> String {
        self.name.clone()
    }
    fn len(&self) -> u64 {
        self.len
    }
    fn open(&self) -> io::Result<Box<dyn Read + Send>> {
        (self.open)()
    }
}

/// What the player chooses between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The original stays where it is.
    Copy,
    /// The original is removed once the new file is whole and recognised.
    Move,
}

/// What an add costs, before anything is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The names the files will have in the games folder.
    pub names: Vec<String>,
    /// Bytes in all.
    pub total: u64,
    /// Free bytes at the target, `None` when the system would not say.
    pub free: Option<u64>,
    /// Every file can be renamed into the target: a move on this volume writes nothing.
    pub same_volume: bool,
}

impl Plan {
    /// Bytes this mode writes.
    #[must_use]
    pub fn needed(&self, mode: Mode) -> u64 {
        match mode {
            Mode::Move if self.same_volume => 0,
            _ => self.total,
        }
    }

    /// Whether the room is there. An answer the system would not give counts as room: the
    /// copy itself then says if the disk fills.
    #[must_use]
    pub fn fits(&self, mode: Mode) -> bool {
        self.free.is_none_or(|free| free >= self.needed(mode))
    }
}

/// The name `name` has in the games folder: a file manager's `game.vpk.zip` is `game.vpk`, and a
/// name another app reported never leads out of the folder.
#[must_use]
pub fn stored_name(name: &str) -> String {
    let name = &name.replace(['/', '\\', '\0'], "-");
    if matches!(name.as_str(), "" | "." | "..") {
        return "game".to_string();
    }
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".vpk.zip") {
        return name[..name.len() - ".zip".len()].to_string();
    }
    name.to_string()
}

/// The cost of adding `sources` to `target`, which need not exist yet.
#[must_use]
pub fn plan(sources: &[&dyn Source], target: &Path) -> Plan {
    let probe = existing_ancestor(target);
    Plan {
        names: sources.iter().map(|s| stored_name(&s.name())).collect(),
        total: sources.iter().map(|s| s.len()).sum(),
        free: free_space(&probe),
        same_volume: !sources.is_empty()
            && sources.iter().all(|s| {
                s.path()
                    .is_some_and(|p| !is_link(p) && same_volume(p, &probe))
            }),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn free_space(dir: &Path) -> Option<u64> {
    fs4::available_space(dir).ok()
}

#[cfg(target_arch = "wasm32")]
fn free_space(_dir: &Path) -> Option<u64> {
    None
}

/// A symbolic link is not renamed: the link would move and a relative one would point nowhere.
/// Such a file is copied, and the link is what a move removes.
fn is_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

fn existing_ancestor(path: &Path) -> PathBuf {
    path.ancestors()
        .find(|p| p.exists())
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// Whether `file` and `dir` are on one volume, so a rename between them is a rename.
#[must_use]
pub fn same_volume(file: &Path, dir: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (std::fs::metadata(file), std::fs::metadata(dir)) {
            (Ok(a), Ok(b)) => a.dev() == b.dev(),
            _ => false,
        }
    }
    #[cfg(not(unix))]
    {
        use std::path::Component;
        let root = |p: &Path| {
            std::fs::canonicalize(p)
                .ok()
                .and_then(|p| match p.components().next() {
                    Some(Component::Prefix(prefix)) => {
                        Some(prefix.as_os_str().to_ascii_lowercase())
                    }
                    _ => None,
                })
        };
        matches!((root(file), root(dir)), (Some(a), Some(b)) if a == b)
    }
}

/// How far a running add is, and the player's way to stop it. Shared with the thread that draws.
#[derive(Debug, Default)]
pub struct Progress {
    /// Bytes written (or, for a rename, counted as written when it is done).
    pub done: AtomicU64,
    /// Bytes the add will have written when it ends. Raised when a file has to be copied a second
    /// time, onto another drive than the staging folder, so a percentage never passes 100.
    pub total: AtomicU64,
    /// Set to stop at the next chunk.
    pub cancel: AtomicBool,
}

/// How an add ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The files are in the games folder.
    Added {
        /// Where each one is now.
        files: Vec<PathBuf>,
        /// Originals a move could not remove; the game is added all the same.
        left_behind: Vec<PathBuf>,
    },
    /// The player stopped it. Nothing changed.
    Cancelled,
    /// It did not work, in words for the player. Nothing changed.
    Failed(String),
}

/// Adds `sources` to `target`.
///
/// `accept` is shown the staged files (whole, under their final names, in [`STAGING`]) and says
/// `Err(reason)` for a set that is not a game; nothing is placed then. The caller must treat the
/// staged paths as temporary: only [`Outcome::Added`]'s paths are the files.
pub fn add(
    sources: &[&dyn Source],
    target: &Path,
    mode: Mode,
    progress: &Progress,
    accept: &dyn Fn(&[PathBuf]) -> Result<(), String>,
) -> Outcome {
    add_with(
        sources,
        target,
        mode,
        progress,
        &|staged| accept(staged).map(|()| target.to_path_buf()),
        Ways::default(),
    )
}

/// [`add`] for files whose kind is only known once they are whole: they are staged under
/// `staging_in` (a folder on the volume the destinations are on), and `judge` names the folder the
/// set is placed in, or says `Err(reason)` and nothing is placed. The destination is made when it
/// is missing.
pub fn add_into(
    sources: &[&dyn Source],
    staging_in: &Path,
    mode: Mode,
    progress: &Progress,
    judge: &dyn Fn(&[PathBuf]) -> Result<PathBuf, String>,
) -> Outcome {
    add_with(sources, staging_in, mode, progress, judge, Ways::default())
}

/// How an add moves a file, so a test can run what a real second drive does on one file system.
#[derive(Clone, Copy)]
struct Ways {
    /// Whether a same-volume move may be a rename: a test turns it off to run the copying move.
    rename: bool,
    /// The rename itself.
    mv: fn(&Path, &Path) -> io::Result<()>,
}

impl Default for Ways {
    fn default() -> Self {
        Self {
            rename: true,
            mv: |from, to| std::fs::rename(from, to),
        }
    }
}

/// [`add`], with its ways of moving a file given.
fn add_with(
    sources: &[&dyn Source],
    target: &Path,
    mode: Mode,
    progress: &Progress,
    accept: &dyn Fn(&[PathBuf]) -> Result<PathBuf, String>,
    ways: Ways,
) -> Outcome {
    let run = Run {
        staging: target.join(STAGING),
        ways,
        beside: std::cell::RefCell::new(Vec::new()),
    };
    let outcome = run.go(sources, target, mode, progress, accept);
    run.clean();
    outcome
}

struct Run {
    staging: PathBuf,
    ways: Ways,
    /// The staging folders made inside destinations on another drive than [`Run::staging`].
    beside: std::cell::RefCell<Vec<PathBuf>>,
}

/// A file put in its final place.
enum Placed {
    /// Renamed: the file is no longer where it was.
    Moved { to: PathBuf, from: PathBuf },
    /// Copied across drives: the original is still where it was.
    Copied { to: PathBuf, from: PathBuf },
}

impl Placed {
    fn to(&self) -> &Path {
        match self {
            Self::Moved { to, .. } | Self::Copied { to, .. } => to,
        }
    }

    /// Puts back what a later failure leaves half placed: a renamed file returns, a copy goes.
    fn undo(self) {
        match self {
            Self::Moved { to, from } => {
                let _ = std::fs::rename(to, from);
            }
            Self::Copied { to, .. } => {
                let _ = std::fs::remove_file(to);
            }
        }
    }
}

/// Whether a rename failed only because the two places are on different drives.
fn crosses_drives(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::CrossesDevices
}

enum Stop {
    Cancelled,
    Failed(String),
}

impl From<io::Error> for Stop {
    fn from(error: io::Error) -> Self {
        Stop::Failed(error.to_string())
    }
}

impl Run {
    fn go(
        &self,
        sources: &[&dyn Source],
        target: &Path,
        mode: Mode,
        progress: &Progress,
        accept: &dyn Fn(&[PathBuf]) -> Result<PathBuf, String>,
    ) -> Outcome {
        match self.stage_and_place(sources, target, mode, progress, accept) {
            Ok(outcome) => outcome,
            Err(stop) => match stop {
                Stop::Cancelled => Outcome::Cancelled,
                Stop::Failed(why) => Outcome::Failed(why),
            },
        }
    }

    fn stage_and_place(
        &self,
        sources: &[&dyn Source],
        target: &Path,
        mode: Mode,
        progress: &Progress,
        accept: &dyn Fn(&[PathBuf]) -> Result<PathBuf, String>,
    ) -> Result<Outcome, Stop> {
        std::fs::create_dir_all(target)?;
        let plan = plan(sources, target);
        progress.total.store(plan.total, Ordering::Relaxed);
        if mode == Mode::Move && plan.same_volume && self.ways.rename {
            return self.rename_all(sources, &plan, progress, accept);
        }

        // What an earlier run left: partial copies of ours, never an original and never a game.
        let _ = std::fs::remove_dir_all(&self.staging);
        std::fs::create_dir_all(&self.staging)?;
        progress.done.store(0, Ordering::Relaxed);
        let mut staged = Vec::new();
        for (source, name) in sources.iter().zip(&plan.names) {
            let to = self.staging.join(name);
            copy(*source, &to, progress)?;
            staged.push(to);
        }

        let dest = accept(&staged).map_err(|why| {
            // A refusal asked for by the player's cancel is the cancel.
            if progress.cancel.load(Ordering::Relaxed) {
                Stop::Cancelled
            } else {
                Stop::Failed(why)
            }
        })?;
        std::fs::create_dir_all(&dest)?;

        let mut placed: Vec<Placed> = Vec::new();
        for (from, name) in staged.iter().zip(&plan.names) {
            match self.place(from, &dest, name, progress) {
                Ok(done) => placed.push(done),
                Err(stop) => {
                    placed.into_iter().rev().for_each(Placed::undo);
                    return Err(stop);
                }
            }
            // Whole in its place: the staged copy has done its work, and its room is free again.
            let _ = std::fs::remove_file(from);
        }
        // Whole and in place: a moved original goes now, never before.
        let mut left_behind = Vec::new();
        if mode == Mode::Move {
            for path in sources.iter().filter_map(|s| s.path()) {
                if std::fs::remove_file(path).is_err() {
                    left_behind.push(path.to_path_buf());
                }
            }
        }
        Ok(Outcome::Added {
            files: placed.iter().map(|p| p.to().to_path_buf()).collect(),
            left_behind,
        })
    }

    /// `from` in `dest` under `name` (or the first free `name (n)`). A rename when both are on one
    /// drive. When they are not, the file is copied into a staging folder on the destination's own
    /// drive and renamed from there, so it is whole before it has its final name.
    fn place(
        &self,
        from: &Path,
        dest: &Path,
        name: &str,
        progress: &Progress,
    ) -> Result<Placed, Stop> {
        let to = free_name(dest, name);
        match (self.ways.mv)(from, &to) {
            Ok(()) => Ok(Placed::Moved {
                to,
                from: from.to_path_buf(),
            }),
            Err(error) if crosses_drives(&error) => {
                let source = FileSource::new(from)?;
                let beside = dest.join(STAGING);
                if free_space(dest).is_some_and(|free| free < source.len()) {
                    return Err(Stop::Failed("the disk is full".to_string()));
                }
                std::fs::create_dir_all(&beside)?;
                self.beside.borrow_mut().push(beside.clone());
                progress.total.fetch_add(source.len(), Ordering::Relaxed);
                let whole = beside.join(to.file_name().unwrap_or_default());
                copy(&source, &whole, progress)?;
                if let Err(error) = std::fs::rename(&whole, &to) {
                    let _ = std::fs::remove_file(&whole);
                    return Err(error.into());
                }
                Ok(Placed::Copied {
                    to,
                    from: from.to_path_buf(),
                })
            }
            Err(error) => Err(error.into()),
        }
    }

    /// A move on one volume: nothing is written, so nothing is staged. The originals are judged
    /// where they lie (whole, unchanged, an update still beside its game), then renamed to their
    /// final names; a rename that fails puts the ones already moved back. A destination on another
    /// drive than the originals is copied to, and the original goes after every file is placed.
    fn rename_all(
        &self,
        sources: &[&dyn Source],
        plan: &Plan,
        progress: &Progress,
        accept: &dyn Fn(&[PathBuf]) -> Result<PathBuf, String>,
    ) -> Result<Outcome, Stop> {
        let originals: Vec<PathBuf> = sources
            .iter()
            .filter_map(|s| s.path().map(Path::to_path_buf))
            .collect();
        let dest = accept(&originals).map_err(Stop::Failed)?;
        std::fs::create_dir_all(&dest)?;
        let mut placed: Vec<Placed> = Vec::new();
        for (from, name) in originals.iter().zip(&plan.names) {
            match self.place(from, &dest, name, progress) {
                Ok(done) => placed.push(done),
                Err(stop) => {
                    placed.into_iter().rev().for_each(Placed::undo);
                    return Err(stop);
                }
            }
        }
        let mut left_behind = Vec::new();
        for done in &placed {
            if let Placed::Copied { from, .. } = done
                && std::fs::remove_file(from).is_err()
            {
                left_behind.push(from.clone());
            }
        }
        progress
            .done
            .store(progress.total.load(Ordering::Relaxed), Ordering::Relaxed);
        Ok(Outcome::Added {
            files: placed.iter().map(|p| p.to().to_path_buf()).collect(),
            left_behind,
        })
    }

    fn clean(&self) {
        let _ = std::fs::remove_dir_all(&self.staging);
        for beside in self.beside.borrow().iter() {
            let _ = std::fs::remove_dir_all(beside);
        }
    }
}

/// `name` in `dir`, or `name (2)`, `name (3)`... when the folder already has one.
fn free_name(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = name.rsplit_once('.').map_or((name, ""), |(s, e)| (s, e));
    (2..)
        .map(|n| {
            if ext.is_empty() {
                dir.join(format!("{stem} ({n})"))
            } else {
                dir.join(format!("{stem} ({n}).{ext}"))
            }
        })
        .find(|p| !p.exists())
        .unwrap_or(first)
}

fn copy(source: &dyn Source, to: &Path, progress: &Progress) -> Result<(), Stop> {
    let mut input = source.open()?;
    let mut out = std::fs::File::create(to)?;
    let mut buffer = vec![0u8; CHUNK];
    let mut written = 0u64;
    loop {
        if progress.cancel.load(Ordering::Relaxed) {
            return Err(Stop::Cancelled);
        }
        let n = input.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        out.write_all(&buffer[..n]).map_err(no_room)?;
        written += n as u64;
        progress.done.fetch_add(n as u64, Ordering::Relaxed);
    }
    out.sync_all().map_err(no_room)?;
    if written != source.len() {
        return Err(Stop::Failed(format!(
            "{} was cut short ({written} of {} bytes)",
            source.name(),
            source.len()
        )));
    }
    Ok(())
}

fn no_room(error: io::Error) -> Stop {
    if error.kind() == io::ErrorKind::StorageFull || error.raw_os_error() == Some(28) {
        Stop::Failed("the disk is full".to_string())
    } else {
        Stop::Failed(error.to_string())
    }
}

#[cfg(test)]
mod tests;
