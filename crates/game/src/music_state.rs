//! Where the race playlist stood, kept between runs: `music.toml` beside
//! `settings.toml` and `records.toml`.
//!
//! **Chosen, not measured.** The original's race music is not recovered, so this
//! persists this engine's own playlist (a plain cycle of the booted soundtrack,
//! see `oag_sound::RaceMusicState`): which track and how many whole seconds into
//! it, per title. Progress persists on its own, with no save slot, like
//! `records.toml`.
//!
//! A file of its own and not a section of `records.toml`: a periodic save
//! while racing would otherwise rewrite every best lap each time. The write is
//! atomic (temp file, then rename) so a crash mid-save leaves the previous file.
//!
//! A saved place that no longer fits (a track count or length that changed, a
//! disc without a soundtrack) is dropped with a logged reason and the playlist
//! starts where it normally does. Headless captures call none of this, the way
//! they never call `records::save`.

use crate::save_report::{self, Retry};
use oag_ui::save_notice::Source;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use log::{debug, warn};
use oag_sound::{Audio, MusicDiscs, RaceMusicState};
use oag_thread::prepared::Prepared;
use serde::{Deserialize, Serialize};

/// The schema kind this file is written as (`schemas/v1/music-state.tosd`).
pub const KIND: &str = "music-state";

/// How often a race saves its place while it plays, in seconds. **Chosen, not
/// measured**: short enough that a crash costs under a quarter of a minute of
/// music, long enough that a write (a few hundred bytes) is never frequent.
pub const SAVE_EVERY_SECONDS: u32 = 10;

#[derive(Debug, Default, Serialize, Deserialize)]
struct File {
    #[serde(rename = "toml-schema", skip_serializing_if = "Option::is_none")]
    schema: Option<oag_schema::Header>,
    #[serde(default)]
    playlist: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Entry {
    title: String,
    index: usize,
    second: u32,
    tracks: usize,
    track_seconds: f64,
}

/// `music.toml` in the config directory, or [`None`] with no config directory.
#[must_use]
pub fn path() -> Option<PathBuf> {
    crate::profile::config_dir().map(|dir| dir.join("oag").join("music.toml"))
}

fn read(path: &Path) -> File {
    let text = match crate::profile::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return File::default(),
        Err(e) => {
            warn!(
                "could not read {}: {e:#}; no saved music place",
                path.display()
            );
            return File::default();
        }
    };
    let parsed = toml::from_str::<File>(&text)
        .map_err(anyhow::Error::from)
        .and_then(|file| {
            oag_schema::check(file.schema.as_ref(), KIND, 1)?;
            Ok(file)
        });
    parsed.unwrap_or_else(|e| {
        warn!(
            "{} is unusable ({e:#}); no saved music place",
            path.display()
        );
        File::default()
    })
}

/// The place saved for `title` in the file at `path`.
#[must_use]
pub fn load_from(path: &Path, title: &str) -> Option<RaceMusicState> {
    entry_of(read(path), title)
}

fn entry_of(file: File, title: &str) -> Option<RaceMusicState> {
    file.playlist
        .into_iter()
        .find(|entry| entry.title == title)
        .map(|entry| RaceMusicState {
            index: entry.index,
            second: entry.second,
            tracks: entry.tracks,
            track_seconds: entry.track_seconds,
        })
}

/// Writes `state` as `title`'s place in the file at `path`, keeping every other
/// title's, atomically (`profile::write`).
///
/// # Errors
/// A directory or file that cannot be written.
pub fn store_to(path: &Path, title: &str, state: &RaceMusicState) -> Result<()> {
    let mut file = read(path);
    file.playlist.retain(|entry| entry.title != title);
    file.playlist.push(Entry {
        title: title.to_owned(),
        index: state.index,
        second: state.second,
        tracks: state.tracks,
        track_seconds: state.track_seconds,
    });
    file.playlist.sort_by(|a, b| a.title.cmp(&b.title));
    file.schema = None;
    let text = format!(
        "# OpenAntiGrav race music place: which soundtrack track a race was on and how far\n\
         # into it, per title. This project's own file, rewritten as you race.\n\
         {}\n\n{}",
        oag_schema::inline(KIND, 1),
        toml::to_string_pretty(&file).context("serialising the music place")?
    );
    if let Some(parent) = path.parent() {
        crate::profile::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    crate::profile::write(path, text).with_context(|| format!("writing {}", path.display()))
}

/// Before a run's first race: puts the saved place for `title` back into `audio`
/// so the race resumes there. Logs what it did, or why it fell back.
pub fn resume(audio: &mut Audio, discs: &MusicDiscs, title: &str) {
    let Some(path) = path() else { return };
    resume_from(&path, audio, discs, title);
}

/// [`resume`] against an explicit file.
pub fn resume_from(path: &Path, audio: &mut Audio, discs: &MusicDiscs, title: &str) {
    if let Some(saved) = load_from(path, title) {
        restore(audio, discs, &saved);
    }
}

/// Puts `saved` back into `audio`, logging what it did or why not.
fn restore(audio: &mut Audio, discs: &MusicDiscs, saved: &RaceMusicState) {
    match audio.restore_race_music(discs, saved) {
        // Checked by the race's music fetch, which logs the outcome.
        Ok(oag_sound::Restored::WhenListed) => debug!(
            "audio: race music saved at track {} and {} s, checked when the race starts",
            saved.index, saved.second
        ),
        Ok(oag_sound::Restored::Now) => debug!(
            "audio: race music resumes at track {} and {} s, as saved",
            saved.index, saved.second
        ),
        Err(why) => warn!(
            "audio: not resuming the saved race music ({why}); the playlist starts at its normal place"
        ),
    }
}

/// The write [`write_in_background`] started last: each joins the one before it, so writes land
/// in the order asked.
static WRITER: std::sync::Mutex<Option<oag_thread::Task<()>>> = std::sync::Mutex::new(None);

/// [`store_to`] on a thread of its own: the frame that saves never waits on the disk.
pub(crate) fn write_in_background(path: PathBuf, title: String, state: RaceMusicState) {
    let mut writer = WRITER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let earlier = writer.take();
    let pending = save_report::pending(Source::Music);
    *writer = Some(oag_thread::Task::spawn("music-save", move || {
        let _pending = pending;
        if let Some(mut earlier) = earlier {
            let _joined = earlier.join();
        }
        let stored = save_report::testing::check(Source::Music)
            .and_then(|()| store_to(&path, &title, &state));
        match stored {
            Ok(()) => save_report::succeeded(Source::Music),
            Err(e) => {
                warn!("could not save the race music place: {e:#}");
                save_report::failed(Retry::Music { path, title, state });
            }
        }
    }));
}

/// Waits for the writes [`Run::save`] started; the process calls it before it exits.
pub fn finish_background_saves() {
    let task = WRITER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    if let Some(mut task) = task {
        let _joined = task.join();
    }
}

/// What a session remembers of its last write, so an unchanged place is not
/// written again.
#[derive(Debug, Default)]
pub struct Saver {
    last: Option<RaceMusicState>,
}

impl Saver {
    /// Writes `audio`'s place for `title` when it moved since the last write.
    /// A failed write is logged and carried on from, like `records::save`.
    pub fn save(&mut self, audio: &Audio, title: &str) {
        let Some(path) = path() else { return };
        self.save_to(&path, audio, title);
    }

    /// [`Self::save`] against an explicit file.
    pub fn save_to(&mut self, path: &Path, audio: &Audio, title: &str) {
        let Some(state) = audio.race_music_state() else {
            return;
        };
        if self.last == Some(state) {
            return;
        }
        match store_to(path, title, &state) {
            Ok(()) => self.last = Some(state),
            Err(e) => warn!("could not save the race music place: {e:#}"),
        }
    }
}

/// One run's bookkeeping for the saved place: restored once, written when it
/// moved, and every [`SAVE_EVERY_SECONDS`] seconds of racing ticks. The windowed
/// game holds one (`Session`), the menu route and the `--race` route alike, so
/// both go through this and nothing else.
#[derive(Debug, Default)]
pub struct Run {
    restored: bool,
    saver: Saver,
    ticks: u32,
    file: Option<PathBuf>,
    /// The file as [`Run::preload`] is reading it.
    reading: Option<Prepared<File>>,
}

impl Run {
    /// A run that reads and writes `file` instead of [`path`].
    #[must_use]
    pub fn at(file: PathBuf) -> Self {
        Self {
            file: Some(file),
            ..Self::default()
        }
    }

    /// A run that starts reading its file on a worker now, so [`Self::resume`] does not.
    #[must_use]
    pub fn preload() -> Self {
        let mut run = Self::default();
        run.reading = run
            .file()
            .map(|file| Prepared::spawn("music-load", move || read(&file)));
        run
    }

    fn file(&self) -> Option<PathBuf> {
        self.file.clone().or_else(path)
    }

    /// Once per run, before the race reserves its track; later calls do nothing.
    pub fn resume(&mut self, audio: &mut Audio, discs: &MusicDiscs, title: &str) {
        if std::mem::replace(&mut self.restored, true) {
            return;
        }
        let Some(file) = self.file() else {
            return;
        };
        let saved = match self.reading.take().and_then(|mut read| read.take()) {
            Some(read) => entry_of(read, title),
            None => load_from(&file, title),
        };
        if let Some(saved) = saved {
            restore(audio, discs, &saved);
        }
    }

    /// Writes the place now if it moved. Cheap when it did not.
    pub fn save(&mut self, audio: &Audio, title: &str) {
        self.ticks = 0;
        let (Some(file), Some(state)) = (self.file(), audio.race_music_state()) else {
            return;
        };
        if self.saver.last != Some(state) {
            self.saver.last = Some(state);
            write_in_background(file, title.to_owned(), state);
        }
    }

    /// One fixed tick of a race: saves every [`SAVE_EVERY_SECONDS`] seconds.
    pub fn racing_tick(&mut self, audio: &Audio, title: &str) {
        self.ticks += 1;
        if self.ticks >= SAVE_EVERY_SECONDS * 60 {
            self.save(audio, title);
        }
    }
}

#[cfg(test)]
mod tests;
