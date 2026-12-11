//! The chooser shown when a run names no disc image and this machine has more
//! than one.
//!
//! [`crate::source`] has always been able to find *an* image; what it could not
//! do is admit there were others. On a machine holding several pressings the
//! first one on the search path won and the rest were invisible, reachable only
//! by naming a path on the command line. This module is the other half:
//! `source::candidates` lists every image, [`survey`] says what each one
//! actually is, and [`Launcher`] is the cursor over the result.
//!
//! # Nothing here is authored
//!
//! A row's title is [`oag_title::Title::name`], reached through
//! [`oag_source::title::identify`] - the disc's own serial, through the deny-list,
//! which is the same evidence the boot itself uses. Its platform and serial are
//! [`oag_disc::TitleInfo`], read out of `UMD_DATA.BIN`, `SYSTEM.CNF` or
//! `PS3_DISC.SFB`. There is deliberately no table in this file mapping a file
//! name to a game: a name is what a player called their own dump, and reading
//! the disc is the only honest way to answer what it holds.
//!
//! **Region is not shown, because nothing reports one.** It would have to be
//! guessed from the serial's third letter, and the serial itself is on the row
//! already for anyone who reads them.
//!
//! # An image that will not open is still listed
//!
//! The live case is a PS3 disc: `hdfury-ps3-eu.iso` and `hdfury-ps3-eu-dec.iso`
//! sit side by side, identify as the same serial, and only the decrypted one
//! opens - the encrypted one's ISO 9660 directory reads fine and everything
//! inside it is noise. Hiding it would leave a player whose only copy is the
//! encrypted one staring at a list their disc is not on. So it is listed,
//! marked, skipped by the cursor, and carries the fix.
//!
//! # This is not a [`oag_ui::menu`]
//!
//! The menus are a definition of pages and entries, drawn with a title's own
//! [`oag_title::MenuSkin`] and its own font. This screen runs *before* a title
//! is known, so it has neither, and pretending otherwise would mean picking a
//! skin to choose which skin to use. It is its own small thing: one list, one
//! cursor, the engine's own 5x7 glyphs.

use std::path::{Path, PathBuf};

use oag_disc::ps3_crypt::{self, DiscKey};
use oag_disc::{DiscImage, Platform, Ps3State};
use oag_gameplay::input::{Button, Input};
use oag_title::Title;

use oag_ui::frontend::{Align, Draw};
use oag_ui::hints::{Entry, Hint, Line, Press};

use oag_display::space::SCREEN;

pub mod art;
pub(crate) mod backdrop;
pub mod cards;
pub mod key_entry;
pub mod package;
pub mod steam;
use key_entry::KeyEntry;

/// One disc image the chooser offers.
#[derive(Debug, Clone)]
pub struct Candidate {
    /// What to hand [`oag_source::source::resolve`]'s callers: the path, as a string.
    pub source: String,
    /// The file's own name, which is what a player recognises the row by.
    pub name: String,
    /// What the disc says it runs on, or [`Platform::Unknown`] if it says
    /// nothing.
    pub platform: Platform,
    /// The disc's serial, normalised. `None` on a source that carries none - an
    /// `oag-unpack` extract, or an image whose identity block would not read.
    pub serial: Option<String>,
    /// Whether it can be played, and if not, why not.
    pub state: State,
}

/// Whether a candidate is playable, and what to say when it is not.
#[derive(Debug, Clone)]
pub enum State {
    /// It opened, as this title.
    Playable(&'static Title),
    /// An encrypted PS3 image that no key found opens. Selecting the row opens
    /// the disc-key prompt ([`key_entry`]).
    NeedsKey,
    /// It did not open. The string is for the player, and names the fix when
    /// there is one to name.
    Unavailable(String),
    /// A `.vpk` whose compressed game archive has to be written out once.
    /// Selecting the row unpacks it ([`package`]).
    NeedsUnpack {
        /// Bytes to write.
        bytes: u64,
        /// Why the last try stopped.
        failed: Option<package::UnpackFailure>,
    },
    /// A `.vpk` that cannot be played, said in the launcher's own words.
    Refused(package::Refusal),
}

impl Candidate {
    /// Whether the cursor may land on this row.
    #[must_use]
    pub fn is_playable(&self) -> bool {
        matches!(self.state, State::Playable(_))
    }

    /// The title this row opens as, or `None` when it did not open.
    #[must_use]
    pub fn playable(&self) -> Option<&'static Title> {
        match &self.state {
            State::Playable(title) => Some(title),
            State::Unavailable(_)
            | State::NeedsKey
            | State::NeedsUnpack { .. }
            | State::Refused(_) => None,
        }
    }

    /// Whether the cursor may land on this row: it plays, or it can be
    /// unlocked from here.
    #[must_use]
    pub fn is_selectable(&self) -> bool {
        matches!(
            self.state,
            State::Playable(_) | State::NeedsKey | State::NeedsUnpack { .. }
        )
    }

    /// The title's name, or the reason it has none.
    #[must_use]
    pub fn title(&self) -> &str {
        match &self.state {
            State::Playable(title) => title.name,
            State::NeedsKey => NEEDS_KEY,
            State::Unavailable(_) | State::Refused(_) => UNAVAILABLE,
            State::NeedsUnpack { .. } => NEEDS_UNPACK,
        }
    }

    /// The platform and serial, as one column.
    #[must_use]
    pub fn provenance(&self) -> String {
        match &self.serial {
            Some(serial) => format!("{} {serial}", self.platform),
            None => self.platform.to_string(),
        }
    }
}

/// What a row that will not open is headed instead of a title.
const UNAVAILABLE: &str = "WILL NOT OPEN";

/// What a compressed `.vpk` row is headed in the console's report.
const NEEDS_UNPACK: &str = "NEEDS UNPACKING";

/// What an encrypted PS3 row is headed instead of a title.
const NEEDS_KEY: &str = "NEEDS DISC KEY";

/// Opens every candidate far enough to say what it is.
///
/// Two reads apiece, both of which already existed: [`DiscImage::identify`] for
/// the platform and serial, which is a handful of sectors, and
/// [`oag_source::title::identify`] for the title, which mounts the archives and
/// drops them. The second is the expensive one and it is also the only thing
/// that proves a source will open at all, which is exactly what the chooser has
/// to know before it offers a row.
///
/// Order is the order it was given, which is `source::candidates`' - known
/// names first, so the first row is the image a boot with nothing named would
/// have opened.
#[must_use]
pub fn survey(paths: &[PathBuf]) -> Vec<Candidate> {
    paths.iter().map(|path| examine(path)).collect()
}

/// Every playable candidate, one per distinct title.
///
/// A two-title race's own reader of a survey: it wants "which titles can this
/// machine race today", not "which files are on the search path" - two
/// pressings of the same title (a US and an EU disc) are one row, the first
/// one found. Order is `rows`' own, so the same "known names first" rule
/// [`survey`] documents decides which pressing wins.
#[must_use]
pub fn distinct_titles(rows: &[Candidate]) -> Vec<Candidate> {
    let mut seen = std::collections::HashSet::new();
    rows.iter()
        .filter(|row| row.is_playable() && seen.insert(row.title().to_string()))
        .cloned()
        .collect()
}

/// Wipeout HD's row when `rows` holds it and `authors` holds for its title, else the first
/// playable row whose title does.
fn lender(rows: &[Candidate], authors: impl Fn(&oag_title::Title) -> bool) -> Option<&Candidate> {
    let authors = |row: &&Candidate| row.playable().is_some_and(&authors);
    rows.iter()
        .filter(authors)
        .find(|row| {
            row.playable()
                .is_some_and(oag_source::title::is_preferred_effect_lender)
        })
        .or_else(|| rows.iter().find(authors))
}

/// The source to lend a title that has no wingtip contrails its config and texture
/// (`graphics.wingtip_contrails`): Wipeout HD's when `rows` holds it, else the first playable row
/// whose title carries them (2048, Omega). `None` when this machine has no such source.
#[must_use]
pub fn wingtip_lender(rows: &[Candidate]) -> Option<&Candidate> {
    lender(rows, |title| title.wingtip.is_some())
}

/// [`oag_raceplay::Options::wingtip_contrails`] for the player's `graphics.wingtip_contrails`,
/// from a survey the caller already holds.
#[must_use]
pub fn wingtip_contrails_from(on: bool, rows: &[Candidate]) -> oag_raceplay::WingtipContrails {
    if !on {
        return oag_raceplay::WingtipContrails::Off;
    }
    oag_raceplay::WingtipContrails::On {
        lender: wingtip_lender(rows).map(|row| row.source.clone()),
    }
}

/// [`wingtip_contrails_from`] for a caller with no survey (the command line's race).
#[must_use]
pub fn wingtip_contrails(on: bool) -> oag_raceplay::WingtipContrails {
    if !on {
        return oag_raceplay::WingtipContrails::Off;
    }
    wingtip_contrails_from(on, &survey(&oag_source::source::candidates()))
}

/// Whether a stated source gets the chooser instead of a boot that would fail
/// or stall: a `.vpk` that is refused or still has to be unpacked, or a disc
/// [`needs_key`] names.
#[must_use]
pub fn needs_screen(source: &str) -> bool {
    if oag_source::title::is_vpk(source) {
        // The directories and a few bytes, not a mount: a file that passes and
        // still does not boot reaches the chooser from the boot's own failure.
        return !matches!(
            oag_disc::vpk::check(Path::new(source)),
            Ok(checked) if checked.unpack == 0
        );
    }
    needs_key(source)
}

/// Whether a run that named no source shows the chooser over these rows: with a
/// choice to make, when asked to (`forced`), and **always** when the one row
/// there is cannot be booted, since booting it would end the run before any
/// window. No rows is not a chooser; the not-found screen says that.
#[must_use]
pub fn shows_chooser(rows: &[Candidate], forced: bool) -> bool {
    rows.len() > 1 || (forced && !rows.is_empty()) || rows.iter().any(|row| !row.is_playable())
}

/// Whether `source` is an encrypted PS3 image no key opens, which a stated
/// source gets the chooser's key prompt for instead of a bare error.
///
/// Cheap by design: one open, which reads sector 0 and, only for an image that
/// declares encrypted regions, checks the oracle.
#[must_use]
pub fn needs_key(source: &str) -> bool {
    DiscImage::open(source).is_ok_and(|disc| disc.ps3_state() == Ps3State::Locked)
}

/// One candidate, opened.
fn examine(path: &Path) -> Candidate {
    let source = path.to_string_lossy().into_owned();
    let name = path.file_name().map_or_else(
        || source.clone(),
        |name| name.to_string_lossy().into_owned(),
    );

    if oag_source::title::is_vpk(&source) {
        return package::examine(source, name);
    }

    // Deliberately tolerant: an image whose identity block will not read is
    // still worth listing under its file name, because the title open below is
    // what decides whether it plays and it may well succeed anyway.
    let mut locked = false;
    let info = DiscImage::open(path)
        .and_then(|mut disc| {
            locked = disc.ps3_state() == Ps3State::Locked;
            disc.identify()
        })
        .ok();
    let platform = info
        .as_ref()
        .map_or(Platform::Unknown, |info| info.platform);
    let serial = info.and_then(|info| info.serial);

    let state = match oag_source::title::identify(&source) {
        Some(title) => State::Playable(title),
        None if locked => State::NeedsKey,
        None => State::Unavailable(why_not(platform)),
    };

    Candidate {
        source,
        name,
        platform,
        serial,
        state,
    }
}

/// What to tell a player about a source that would not open.
///
/// Only the PS3 case is specific, and it is specific because it is the one
/// where the failure has a known cause and a known fix: a PS3 disc image is
/// layer-1 encrypted until it is decrypted with the disc's own `.dkey`, and its
/// ISO 9660 directory reads perfectly either way - so "the archives are not in
/// here" is what an encrypted image looks like from the inside. The wording
/// follows `just play hd`, which already prints this.
///
/// Everything else gets the honest short answer rather than a guess. A source
/// can fail to open for reasons this cannot see - a truncated dump, a disc from
/// a title nothing here knows - and naming one of them would be inventing a
/// diagnosis.
///
/// **Short enough to draw**, which is why the pointer at
/// `docs/formats/ps3-disc.md` is not in it: the screen is 480 units wide in the
/// engine's own 5x7 face and a line that runs off the right edge tells a player
/// less than a shorter one that fits. `fits_on_screen` in this module's tests
/// is what keeps that true.
fn why_not(platform: Platform) -> String {
    match platform {
        Platform::Ps3 => "no archives here: needs a .dkey beside it".to_string(),
        _ => "no archives this engine recognises".to_string(),
    }
}

/// The long form of [`State::Unavailable`]'s reason, for the boot report.
///
/// `None` for a row that opened. Separate from what the screen draws because
/// stdout has no right edge: this is where the pointer into `docs/` goes, and
/// where a person reading a terminal gets the whole story rather than the
/// half that fits in 480 units.
#[must_use]
pub fn advice(row: &Candidate) -> Option<String> {
    let why = match &row.state {
        State::Unavailable(why) => why.clone(),
        // The file's own reason was logged as it was read; this is the row's line.
        State::Refused(_) | State::NeedsUnpack { .. } => {
            return Some(Launcher::new(Vec::new()).package_lines(row).join(" "));
        }
        State::Playable(_) | State::NeedsKey => return None,
    };
    let mut line = format!("{} will not open: {why}", row.name);
    if row.platform == Platform::Ps3 {
        line.push_str(" (a PS3 image is read encrypted in place; see docs/formats/ps3-disc.md)");
    }
    Some(line)
}

/// The chooser: a list of candidates and a cursor over the playable ones.
#[derive(Debug)]
pub struct Launcher {
    rows: Vec<Candidate>,
    cursor: usize,
    /// What to say instead of a list when there is no disc image to list, from
    /// [`Self::not_found`]. `None` for an ordinary chooser.
    notice: Option<Vec<String>>,
    /// The disc-key prompt, while one is open.
    entry: Option<KeyEntry>,
    /// Whether this build can read a clipboard, for the prompt's PASTE cell.
    can_paste: bool,
    /// The prompt asked for a paste and nothing has serviced it yet.
    paste_requested: bool,
    /// A file is being dragged over the window, not yet dropped.
    hovering: bool,
    /// The card view's state, `None` for the list.
    cards: Option<cards::Cards>,
    /// The `.vpk` unpack and its words.
    unpacks: package::Unpacks,
    /// The Steam action, `None` where there is no Steam.
    steam: Option<steam::SteamUi>,
}

impl Launcher {
    /// Takes a surveyed list, parking the cursor on the first playable row.
    ///
    /// A list with nothing playable in it is a real state - a folder of
    /// encrypted images - and it is left with the cursor at zero and
    /// [`Self::pick`] refusing. The screen still says what is there and why
    /// none of it works, which is the entire reason those rows are listed.
    #[must_use]
    pub fn new(rows: Vec<Candidate>) -> Self {
        let cursor = rows.iter().position(Candidate::is_selectable).unwrap_or(0);
        Self {
            rows,
            cursor,
            notice: None,
            entry: None,
            can_paste: false,
            paste_requested: false,
            hovering: false,
            cards: None,
            steam: None,
            unpacks: package::Unpacks::default(),
        }
    }

    /// Says whether this build can read a clipboard, which decides whether the
    /// key prompt offers PASTE.
    #[must_use]
    pub fn with_paste(mut self, can_paste: bool) -> Self {
        self.can_paste = can_paste;
        self
    }

    /// A chooser with nothing to choose, which says why instead.
    ///
    /// For a build with no terminal to print `resolve`'s not-found message to
    /// (a phone): the same screen the chooser is drawn on carries the text, so a
    /// player is told what to do rather than shown a window that closes.
    #[must_use]
    pub fn not_found(notice: Vec<String>) -> Self {
        Self {
            rows: Vec::new(),
            cursor: 0,
            notice: Some(notice),
            entry: None,
            can_paste: false,
            paste_requested: false,
            hovering: false,
            cards: None,
            steam: None,
            unpacks: package::Unpacks::default(),
        }
    }

    /// The not-found text, when this is that screen.
    #[must_use]
    pub fn notice(&self) -> Option<&[String]> {
        self.notice.as_deref()
    }

    /// The rows, in the order they are drawn.
    #[must_use]
    pub fn rows(&self) -> &[Candidate] {
        &self.rows
    }

    /// Which row the cursor is on.
    #[must_use]
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Whether anything here can be played.
    #[must_use]
    pub fn has_playable(&self) -> bool {
        self.rows.iter().any(Candidate::is_playable)
    }

    /// Whether the cursor has anywhere to go: a row that plays or can be
    /// unlocked.
    fn has_selectable(&self) -> bool {
        self.rows.iter().any(Candidate::is_selectable)
    }

    /// The disc-key prompt, while one is open.
    #[must_use]
    pub fn entry(&self) -> Option<&KeyEntry> {
        self.entry.as_ref()
    }

    /// Whether the disc-key prompt is open, so a desk keyboard's keys go to it.
    #[must_use]
    pub fn typing_is_open(&self) -> bool {
        self.entry.is_some()
    }

    /// A desk-keyboard digit, while the prompt is open.
    pub fn type_digit(&mut self, c: char) {
        if let Some(entry) = &mut self.entry {
            entry.type_digit(c);
        }
    }

    /// A desk-keyboard backspace, while the prompt is open.
    pub fn delete_digit(&mut self) {
        if let Some(entry) = &mut self.entry {
            entry.delete();
        }
    }

    /// A desk-keyboard Enter, while the prompt is open.
    pub fn accept_entry(&mut self) {
        if let Some(entry) = &mut self.entry {
            let outcome = entry.accept();
            self.settle(outcome);
        }
    }

    /// Escape, while the prompt is open: closes it and says whether it did.
    pub fn cancel_entry(&mut self) -> bool {
        self.entry.take().is_some()
    }

    /// Asks for a paste into the prompt (Ctrl+V); the stage services it.
    pub fn request_paste(&mut self) {
        if self.entry.is_some() && self.can_paste {
            self.paste_requested = true;
        }
    }

    /// Whether a paste is waiting to be serviced, clearing the request.
    pub fn take_paste_request(&mut self) -> bool {
        std::mem::take(&mut self.paste_requested)
    }

    /// Hands the clipboard's text to the prompt.
    pub fn paste(&mut self, clipboard: &str) {
        if let Some(entry) = &mut self.entry {
            entry.paste(clipboard);
        }
    }

    /// Acts on what the prompt reported: closes it on cancel, closes it and
    /// re-reads the row on a stored key (so the image now opens as its title),
    /// queues a paste on request.
    fn settle(&mut self, outcome: key_entry::Outcome) {
        use key_entry::Outcome;
        match outcome {
            Outcome::Pending => {}
            Outcome::Cancelled => self.entry = None,
            Outcome::WantsPaste => self.paste_requested = self.can_paste,
            Outcome::Stored => {
                self.entry = None;
                if let Some(row) = self.rows.get_mut(self.cursor) {
                    *row = examine(Path::new(&row.source));
                }
                self.follow_row(self.cursor, true);
            }
        }
    }

    /// Whether a file is being dragged over the window, for the screen to say
    /// it will be used.
    pub fn set_hovering(&mut self, hovering: bool) {
        self.hovering = hovering;
    }

    /// A file dropped on the window: a small one is a disc key, a larger one a
    /// disc image. Returns the source to boot when the drop was a playable
    /// image, which the stage treats as the row picked.
    pub fn dropped(&mut self, path: &Path) -> Option<String> {
        self.hovering = false;
        let size = std::fs::metadata(path).ok()?.len();
        if size > KEY_FILE_MAX {
            return self.dropped_image(path);
        }
        let key = std::fs::read(path).ok()?;
        self.dropped_key_with(
            &key,
            |image, key| ps3_crypt::key_opens(image, key).unwrap_or(false),
            |key, name| ps3_crypt::store_key(key, name).map(drop),
        );
        None
    }

    /// A dropped disc image: listed if it is not yet, the cursor put on it,
    /// and returned when it plays. An encrypted one gets the key prompt, which
    /// a key dropped next fills.
    fn dropped_image(&mut self, path: &Path) -> Option<String> {
        let row = examine(path);
        let source = row.source.clone();
        let at = match self.rows.iter().position(|r| r.source == source) {
            Some(at) => {
                self.rows[at] = row;
                at
            }
            None => {
                self.rows.push(row);
                self.notice = None;
                self.rows.len() - 1
            }
        };
        self.cursor = at;
        if self.rows[at].is_playable() {
            self.follow_row(at, true);
            return Some(source);
        }
        if !self.request_unpack() {
            self.open_entry();
        }
        None
    }

    /// A dropped file that holds a key. With the prompt open it fills and
    /// submits it, as a paste then ENTER would; without, it is tried on every
    /// row that needs a key and stored for each one it opens, and a key that
    /// opens none opens the prompt on the first such row, with the reason.
    /// `opens` and `store` are the seams a test fills in.
    pub fn dropped_key_with(
        &mut self,
        bytes: &[u8],
        opens: impl Fn(&Path, &DiscKey) -> bool,
        store: impl Fn(&DiscKey, &str) -> std::io::Result<()>,
    ) {
        let name_of = |source: &str| {
            Path::new(source)
                .file_stem()
                .map_or_else(|| "disc".to_string(), |s| s.to_string_lossy().into_owned())
        };
        let Some(key) = DiscKey::parse(bytes) else {
            if self.entry.is_none() {
                self.open_first_locked();
            }
            if let Some(entry) = &mut self.entry {
                entry.say("THAT FILE IS NOT A DISC KEY");
            }
            return;
        };
        if let Some(entry) = &mut self.entry {
            let image = entry.image().to_path_buf();
            let name = name_of(&image.to_string_lossy());
            let outcome = entry.offer(&key, |k| opens(&image, k), |k| store(k, &name));
            self.settle(outcome);
            return;
        }
        let mut opened = false;
        for at in 0..self.rows.len() {
            if !matches!(self.rows[at].state, State::NeedsKey) {
                continue;
            }
            let source = self.rows[at].source.clone();
            if opens(Path::new(&source), &key) && store(&key, &name_of(&source)).is_ok() {
                self.rows[at] = examine(Path::new(&source));
                opened = true;
            }
        }
        if !opened
            && self.open_first_locked()
            && let Some(entry) = &mut self.entry
        {
            entry.say("THAT KEY DOES NOT OPEN THIS DISC");
        }
    }

    /// Puts the cursor on the first row that needs a key and opens the prompt.
    fn open_first_locked(&mut self) -> bool {
        let Some(at) = self
            .rows
            .iter()
            .position(|r| matches!(r.state, State::NeedsKey))
        else {
            return false;
        };
        self.cursor = at;
        self.open_entry()
    }

    /// Opens the prompt on the row under the cursor, if it needs a key.
    fn open_entry(&mut self) -> bool {
        match self.rows.get(self.cursor) {
            Some(row) if matches!(row.state, State::NeedsKey) => {
                self.entry = Some(KeyEntry::new(Path::new(&row.source), self.can_paste));
                true
            }
            _ => false,
        }
    }

    /// Moves and selects, returning the source picked when one is.
    ///
    /// Edges are consumed the way [`oag_ui::menu::Menu::update`] consumes them,
    /// and for the same reason: one press is one press whichever device saw it,
    /// and a held key must not walk the list.
    pub fn update(&mut self, input: &mut Input, back: Button) -> Option<String> {
        if let Some(entry) = &mut self.entry {
            let outcome = entry.update(input, back);
            self.settle(outcome);
            return None;
        }
        if self.unpacking().is_some() {
            // Nothing else moves while the archive is written out.
            if input.take(back) {
                self.cancel_unpack();
            }
            return None;
        }
        if self.is_cards() {
            return self.update_cards(input);
        }
        if input.take(Button::Down) {
            self.step(1);
        }
        if input.take(Button::Up) {
            self.step(-1);
        }

        let confirmed = input.take(Button::Cross) | input.take(Button::Start);
        if confirmed {
            if self.open_entry() || self.request_unpack() {
                return None;
            }
            self.pick()
        } else {
            None
        }
    }

    /// Consumes a tick of pointer input - see [`oag_ui::pointer`] - and
    /// returns the source picked when one is, on the same terms as
    /// [`Self::update`].
    ///
    /// **Ours**, like the screen. Hovering a playable row moves the cursor
    /// onto it, a click on one picks it, the wheel steps the cursor, and a
    /// row that will not open is not a target at all - the same rule
    /// [`Self::step`] applies, so the pointer cannot land the cursor where
    /// the d-pad refuses to. The rows are tested where [`draw_list`] puts
    /// them: [`row_at`] is the one place that arithmetic is written.
    pub fn pointer(&mut self, pointer: &oag_ui::pointer::Pointer) -> Option<String> {
        if let Some(entry) = &mut self.entry {
            let outcome = entry.pointer(pointer);
            self.settle(outcome);
            return None;
        }
        if pointer.is_idle() {
            return None;
        }
        if let Some([x, y, w, h]) = self.cancel_target() {
            let hit = pointer
                .at
                .is_some_and(|(px, py)| px >= x && px < x + w && py >= y && py < y + h);
            if pointer.clicked && hit {
                self.cancel_unpack();
            }
            return None;
        }
        if self.is_cards() {
            return self.pointer_cards(pointer);
        }
        if pointer.scroll != 0 {
            self.step(pointer.scroll.signum() as isize);
        }
        let row = pointer
            .at
            .and_then(|at| row_at(at, self.rows.len()))
            .filter(|&row| self.rows[row].is_selectable());
        if pointer.moved
            && let Some(row) = row
        {
            self.cursor = row;
        }
        if pointer.clicked
            && let Some(row) = row
        {
            self.cursor = row;
            if self.open_entry() || self.request_unpack() {
                return None;
            }
            return self.pick();
        }
        None
    }

    /// The source under the cursor, if it is one that can be played.
    #[must_use]
    pub fn pick(&self) -> Option<String> {
        self.rows
            .get(self.cursor)
            .filter(|row| row.is_playable())
            .map(|row| row.source.clone())
    }

    /// Moves the cursor to the next playable row in `direction`, wrapping.
    ///
    /// Rows that will not open are stepped over rather than landed on: a cursor
    /// that can sit on a row nothing will happen from is a screen that looks
    /// broken. Nothing playable at all leaves the cursor where it is rather
    /// than looping forever.
    fn step(&mut self, direction: isize) {
        let count = self.rows.len();
        if count == 0 || !self.has_selectable() {
            return;
        }

        let mut at = self.cursor;
        for _ in 0..count {
            at = at
                .wrapping_add_signed(direction)
                .wrapping_add(count)
                .rem_euclid(count);
            if self.rows[at].is_selectable() {
                self.cursor = at;
                return;
            }
        }
    }
}

/// The lines for a build that has nowhere to print `resolve`'s not-found message.
///
/// `images` is the directory a disc image is searched for in, spelled the way
/// `adb push` needs it. Each line fits the 480-unit screen in the engine's own
/// 5x7 face (74 characters), which is why the destination is a line of its own
/// and `not_found_lines_fit_the_screen` pins it.
#[must_use]
pub fn not_found_notice(images: &str) -> Vec<String> {
    vec![
        "OpenAntiGrav ships no game content.".to_string(),
        "Copy your own disc image onto the device, then start".to_string(),
        "the app again. From a computer with the phone attached:".to_string(),
        String::new(),
        format!("adb push {} \\", oag_source::source::IMAGE_NAMES[0]),
        format!("  {images}/"),
        String::new(),
        "Any .chd or .iso name works; a 2048 .vpk or Omega .pkg too.".to_string(),
    ]
}

/// The lines for a desktop build started with nothing to play: a double-click
/// has no terminal to print `resolve`'s message to, so the window says it.
///
/// `folder` is the per-user images folder for this OS, spelled out; a path too
/// long for the 480-unit screen keeps its tail, the part a player must open.
#[must_use]
pub fn not_found_notice_desktop(folder: &str) -> Vec<String> {
    const FIT: usize = 56;
    // The screen's face has no backslash glyph (it draws nothing, so a Windows
    // path would read as one run-together word). Explorer takes `/` as well.
    let folder = folder.replace('\\', "/");
    let folder = folder.as_str();
    let shown = if folder.chars().count() > FIT {
        let tail: String = folder
            .chars()
            .rev()
            .take(FIT - 3)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        format!("...{tail}")
    } else {
        folder.to_string()
    };
    vec![
        "OpenAntiGrav ships no game content.".to_string(),
        "Put your own game files in this folder, then start again:".to_string(),
        format!("  {shown}"),
        "A folder called images next to the game program works too.".to_string(),
        String::new(),
        "Pulse, Pure, HD: a .chd or .iso disc image.".to_string(),
        "2048: a .vpk file.   Omega: both of its .pkg files.".to_string(),
        "File names do not matter. Press Escape to quit.".to_string(),
        "Full guide: docs/overview/installing.md".to_string(),
    ]
}

/// What the screen looks like: a heading, one line per candidate, and a footer.
///
/// Drawn in the 480x272 grid every other screen of ours is authored in - this
/// one has no source, so it has no source's grid to borrow, and the renderer's
/// own default is the PSP's.
#[must_use]
pub fn draw_list(launcher: &Launcher) -> Vec<Draw> {
    let mut out = list_draw(launcher);
    launcher.draw_cancel(&mut out);
    with_drop_note(launcher, out, SCREEN.1 - 34.0)
}

/// Whether a run's chooser draws cards: `--launcher-list` asks for the list for
/// one run, `[launcher] style = "list"` for every run.
#[must_use]
pub fn wants_cards(list_flag: bool, style: crate::settings::launcher::LauncherStyle) -> bool {
    !list_flag && style == crate::settings::launcher::LauncherStyle::Cards
}

/// What the stage draws: the cards, or [`draw_list`]'s list. `sheet` is the one
/// [`art`] builds, which the list needs none of. The not-found text and the
/// disc-key prompt are the list's either way.
#[must_use]
pub fn draw(launcher: &Launcher, sheet: &oag_hud::sprite::Sheet) -> Vec<Draw> {
    if launcher.is_cards() && launcher.entry().is_none() && launcher.notice().is_none() {
        // Under the heading: the foot of the screen is the captions'.
        let mut out = launcher.draw_cards(sheet);
        launcher.draw_cancel(&mut out);
        return with_drop_note(launcher, out, 24.0);
    }
    draw_list(launcher)
}

/// `out` with the note a file being dragged over the window gets, at `y`.
fn with_drop_note(launcher: &Launcher, mut out: Vec<Draw>, y: f32) -> Vec<Draw> {
    if launcher.hovering {
        out.push(text(
            if y < SCREEN.1 / 2.0 {
                SCREEN.0 / 2.0
            } else {
                MARGIN
            },
            y,
            1.0,
            SELECTED,
            "DROP THE FILE TO USE IT",
        ));
    }
    out
}

fn list_draw(launcher: &Launcher) -> Vec<Draw> {
    if let Some(entry) = launcher.entry() {
        return entry.draw();
    }
    let mut out = vec![Draw::Fill {
        rect: [0.0, 0.0, SCREEN.0, SCREEN.1],
        color: BACKDROP,
    }];

    out.push(text(MARGIN, 24.0, 1.0, HEADING, "OPENANTIGRAV"));
    if let Some(notice) = launcher.notice() {
        out.push(text(
            MARGIN,
            40.0,
            1.0,
            UNAVAILABLE_COLOUR,
            "NO DISC IMAGE FOUND",
        ));
        for (index, line) in notice.iter().enumerate() {
            out.push(text(
                MARGIN,
                FIRST_ROW + index as f32 * ROW,
                1.0,
                TEXT,
                line,
            ));
        }
        return out;
    }
    out.push(text(MARGIN, 40.0, 1.0, DIM, "SELECT A DISC IMAGE"));

    for (index, row) in launcher.rows().iter().enumerate() {
        let y = FIRST_ROW + index as f32 * ROW;
        let selected = index == launcher.cursor() && row.is_selectable();
        let colour = if !row.is_selectable() {
            UNAVAILABLE_COLOUR
        } else if selected {
            SELECTED
        } else {
            TEXT
        };

        if selected {
            out.push(Draw::Fill {
                rect: [MARGIN - 4.0, y - 2.0, SCREEN.0 - MARGIN * 2.0 + 8.0, ROW],
                color: HIGHLIGHT,
            });
        }

        out.push(text(MARGIN, y, 1.0, colour, &launcher.row_title(row)));
        out.push(text(TITLE_COLUMN, y, 1.0, colour, &row.provenance()));
        out.push(text(NAME_COLUMN, y, 1.0, colour, &row.name));
    }

    // Why each unlistenable row will not open, under the list rather than on
    // it: they are sentences, the rows are a table, and the rows the cursor
    // cannot reach are the ones a player most needs a sentence for. One line
    // each, because two encrypted images have two different names.
    let mut note = FIRST_ROW + (launcher.rows().len() as f32 + 1.0) * ROW;
    for row in launcher.rows() {
        let why = match &row.state {
            State::Unavailable(why) => why.as_str(),
            State::NeedsKey => "ENCRYPTED - PRESS X TO ENTER THE DISC KEY",
            State::Playable(_) => continue,
            State::NeedsUnpack { .. } | State::Refused(_) => {
                for line in launcher.package_lines(row) {
                    out.push(text(MARGIN, note, 1.0, UNAVAILABLE_COLOUR, &line));
                    note += ROW;
                }
                continue;
            }
        };
        out.push(text(
            MARGIN,
            note,
            1.0,
            UNAVAILABLE_COLOUR,
            &format!("{}: {why}", row.name),
        ));
        note += ROW;
    }

    // Always drawn, and at the bottom rather than after the notes: the keys are
    // what a player needs on the first frame, and a screen where they vanish as
    // soon as something is wrong is a screen that helps least when it matters.
    out.push(text(
        MARGIN,
        SCREEN.1 - 20.0,
        1.0,
        DIM,
        &oag_ui::hints::line_text(&hint_entries()),
    ));

    // The build's own short commit hash and commit date, bottom right - `env!` reads
    // `oag_net::GIT_HASH`, set at compile time by `oag-net`'s `build.rs`. This is the one
    // screen every build shows before anything else can go wrong, which
    // makes it the answer to "which build is this" for a bug report or a
    // Deck deploy that isn't finding what a newer commit should have fixed.
    out.push(Draw::Text {
        x: SCREEN.0 - MARGIN,
        y: SCREEN.1 - 20.0,
        scale: 1.0,
        color: DIM,
        border: None,
        align: Align::Right,
        text: build_label(),
        wrap_width: None,
    });

    out
}

/// The hash, then the commit's date when the build knows it.
fn build_label() -> String {
    if oag_net::BUILD_DATE.is_empty() {
        oag_net::GIT_HASH.to_string()
    } else {
        format!("{} {}", oag_net::GIT_HASH, oag_net::BUILD_DATE)
    }
}

/// Which row a point is over: the band [`draw_list`] highlights the
/// selected row with, from `FIRST_ROW` down at `ROW` a step and the
/// margin's width across.
fn row_at(at: (f32, f32), count: usize) -> Option<usize> {
    oag_ui::pointer::row_at(
        at,
        MARGIN - 4.0,
        SCREEN.0 - MARGIN * 2.0 + 8.0,
        FIRST_ROW - 2.0,
        ROW,
        count,
    )
}

/// One line of text, left aligned, with no border.
fn text(x: f32, y: f32, scale: f32, color: [f32; 4], body: &str) -> Draw {
    Draw::Text {
        x,
        y,
        scale,
        color,
        border: None,
        align: Align::Left,
        text: body.to_string(),
        wrap_width: None,
    }
}

/// Where the list starts, and how far apart its rows are.
const MARGIN: f32 = 16.0;
const FIRST_ROW: f32 = 64.0;
const ROW: f32 = 14.0;
/// Where the platform-and-serial column starts, and the file name after it.
///
/// **Wide enough for `oag_omega::TITLE.name`**, the longest of the five at 25
/// characters (150 units in the engine's own 5x7 face) against Wipeout HD's
/// 10 - `title_and_provenance_columns_do_not_overlap_their_neighbour` in this
/// module's tests is what caught the overlap a narrower column left when
/// Omega's row first landed here, and what would catch it again.
const TITLE_COLUMN: f32 = 176.0;
const NAME_COLUMN: f32 = 280.0;

const BACKDROP: [f32; 4] = [0.02, 0.03, 0.06, 1.0];
const HIGHLIGHT: [f32; 4] = [0.16, 0.36, 0.62, 1.0];
const HEADING: [f32; 4] = [0.92, 0.95, 1.0, 1.0];
const TEXT: [f32; 4] = [0.72, 0.78, 0.86, 1.0];
const SELECTED: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const DIM: [f32; 4] = [0.48, 0.53, 0.60, 1.0];
const UNAVAILABLE_COLOUR: [f32; 4] = [0.55, 0.36, 0.36, 1.0];

/// The largest file taken for a disc key when dropped: a key is 16 bytes, or
/// 32 hex digits and a line ending. Anything bigger is a disc image.
const KEY_FILE_MAX: u64 = 256;

/// How tall a footer hint is: the engine's own 5x7 face is 7 rows at scale 1, and a row of
/// the list is [`ROW`].
const HINT_HEIGHT: f32 = ROW;

/// The list's footer keys: ENTER and X start the row under the cursor (the cross), ESCAPE quits.
fn hint_entries() -> Vec<Entry> {
    vec![
        Entry::new(None, "UP/DOWN CHOOSE"),
        Entry::button(Button::Cross, "ENTER OR X START").after("   "),
        Entry::new(Some(Press::Escape), "ESCAPE QUIT").after("   "),
    ]
}

/// The key hints [`draw_list`] puts on screen: the footer's, or the disc-key prompt's.
#[must_use]
pub fn hints(launcher: &Launcher) -> Vec<Hint> {
    if let Some(entry) = launcher.entry() {
        return entry.hints();
    }
    if launcher.notice().is_some() {
        return Vec::new();
    }
    let entries = launcher.card_hint_entries().unwrap_or_else(hint_entries);
    let steam = launcher
        .steam_hint()
        .filter(|_| !launcher.steam_message_shown());
    let mut lines = vec![Line {
        entries: &entries,
        x: MARGIN,
        y: SCREEN.1 - 20.0,
        align: Align::Left,
        height: HINT_HEIGHT,
    }];
    if let Some(steam) = &steam {
        lines.push(Line {
            entries: steam,
            x: SCREEN.0 - MARGIN,
            y: 24.0,
            align: Align::Right,
            height: HINT_HEIGHT,
        });
    }
    oag_ui::hints::legend(oag_ui::font::builtin(), 1.0, &lines)
}

#[cfg(test)]
mod tests;
