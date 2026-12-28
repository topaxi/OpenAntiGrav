//! Where a ghost is kept: one replay file per records row, beside
//! `records.toml`.
//!
//! `<config dir>/oag/ghosts/<title>/<mode>/<class>/<track>.oagr`, each part
//! the [`oag_records::Key`] spells, made safe for a file name. The file is an
//! [`oag_replay::Replay`] whose [`Replay::ghost`] is the lap drawn; its header
//! repeats the key verbatim, and a file whose header names another key is
//! ignored rather than raced. See ADR-0055 for the format, and
//! `docs/architecture/persistence.md` for the directory this shares.
//!
//! # What a bad file does
//!
//! `records.toml`'s rule, for the same reason: **never fails a race and never
//! panics.** A file that will not read, will not parse, fails its checksum or
//! names another key is logged and treated as no ghost at all. Unlike
//! `records.toml` it is not moved aside - the next best lap overwrites it,
//! which is the only repair a ghost needs.
//!
//! # Only a quicker lap replaces one
//!
//! [`save`] reads the stored file first and writes only when the new lap is
//! strictly quicker, so a slower run on a machine that has a ghost from an
//! earlier session never replaces it. The write goes to a temporary name and
//! is renamed over the old file, so a crash mid-write leaves the old ghost
//! rather than half of a new one.

use crate::save_report::{self, Retry};
use oag_ui::save_notice::Source;
use std::path::{Path, PathBuf};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Mutex;

use anyhow::{Context, Result};
use log::{debug, error, info, warn};
use oag_replay::{Header, Replay};

use oag_records::Key;

/// The extension a ghost file carries.
pub const EXTENSION: &str = "oagr";

/// The directory every ghost lives under: `<config dir>/oag/ghosts`.
#[must_use]
pub fn dir() -> Option<PathBuf> {
    crate::profile::config_dir().map(|dir| dir.join("oag").join("ghosts"))
}

/// Where `key`'s ghost lives under `root`.
#[must_use]
pub fn path_in(root: &Path, key: &Key) -> PathBuf {
    root.join(segment(&key.title))
        .join(segment(&key.mode))
        .join(segment(&key.class))
        .join(format!("{}.{EXTENSION}", segment(&key.track)))
}

/// A key part as one file-name segment: ASCII letters, digits, `.`, `-` and
/// `_` kept, anything else - a backslash in a disc path, a space in a title -
/// replaced with `_`.
fn segment(part: &str) -> String {
    let safe: String = part
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if safe.is_empty() || safe.chars().all(|c| c == '.') {
        "_".to_string()
    } else {
        safe
    }
}

/// A replay header for a race filed under `key`, flown as `team` from `seed`.
///
/// The key's four parts are copied verbatim, so [`load_from`] can compare
/// them; `build` is this binary's commit, which is informational only - see
/// [`Header::build`].
#[must_use]
pub fn header(key: &Key, team: &str, seed: u64) -> Header {
    let mut header = Header::new(&key.title, &key.track, &key.mode, &key.class, team, seed);
    header.build = oag_net::GIT_HASH.to_string();
    header
}

/// Whether `header` is the ghost for `key`.
fn matches(header: &Header, key: &Key) -> bool {
    header.title == key.title
        && header.track == key.track
        && header.mode == key.mode
        && header.class == key.class
}

/// The ghost stored at `path` for `key`, or `None` - logged - when there is
/// none worth racing.
#[must_use]
pub fn load_from(path: &Path, key: &Key) -> Option<Replay> {
    oag_thread::frame::note_read("file read", format_args!("{}", path.display()));
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => {
            warn!("could not read ghost {}: {e:#}", path.display());
            return None;
        }
    };
    let replay = match Replay::read(&bytes) {
        Ok(read) => {
            if !read.schema_header {
                // Written before the header existed; nobody edits a machine-written chunk, so
                // this is not worth a warning. The next write adds the line.
                debug!(
                    "ghost {} has no toml-schema header (an older file); loaded as it is",
                    path.display()
                );
            }
            read.replay
        }
        Err(e) => {
            warn!("ignoring ghost {}: {e}", path.display());
            return None;
        }
    };
    if !matches(&replay.header, key) {
        warn!(
            "ignoring ghost {}: it is for {}/{}/{}/{}, not this race",
            path.display(),
            replay.header.title,
            replay.header.track,
            replay.header.mode,
            replay.header.class
        );
        return None;
    }
    if replay.ghost.is_none() {
        warn!("ignoring ghost {}: it carries no lap", path.display());
        return None;
    }
    Some(replay)
}

/// [`load_from`] under [`dir`].
#[must_use]
pub fn load(key: &Key) -> Option<Replay> {
    load_from(&path_in(&dir()?, key), key)
}

/// [`load_from`] when `auto_load` is on, `None` without reading the file when it is off:
/// Pulse's `Auto Load Ghost`. The run is still recorded and a quicker lap still saved;
/// only the stored lap is not raced.
#[must_use]
pub fn auto_load_from(path: &Path, key: &Key, auto_load: bool) -> Option<Replay> {
    if auto_load {
        load_from(path, key)
    } else {
        None
    }
}

/// [`auto_load_from`] under [`dir`].
#[must_use]
pub fn auto_load(key: &Key, auto_load: bool) -> Option<Replay> {
    auto_load_from(&path_in(&dir()?, key), key, auto_load)
}

/// Writes `replay` as `key`'s ghost at `path` when its lap is quicker than
/// the one stored there. Returns whether it wrote.
///
/// # Errors
///
/// A directory that cannot be created or a file that cannot be written. The
/// caller logs it and carries on, as it does for `records.toml`.
pub fn save_to(path: &Path, key: &Key, replay: &Replay) -> Result<bool> {
    let Some(lap) = replay.ghost.as_ref() else {
        return Ok(false);
    };
    if let Some(stored) = load_from(path, key)
        && !lap.beats(stored.ghost.as_ref())
    {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    crate::profile::write_bytes(path, replay.to_bytes())
        .with_context(|| format!("writing {}", path.display()))?;
    Ok(true)
}

/// [`save_to`] under [`dir`]; `Ok(false)` on a platform with no config
/// directory.
///
/// # Errors
///
/// As [`save_to`].
pub fn save(key: &Key, replay: &Replay) -> Result<bool> {
    let Some(root) = dir() else {
        return Ok(false);
    };
    save_to(&path_in(&root, key), key, replay)
}

/// The writer [`save_in_background`] last started; each one joins the one before it, so
/// joining the last joins them all.
#[cfg(not(target_arch = "wasm32"))]
static WRITER: Mutex<Option<oag_thread::Task<()>>> = Mutex::new(None);

/// One writer reads the stored ghost and replaces it at a time.
#[cfg(not(target_arch = "wasm32"))]
static WRITING: Mutex<()> = Mutex::new(());

/// [`save`] off the frame thread: the write ends in an fsync, and the tick that beats a ghost
/// is the finishing tick of a Time Trial. The process calls [`finish_background_saves`] before
/// it exits, and a race calls it before it reads its ghost.
pub fn save_in_background(key: &Key, replay: Replay) {
    if let Some(root) = dir() {
        save_in_background_to(path_in(&root, key), key.clone(), replay);
    }
}

/// [`save_in_background`] to `path`.
pub(crate) fn save_in_background_to(path: PathBuf, key: Key, replay: Replay) {
    let write = move || {
        let saved =
            save_report::testing::check(Source::Ghost).and_then(|()| save_to(&path, &key, &replay));
        match saved {
            Ok(true) => info!(
                "saved a new ghost: a lap of {} ticks",
                replay.ghost.as_ref().map_or(0, |lap| lap.lap_ticks)
            ),
            Ok(false) => {}
            Err(e) => {
                error!("could not save the ghost: {e:#}");
                save_report::failed(Retry::Ghost {
                    path,
                    key,
                    replay: Box::new(replay),
                });
            }
        }
    };
    // The browser keeps the file in `localStorage`, which a Web Worker cannot reach.
    #[cfg(target_arch = "wasm32")]
    write();
    #[cfg(not(target_arch = "wasm32"))]
    {
        let Ok(mut writer) = WRITER.lock() else {
            return;
        };
        let before = writer.take();
        let pending = save_report::pending(Source::Ghost);
        *writer = Some(oag_thread::Task::spawn("ghost-save", move || {
            let _pending = pending;
            if let Some(mut before) = before {
                let _joined = before.join();
            }
            if let Ok(_writing) = WRITING.lock() {
                write();
            }
        }));
    }
}

/// Waits for the ghosts [`save_in_background`] was given to reach the disk.
pub fn finish_background_saves() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let task = WRITER.lock().ok().and_then(|mut writer| writer.take());
        if let Some(mut task) = task {
            let _joined = task.join();
        }
    }
}

#[cfg(test)]
mod tests;
