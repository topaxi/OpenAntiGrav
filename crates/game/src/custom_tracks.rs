//! A two-title race page's CUSTOM track title: the tracks a player has put in the
//! directories `--ballisticng-track` searches, offered on the TRACK row.
//!
//! The list is the one [`oag_source::tracks::all_in`] gives the command line,
//! so a name that works for `--ballisticng-track` is a row here and the reverse. Each
//! file is read the way a race reads it ([`oag_raceplay::foreign::survey`]), on a
//! thread of its own: 32 Workshop tracks take about 20 s to read in a debug build,
//! more than a menu should hold the window for. Until that finishes the rows are
//! there, by file name, and cannot be started.
//!
//! **The survey is lazy** (eager, it was 22% of the profile samples in a race). Finding the files is a directory read
//! and happens at start-up, because it decides whether CUSTOM is offered at all.
//! Reading them ([`Scan::begin`]) starts only when a two-title race page's CUSTOM title is
//! first on screen, never while a race is running, and its results are cached
//! on disk by path and modification time ([`cache`]), so a file that has not
//! changed is not decoded twice across runs.
//!
//! A file that will not load is listed anyway, dimmed, with the reason in the
//! note slot under the rows ([`oag_ui::menu::Choice::unusable`]). It is never
//! hidden and never raced instead of another.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use oag_raceplay::foreign::survey::Listing;
use oag_thread::Task;
use oag_ui::language::StringTable;
use oag_ui::menu::Choice;

impl Drop for Scan {
    /// A held thread would otherwise wait for a release that never comes.
    fn drop(&mut self) {
        self.hold(false);
    }
}

/// The TRACK TITLE value that means "the player's own tracks".
pub const CUSTOM: &str = "CUSTOM";

/// The directories' files, and what reading them said.
#[derive(Debug, Default)]
pub struct Scan {
    files: Vec<PathBuf>,
    /// The part of [`Self::files`] the installed mods that are on carry
    /// ([`Self::set_mod_files`]).
    mod_files: Vec<PathBuf>,
    listings: Vec<Listing>,
    task: Option<Task<Vec<Listing>>>,
    /// Whether the files have been read, or are being.
    begun: bool,
    /// Where the survey keeps what it read, or none.
    cache_file: Option<PathBuf>,
    /// While set the thread reads no further file ([`Scan::hold`]).
    held: Arc<AtomicBool>,
}

impl Scan {
    /// [`Scan::new`] over the default search paths of both sources and the
    /// default cache file.
    pub fn discover() -> Self {
        Self::new(
            &oag_source::tracks::search_path(),
            &workshop_search_path(),
            Some(cache::file_in(
                &oag_source::cache::default_custom_tracks_cache_dir(),
            )),
        )
    }

    /// Lists the files now (directory reads only): the own-format tracks in
    /// `own`, then BallisticNG's under `bases`. Nothing is read until
    /// [`Scan::begin`].
    pub fn new(own: &[PathBuf], bases: &[PathBuf], cache_file: Option<PathBuf>) -> Self {
        Self {
            files: oag_source::tracks::all_in(own, bases),
            mod_files: Vec::new(),
            listings: Vec::new(),
            task: None,
            begun: false,
            cache_file,
            held: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Pauses the reading (`true`) or lets it go on (`false`). The thread stops
    /// before its next file, so a race that starts while a survey is running is
    /// never decoding LZMA beside it; the file in hand is finished first.
    pub fn hold(&self, held: bool) {
        self.held.store(held, Ordering::Relaxed);
    }

    /// Makes `files` the installed mods' track files, after the search path's own:
    /// what the mods that are on carry (`oag_game::campaign::custom::Installed::tracks`).
    /// A file the last call named and this one does not is dropped from the list, read
    /// or not, so a mod turned off on the MODS page takes its tracks with it. A new one
    /// joins the list; on a scan already read, the scan waits out its thread and reads
    /// again (the cache makes the files it has seen cheap), so the row offers it now.
    pub fn set_mod_files(&mut self, files: &[PathBuf]) {
        let own_too = |path: &PathBuf| self.files.contains(path) && !self.mod_files.contains(path);
        let gone: Vec<PathBuf> = (self.mod_files.iter())
            .filter(|path| !files.contains(path))
            .cloned()
            .collect();
        let new: Vec<PathBuf> = (files.iter())
            .filter(|path| !self.files.contains(path))
            .cloned()
            .collect();
        let kept: Vec<PathBuf> = files
            .iter()
            .filter(|path| !own_too(path))
            .cloned()
            .collect();
        self.files.retain(|path| !gone.contains(path));
        self.listings
            .retain(|listing| !gone.contains(&listing.path));
        self.mod_files = kept;
        if new.is_empty() {
            return;
        }
        self.files.extend(new);
        if self.begun {
            self.finish();
            self.begun = false;
            self.begin();
        }
    }

    /// Starts reading the files on a thread of their own, once. A later call is
    /// a no-op, so a caller may ask every frame the CUSTOM title is showing.
    pub fn begin(&mut self) {
        if self.begun || self.files.is_empty() {
            return;
        }
        self.begun = true;
        let files = self.files.clone();
        let cache_file = self.cache_file.clone();
        let held = Arc::clone(&self.held);
        self.task = Some(Task::spawn("oag-custom-tracks", move || {
            cache::survey(&files, cache_file.as_deref(), &held)
        }));
    }

    /// Whether [`Scan::begin`] has run, or there was nothing to read.
    pub fn is_settled(&self) -> bool {
        self.files.is_empty() || (self.begun && self.task.is_none())
    }

    /// Whether the scan found no file at all, so CUSTOM is not offered.
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Takes the result once the thread is done. `true` on the call that did.
    pub fn poll(&mut self) -> bool {
        if !self.task.as_ref().is_some_and(Task::is_finished) {
            return false;
        }
        self.finish();
        true
    }

    /// Reads the files and waits, for a capture that has no frames to wait across.
    pub fn wait(&mut self) {
        self.begin();
        self.finish();
    }

    fn finish(&mut self) {
        let Some(mut task) = self.task.take() else {
            return;
        };
        if let Some(Ok(listings)) = task.join() {
            self.listings = listings;
        } else {
            log::error!("the custom track scan did not finish; its tracks stay unchecked");
            self.files.clear();
        }
    }

    /// What TRACK TITLE calls the CUSTOM entry.
    #[must_use]
    pub fn title_label(&self, strings: &StringTable) -> String {
        strings
            .get("OAG_CUSTOM_TRACKS")
            .unwrap_or(CUSTOM)
            .to_string()
    }

    /// The TRACK row's options. The stored value is the file's path, which is
    /// unique and known before the file is read.
    pub fn choices(&self, strings: &StringTable) -> Vec<Choice> {
        if !self.is_settled() {
            let reason = strings
                .get("OAG_CUSTOM_TRACKS_CHECKING")
                .unwrap_or("still checking this file");
            return self
                .files
                .iter()
                .map(|path| Choice::labelled(value(path), stem(path)).unusable(reason))
                .collect();
        }
        self.listings
            .iter()
            .map(|listing| {
                let choice = Choice::labelled(value(&listing.path), label(listing));
                match &listing.problem {
                    Some(problem) => choice.unusable(problem.clone()),
                    None => choice,
                }
            })
            .collect()
    }

    /// What the scan has read so far: nothing until it has finished.
    #[must_use]
    pub(crate) fn listed(&self) -> &[Listing] {
        &self.listings
    }

    /// The listing a records key (`foreign:<id>`) stands for, once the scan has finished.
    #[must_use]
    pub(crate) fn by_key(&self, id: &str) -> Option<&Listing> {
        self.listings.iter().find(|l| l.id == id)
    }

    /// The listing a TRACK value stands for, once the scan has finished.
    pub fn listing(&self, value_: &str) -> Option<&Listing> {
        self.listings.iter().find(|l| value(&l.path) == value_)
    }

    /// The file to race for a TRACK value, or why none can be.
    pub fn raceable(&self, value_: &str) -> Result<&Path, String> {
        match self.listing(value_) {
            None if !self.is_settled() => Err("still checking the files".to_string()),
            None => Err(format!("{value_} is not a track this scan found")),
            Some(listing) => match &listing.problem {
                Some(problem) => Err(format!("{}: {problem}", listing.title)),
                None => Ok(&listing.path),
            },
        }
    }
}

/// Where BallisticNG Workshop tracks are looked for: nowhere in a build without
/// the `ballisticng` feature, which cannot read them. Own-format tracks do not
/// depend on it.
fn workshop_search_path() -> Vec<PathBuf> {
    #[cfg(feature = "ballisticng")]
    return oag_source::ballisticng::search_path();
    #[cfg(not(feature = "ballisticng"))]
    return Vec::new();
}

fn value(path: &Path) -> String {
    path.display().to_string()
}

fn stem(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().to_uppercase())
        .unwrap_or_default()
}

/// The most characters a row's value holds before it runs into the label beside
/// it on Pulse and Pure (1280 wide, about 29). Wipeout HD draws values in boxes
/// about 20 characters wide, and a longer one runs past the box's right edge over
/// nothing; the text stays whole and readable (measured in `--menu-page oag.remix/remix`).
const ROW_WIDTH: usize = 28;

/// The row: name, author when the file names one, and which format it is. The
/// name is cut with `..` to fit; the loader report has it whole.
fn label(listing: &Listing) -> String {
    let mut tail = format!(" ({})", listing.kind.name().to_uppercase());
    if let Some(author) = &listing.author {
        tail = format!(" BY {}{tail}", author.to_uppercase());
    }
    let room = ROW_WIDTH.saturating_sub(tail.chars().count()).max(8);
    let title = listing.title.to_uppercase();
    let name = if title.chars().count() > room {
        let cut: String = title.chars().take(room - 2).collect();
        format!("{}..", cut.trim_end_matches([' ', '(']))
    } else {
        title
    };
    format!("{name}{tail}")
}

/// What racing the file at `path` sets on the options a two-title race is built from:
/// exactly what `--ballisticng-track` and `--track-file` set (`Pending::race_options`),
/// and clears what an earlier launch left (a disc circuit's name, a second
/// source for the craft), so that both routes reach the same race.
pub fn apply(options: &mut oag_raceplay::Options, path: &Path) {
    options.foreign_track = Some(path.to_path_buf());
    options.track = None;
    options.craft_source = None;
}

/// The disc a track file's track side loads from: the first playable row of
/// the title `host` names (`oag_source::layers::slug`), never a guest standing
/// in for it (2048 for HD), since only that disc holds what the file borrows by
/// name (ADR-0076 decision 13). The error is the reason a menu or a log gives
/// for a file whose host this machine has no disc of.
///
/// # Errors
///
/// No playable row of that title.
pub fn host_disc<'a>(
    titles: &'a [oag_ui_screens::shell::launcher::Candidate],
    host: &str,
) -> Result<&'a oag_ui_screens::shell::launcher::Candidate, String> {
    titles
        .iter()
        .find(|c| {
            c.playable()
                .is_some_and(|t| oag_source::layers::slug(t) == host)
        })
        .ok_or_else(|| {
            let name = oag_source::title::by_slug(host).map_or(host, |t| t.name);
            format!("borrows from the {name} disc, which this machine does not have")
        })
}

/// Why a listed file is not offered for `craft`'s title (its `titles` filter,
/// ADR-0076 decision 13), or `None` when it is, when it lists no titles, or when
/// no craft title is known yet.
#[must_use]
pub fn not_offered(listing: &Listing, craft: Option<&oag_title::Title>) -> Option<String> {
    let craft = craft?;
    if listing.titles.is_empty()
        || listing
            .titles
            .iter()
            .any(|t| *t == oag_source::layers::slug(craft))
    {
        return None;
    }
    let names: Vec<&str> = listing
        .titles
        .iter()
        .map(|t| oag_source::title::by_slug(t).map_or(t.as_str(), |title| title.name))
        .collect();
    Some(format!("offered on {} only", names.join(", ")))
}

/// Makes a launch of a track file that borrows from another title's disc a
/// two-title race (ADR-0076 decision 13): the host's disc becomes the track source and
/// the launch's own source the craft's (unless a craft source is already set).
/// A track that borrows nothing, a Workshop track, or one already on its host's
/// disc is left alone. `source_title` names the title of a source path;
/// `discs` lists this machine's discs, asked for only when a swap is needed.
///
/// `Ok(Some(line))` says what was swapped, for the log.
///
/// # Errors
///
/// The track borrows from a title this machine has no disc of; the options are
/// left as they were, and the loader refuses the race by name.
pub fn route_to_host(
    options: &mut oag_raceplay::Options,
    source_title: impl FnOnce(&str) -> Option<&'static oag_title::Title>,
    discs: impl FnOnce() -> Vec<oag_ui_screens::shell::launcher::Candidate>,
) -> Result<Option<String>, String> {
    let Some(path) = options.foreign_track.as_deref() else {
        return Ok(None);
    };
    if !oag_raceplay::foreign::is_track_file(path) {
        return Ok(None);
    }
    // A file that will not read is left for the loader to refuse, by name.
    let Ok((track, _)) = oag_raceplay::foreign::read_any(path) else {
        return Ok(None);
    };
    let Some(host) = track.host else {
        return Ok(None);
    };
    if source_title(&options.source).is_some_and(|t| oag_source::layers::slug(t) == host) {
        return Ok(None);
    }
    let discs = discs();
    let disc = host_disc(&discs, &host).map_err(|why| format!("{}: {why}", track.title))?;
    let craft = options
        .craft_source
        .take()
        .unwrap_or_else(|| options.source.clone());
    let line = format!(
        "{:?} borrows from the {} disc: racing it as a two-title race, track from {}, craft from \
         {craft}",
        track.title,
        disc.title(),
        disc.source
    );
    options.source.clone_from(&disc.source);
    options.craft_source = (craft != options.source).then_some(craft);
    Ok(Some(line))
}

mod cache;
#[cfg(test)]
mod tests;
