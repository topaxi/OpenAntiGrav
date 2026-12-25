//! The desktop's side of the records file: `<config dir>/oag/records.toml`, a
//! sibling of [`crate::settings`]'s `settings.toml` and
//! [`oag_raceplay::pilots`]'s `pilots/*.toml`. What the file holds, how a race
//! is filed into it and how it is parsed are [`oag_records`]'s; this module
//! finds, reads and writes it.
//!
//! # Where a race is captured
//!
//! **Never from inside [`oag_raceplay::Race::tick`].** The simulation does not
//! know persistence exists. The composition root reads [`oag_raceplay::Race`]'s
//! already-public state from outside the tick, at two moments: the tick a
//! race's own finish condition is first true, and whenever a player leaves a
//! race that has not - `escape`, or an unfinished `--race` run quitting
//! outright. That second path is why this cannot be "capture the finish and
//! nothing else": [`oag_race::Mode::laps_target`] is `None` for `SpeedLap` and
//! `Zone`, so [`oag_raceplay::RaceSim::finished`] never turns `true` for either
//! on its own, and leaving a race is the only exit every mode has in common.
//!
//! **What a hard quit (window close, a killed process) still loses**: what was
//! set in Speed Lap or Zone between the last `escape`/finish and the crash.
//! Nothing here runs on a timer, and writing on every personal-best lap would
//! turn a several-times-a-race lap crossing into a filesystem write. A known
//! gap, accepted.
//!
//! # Deliberately not [`crate::settings::Settings`]'s own rule on a bad file
//!
//! `settings.rs` treats a malformed value as an error that reaches the player:
//! a settings file is small enough to read and fix. A records file is the only
//! copy of however many races a player has driven, nobody edits it by hand, and
//! refusing to boot over one bad row would hold an unrelated race hostage to a
//! write the game made itself. So:
//!
//! - **One malformed row does not lose the rest** ([`oag_records::parse`]).
//! - **A file that will not parse as TOML at all is moved aside, never
//!   overwritten in place.** [`load`] renames it to `records.toml.invalid` and
//!   starts empty, so what was in it is still on disk and the next [`save`]
//!   cannot collide with the backup's name.
//! - **Nothing here ever panics.** [`load`] has no `Result`: every failure it
//!   can hit degrades to an empty [`Store`] plus a logged line.

use std::path::PathBuf;

use anyhow::{Context, Result};
use log::{error, warn};
use oag_raceplay::Campaign2048Progress;
use oag_raceplay::xp_tally::{Completion, XpTally};
use oag_records::{Key, Medal, Store, parse};

/// Banks a finished 2048 event: the race's `tally` (its in-race awards and chain bonuses)
/// plus the race-end awards, which go through the same tally so they chain like any other:
/// the completion awards when `medal` beats `prior`, the best before the race (Gold is
/// Elite, any other medal Pass; see [`Completion::on_improvement`]), and `Finished Nth` for
/// `place`. Read `prior` before the race's medal is recorded. Returns what was added.
///
/// **Chosen, not measured**: `Finished Nth` pays on every finish, and the mode column is by
/// event kind (`docs/ghidra/functions/vita-2048-eu-v104/xp-award.md`, "Wired").
pub fn bank_event_xp(
    store: &mut Store,
    tally: &mut XpTally,
    prior: Option<Medal>,
    medal: Option<Medal>,
    place: Option<u8>,
) -> u32 {
    let elite = |m: Medal| m == Medal::Gold;
    tally.finish(
        Completion::on_improvement(prior.map(elite), medal.map(elite)),
        place,
    );
    let award = tally.take();
    store.bank_xp(award);
    award
}

/// The zone a 2048 Zone event's HUD aims at (`EventObjectives::zone_goal`). The original keeps
/// a best zone per event and the store one per circuit, which is what an event at its elite
/// pass gets.
#[must_use]
pub(crate) fn zone_event_goal(
    store: &Store,
    key: &Key,
    campaign_title: Option<&str>,
    event: &Campaign2048Progress,
) -> Option<u32> {
    let held = store
        .campaign_medal(campaign_title.unwrap_or(&key.title), &event.name)
        .and_then(|row| row.best_medal)
        .map(|medal| match medal {
            Medal::Gold => oag_tables::race_campaign::Medal::Gold,
            Medal::Silver | Medal::Bronze => oag_tables::race_campaign::Medal::Silver,
        });
    let best = store.zone_best(&key.title, Some(&key.track)).zones;
    event
        .objectives?
        .zone_goal(held, (best > 0).then_some(best))
}

/// The footer ticker's messages: the layout's `PI_News` items drawn by the original's
/// law over the profile's lifetime statistics ([`Lifetime`]), `seed` choosing the draw.
///
/// **One function, every caller.** The Race Campaign's own screens
/// (`CampaignStage::ticker_tips` in the `oag-game` binary), the ordinary menu pages
/// (`Session::draw`'s call into `MenuStage::render`, same binary) and `--menu-page`'s still
/// (`capture::menu_page`, this crate) all play the same list off the same save file and seed - a
/// live session and a screenshot of it must not show two different messages for one
/// `<config dir>/oag/records.toml`. Living here rather than beside either `CampaignStage` or
/// `capture::menu_page` is what lets both reach it: neither binary module is visible to this
/// crate's own `capture`, and this crate cannot depend on the binary the other way
/// (`workspace-layout.md`'s rule 2).
///
/// Empty for a layout with no items or a profile and a table with nothing to say.
#[must_use]
pub fn ticker_tips(
    ticker: Option<&oag_ui_screens::campaign::footer::TickerLayout>,
    strings: &oag_ui::language::StringTable,
    store: &Store,
    seed: u64,
) -> Vec<String> {
    ticker.map_or_else(Vec::new, |ticker| {
        ticker.tips(strings, &store.lifetime(&ticker.news.title), seed)
    })
}

/// The seed of a live session's ticker draw, taken once per process so the menu pages and the
/// campaign screens play one rotation.
#[must_use]
pub fn session_ticker_seed() -> u64 {
    static SEED: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *SEED.get_or_init(|| {
        web_time::SystemTime::now()
            .duration_since(web_time::UNIX_EPOCH)
            .map_or(1, |since| since.as_nanos() as u64)
    })
}

/// The seed of a capture's ticker draw: a still must not change between runs.
pub const TICKER_CAPTURE_SEED: u64 = 1;

/// Where the records file lives: `<config dir>/oag/records.toml`, beside
/// `settings.toml` and the `pilots/` directory.
#[must_use]
pub fn path() -> Option<PathBuf> {
    crate::profile::config_dir().map(|dir| dir.join("oag").join("records.toml"))
}

const HEADER: &str = "\
# OpenAntiGrav race records - best lap, best total time and the last result,
# per circuit, mode and speed class.
#
# This project's own schema, not the original's save format - see
# `crates/game/src/records.rs`'s module doc. Rewritten on every change with
# every row present; a row missing a key this build does not recognise is
# dropped rather than failing the file, and hand edits are not preserved
# across a rewrite the way a pilot file's comments are.

";

/// Loads the records file, or starts empty when there is none yet, it cannot
/// be read, or it will not parse.
///
/// **Never fails, and never panics** - see the module doc's own section on
/// why this diverges from [`crate::settings::load`]. Every failure this can
/// hit degrades to [`Store::default`] plus a logged line:
///
/// - No config directory on this platform: silent, the same case
///   [`crate::settings::load`] and [`oag_raceplay::pilots::load`] both treat as
///   "nothing to persist to" rather than an error.
/// - No file yet: silent, the ordinary case of a player who has not finished
///   a race since installing this.
/// - The file exists and will not read (permissions, mid-write on another
///   process): logged, starts empty.
/// - The file reads but is not valid TOML: logged, moved aside to
///   `records.toml.invalid` next to itself rather than overwritten in place,
///   starts empty. A second bad file in a row simply replaces the first
///   `.invalid` backup - this keeps one, not a growing pile.
/// - The file is valid TOML but one or more rows do not decode: logged per
///   row, every other row is kept. This is the ordinary partial-corruption
///   case the whole design exists for.
#[must_use]
pub fn load() -> Store {
    // A save still on its way to the disk is the truth: read it, never wait for the disk.
    if let Some(path) = path()
        && let Some(queued) = queued_for(&path)
    {
        return queued;
    }
    let Some(path) = path() else {
        return Store::default();
    };
    load_at(&path)
}

/// [`load`] from `path`: what the file holds, with every degradation `load` lists.
fn load_at(path: &std::path::Path) -> Store {
    let text = match crate::profile::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Store::default(),
        Err(e) => {
            error!(
                "could not read {}: {e:#}; starting with no race records",
                path.display()
            );
            return Store::default();
        }
    };
    match parse(&text) {
        Ok((store, notes)) => {
            for note in &notes {
                warn!("{}: {note}", path.display());
            }
            store
        }
        Err(e) => {
            let backup = path.with_file_name(format!(
                "{}.invalid",
                path.file_name().unwrap_or_default().to_string_lossy()
            ));
            match crate::profile::rename(path, &backup) {
                Ok(()) => error!(
                    "{} would not parse ({e:#}); moved aside to {} and starting with no race \
                     records",
                    path.display(),
                    backup.display()
                ),
                Err(rename_err) => error!(
                    "{} would not parse ({e:#}) and could not be moved aside ({rename_err:#}); \
                     starting with no race records, but the broken file is untouched",
                    path.display()
                ),
            }
            Store::default()
        }
    }
}

/// Writes `store` back to [`path`], creating the directory if this is the
/// first record saved on this machine.
///
/// # Errors
///
/// Propagates a directory that cannot be created and a file that cannot be
/// written - the same contract [`crate::settings::save`] makes, and the same
/// thing the caller does with the failure: log it and carry on, never panic
/// or abort a race over a write that did not land.
pub fn save(store: &Store) -> Result<()> {
    let Ok(_writing) = WRITING.lock() else {
        return write_file(store);
    };
    // This copy is newer than any background one still waiting.
    if let Ok(mut waiting) = WAITING.lock() {
        *waiting = None;
    }
    if let Ok(mut queued) = QUEUED.lock() {
        *queued = None;
    }
    write_file(store)
}

/// Taken by every write of the records file, so a background write and an inline one never overlap.
static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());
/// The copy [`save_in_background`] last asked to have written, until a writer takes it or an
/// inline [`save`] supersedes it.
static WAITING: std::sync::Mutex<Option<(PathBuf, Store)>> = std::sync::Mutex::new(None);
/// The copy [`save_in_background`] was last given, for [`load`] to return while it may still be on
/// its way to the disk. Never taken by a writer; an inline [`save`] clears it.
static QUEUED: std::sync::Mutex<Option<(PathBuf, Store)>> = std::sync::Mutex::new(None);

/// The copy last handed to [`save_in_background`] for `path`, if there is one.
fn queued_for(path: &std::path::Path) -> Option<Store> {
    let queued = QUEUED.lock().ok()?;
    queued
        .as_ref()
        .filter(|(queued_path, _)| queued_path == path)
        .map(|(_, store)| store.clone())
}

fn write_file(store: &Store) -> Result<()> {
    let Some(path) = path() else {
        return Ok(());
    };
    write_to(&path, store)
}

fn write_to(path: &std::path::Path, store: &Store) -> Result<()> {
    let text = format!(
        "{HEADER}{}",
        toml::to_string_pretty(store).context("serialising race records")?
    );
    if let Some(parent) = path.parent() {
        crate::profile::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    crate::profile::write(path, text).with_context(|| format!("writing {}", path.display()))
}

/// The writer [`save_in_background`] last started, for [`finish_background_saves`].
static WRITER: std::sync::Mutex<Option<oag_thread::Task<()>>> = std::sync::Mutex::new(None);

/// [`save`] on another thread, with a copy of `store`: the frame that asks
/// never waits on the disk.
///
/// Only the newest copy is ever written: each call replaces the one waiting,
/// and a writer that finds nothing waiting has been overtaken and does
/// nothing, so two writes in quick succession cannot land out of order. A
/// write that fails is logged, as [`save`]'s callers do; an inline [`save`] takes the same lock
/// and supersedes a copy still waiting, so no write overlaps another or lands out of order. The process calls
/// [`finish_background_saves`] on its way out so the last one lands.
pub fn save_in_background(store: &Store) {
    if let Some(path) = path() {
        save_in_background_to(path, store);
    }
}

/// [`save_in_background`] to `path`: the seam the order test goes through.
fn save_in_background_to(path: PathBuf, store: &Store) {
    // The browser keeps the file in `localStorage`, which a Web Worker cannot reach.
    #[cfg(target_arch = "wasm32")]
    if let Err(e) = write_to(&path, store) {
        error!("could not save the records: {e:#}");
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Ok(mut queued) = QUEUED.lock() {
            *queued = Some((path.clone(), store.clone()));
        }
        match WAITING.lock() {
            Ok(mut waiting) => *waiting = Some((path, store.clone())),
            Err(_) => return,
        }
        let task = oag_thread::Task::spawn("records-save", || {
            let Ok(_writing) = WRITING.lock() else {
                return;
            };
            let newest = WAITING.lock().ok().and_then(|mut waiting| waiting.take());
            if let Some((path, store)) = newest
                && let Err(e) = write_to(&path, &store)
            {
                error!("could not save the records: {e:#}");
            }
        });
        if let Ok(mut writer) = WRITER.lock() {
            *writer = Some(task);
        }
    }
}

/// Waits for the last [`save_in_background`] write, the ghost writer's
/// ([`crate::ghosts::finish_background_saves`]), the replay writers'
/// ([`crate::replays::finish_background_keeps`]), the music place's
/// ([`crate::music_state::finish_background_saves`]) and the settings'
/// ([`crate::settings::background::finish_background_saves`]); the process calls it before it exits.
pub fn finish_background_saves() {
    crate::ghosts::finish_background_saves();
    crate::replays::finish_background_keeps();
    crate::music_state::finish_background_saves();
    crate::settings::background::finish_background_saves();
    let task = WRITER.lock().ok().and_then(|mut writer| writer.take());
    if let Some(mut task) = task {
        let _joined = task.join();
    }
}

#[cfg(test)]
mod tests;
