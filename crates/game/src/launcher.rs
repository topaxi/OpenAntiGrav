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

use oag_disc::{DiscImage, Platform, Ps3State};
use oag_gameplay::input::{Button, Input};
use oag_title::Title;

use oag_ui::frontend::{Align, Draw};
use oag_ui::hints::{Entry, Hint, Line, Press};

use oag_display::space::SCREEN;

mod add;
pub mod dialog;
pub use add::{
    Added, Checked, Folders, Kind, Update, Verdict, drops_files, name_verdict, placed_names,
    settle_packs, trouble_reason, updates_beside, verdict,
};
pub mod art;
pub(crate) mod backdrop;
pub mod cards;
pub mod package;
pub mod route;
pub mod steam;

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
    /// It did not open. The string is for the player, and names the fix when
    /// there is one to name.
    Unavailable(String),
    /// A `.vpk` whose compressed game archives have to be indexed once.
    /// Selecting the row does it ([`package`]).
    NeedsIndex {
        /// Inflated bytes to pass over.
        bytes: u64,
        /// Why the last try stopped.
        failed: Option<package::IndexFailure>,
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
            State::Unavailable(_) | State::NeedsIndex { .. } | State::Refused(_) => None,
        }
    }

    /// Whether the cursor may land on this row: it plays, or it can be
    /// unlocked from here.
    #[must_use]
    pub fn is_selectable(&self) -> bool {
        matches!(self.state, State::Playable(_) | State::NeedsIndex { .. })
    }

    /// The title's name, or the reason it has none.
    #[must_use]
    pub fn title(&self) -> &str {
        match &self.state {
            State::Playable(title) => title.name,
            State::Unavailable(_) | State::Refused(_) => UNAVAILABLE,
            State::NeedsIndex { .. } => NEEDS_INDEX,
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
const NEEDS_INDEX: &str = "NEEDS PREPARING";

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
/// or stall: a `.vpk` that is refused or still has to be indexed, or an
/// encrypted PS3 disc (refused by name).
#[must_use]
pub fn needs_screen(source: &str) -> bool {
    if oag_source::title::is_vpk(source) {
        // The directories and a few bytes, not a mount: a file that passes and
        // still does not boot reaches the chooser from the boot's own failure.
        return !matches!(
            oag_disc::vpk::check(Path::new(source)),
            Ok(checked) if checked.index == 0
        );
    }
    is_encrypted_ps3(source)
}

/// Whether a run that named no source shows the chooser over these rows: with a
/// choice to make, when asked to (`forced`), and **always** when the one row
/// there is cannot be booted, since booting it would end the run before any
/// window. No rows is not a chooser; the not-found screen says that.
#[must_use]
pub fn shows_chooser(rows: &[Candidate], forced: bool) -> bool {
    rows.len() > 1 || (forced && !rows.is_empty()) || rows.iter().any(|row| !row.is_playable())
}

/// Whether `source` is an encrypted PS3 image, which a stated source gets the
/// chooser's refusal for instead of a bare error.
///
/// Cheap by design: one open, which reads sector 0 and, only for an image that
/// declares encrypted regions, checks the oracle.
#[must_use]
pub fn is_encrypted_ps3(source: &str) -> bool {
    DiscImage::open(source).is_ok_and(|disc| disc.ps3_state() == Ps3State::Encrypted)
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
    let mut encrypted = false;
    let info = DiscImage::open(path)
        .and_then(|mut disc| {
            encrypted = disc.ps3_state() == Ps3State::Encrypted;
            disc.identify()
        })
        .ok();
    let platform = info
        .as_ref()
        .map_or(Platform::Unknown, |info| info.platform);
    let serial = info.and_then(|info| info.serial);

    let state = match oag_source::title::identify(&source) {
        Some(title) => State::Playable(title),
        None if encrypted => State::Refused(package::Refusal::Encrypted),
        None => State::Unavailable(why_not()),
    };

    Candidate {
        source,
        name,
        platform,
        serial,
        state,
    }
}

/// What to tell a player about a source that would not open: the honest short
/// answer rather than a guess. A source can fail to open for reasons this cannot
/// see - a truncated dump, a disc from a title nothing here knows - and naming
/// one of them would be inventing a diagnosis.
///
/// **Short enough to draw**: the screen is 480 units wide in the engine's own
/// 5x7 face and a line that runs off the right edge tells a player less than a
/// shorter one that fits. `fits_on_screen` in this module's tests is what keeps
/// that true.
fn why_not() -> String {
    "no archives this engine recognises".to_string()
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
        State::Refused(_) | State::NeedsIndex { .. } => {
            let lines = Launcher::new(Vec::new()).package_lines(row);
            return Some(
                lines
                    .iter()
                    .map(|line| line.trim())
                    .collect::<Vec<_>>()
                    .join(" "),
            );
        }
        State::Playable(_) => return None,
    };
    Some(format!("{} will not open: {why}", row.name))
}

/// The chooser: a list of candidates and a cursor over the playable ones.
#[derive(Debug)]
pub struct Launcher {
    rows: Vec<Candidate>,
    cursor: usize,
    /// What to say instead of a list when there is no disc image to list, from
    /// [`Self::not_found`]. `None` for an ordinary chooser.
    notice: Option<Vec<String>>,
    /// A file is being dragged over the window, not yet dropped.
    hovering: bool,
    /// The pointer rests on the version in the corner.
    build_hovered: bool,
    /// The card view's state, `None` for the list.
    cards: Option<cards::Cards>,
    /// The `.vpk` indexing and its words.
    indexes: package::Indexes,
    /// The Steam action, `None` where there is no Steam.
    steam: Option<steam::SteamUi>,
    /// Adding a game: the first screen, a picked or dropped file, the copy.
    add: add::Add,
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
            hovering: false,
            build_hovered: false,
            cards: None,
            steam: None,
            indexes: package::Indexes::default(),
            add: add::Add::new(),
        }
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
            hovering: false,
            build_hovered: false,
            cards: None,
            steam: None,
            indexes: package::Indexes::default(),
            add: add::Add::new(),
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
    pub(crate) fn has_selectable(&self) -> bool {
        self.rows.iter().any(Candidate::is_selectable)
    }

    /// Whether a file is being dragged over the window, for the screen to say
    /// it will be used.
    pub fn set_hovering(&mut self, hovering: bool) {
        self.hovering = hovering;
    }

    /// Moves and selects, returning the source picked when one is.
    ///
    /// Edges are consumed the way [`oag_ui::menu::Menu::update`] consumes them,
    /// and for the same reason: one press is one press whichever device saw it,
    /// and a held key must not walk the list.
    pub fn update(&mut self, input: &mut Input, back: Button) -> Option<String> {
        if let Some(cards) = &mut self.cards {
            cards.clock.step();
        }
        let picked = self.update_screen(input, back);
        self.follow_clock();
        picked
    }

    fn update_screen(&mut self, input: &mut Input, back: Button) -> Option<String> {
        if self.add_screen() {
            return self.update_add(input, back);
        }
        if self.indexing().is_some() {
            // Nothing else moves while the archive is written out.
            if input.take(back) {
                self.cancel_index();
            }
            return None;
        }
        if self.update_add_button(input) {
            return None;
        }
        if self.is_cards() {
            return self.update_cards(input);
        }
        if input.take(Button::Down)
            && !(self.cursor_is_last_selectable() && self.reach_add_button())
        {
            self.step(1);
        }
        if input.take(Button::Up) {
            self.step(-1);
        }

        let confirmed = input.take(Button::Cross) | input.take(Button::Start);
        if confirmed {
            if self.request_index() {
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
        self.build_hovered = pointer
            .at
            .is_some_and(|at| cards::inside(at, self.build_target()));
        let picked = self.pointer_screen(pointer);
        self.follow_clock();
        picked
    }

    fn pointer_screen(&mut self, pointer: &oag_ui::pointer::Pointer) -> Option<String> {
        if pointer.is_idle() {
            return None;
        }
        if self.add_screen() {
            return self.pointer_add(pointer);
        }
        if let Some([x, y, w, h]) = self.cancel_target() {
            let hit = pointer
                .at
                .is_some_and(|(px, py)| px >= x && px < x + w && py >= y && py < y + h);
            if pointer.clicked && hit {
                self.cancel_index();
            }
            return None;
        }
        let open = self.open_card();
        if self.pointer_add_button(pointer) {
            return None;
        }
        if self.is_cards() {
            return self.pointer_cards(pointer, open);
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
            if self.request_index() {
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

/// Removes what a killed or crashed add left behind: the half copies in the staging folder of the
/// games, DLC and mods folders. Run once at start, before they are read.
pub fn clean_leftovers(folders: &Folders) {
    for folder in [&folders.games, &folders.dlc, &folders.mods] {
        if !folder.as_os_str().is_empty() {
            oag_install::clean_leftovers(folder);
        }
    }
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
    if launcher.add_screen() {
        return with_drop_note(launcher, launcher.draw_add(), SCREEN.1 - 34.0);
    }
    let mut out = list_draw(launcher);
    launcher.draw_cancel(&mut out);
    launcher.draw_add_button(&mut out);
    with_drop_note(launcher, out, SCREEN.1 - 34.0)
}

/// Whether a run's chooser draws cards: `--launcher-list` asks for the list for
/// one run, `[launcher] style = "list"` for every run.
#[must_use]
pub fn wants_cards(list_flag: bool, style: crate::settings::launcher::LauncherStyle) -> bool {
    !list_flag && style != crate::settings::launcher::LauncherStyle::List
}

/// What the stage draws: the cards, or [`draw_list`]'s list. `sheet` is the one
/// [`art`] builds, which the list needs none of. The not-found text is the
/// list's either way.
#[must_use]
pub fn draw(launcher: &Launcher, sheet: &oag_hud::sprite::Sheet) -> Vec<Draw> {
    if launcher.add_screen() {
        return draw_list(launcher);
    }
    if let Some(out) = route::draw(launcher, sheet) {
        return out;
    }
    if launcher.is_cards() && launcher.notice().is_none() {
        // Under the heading: the foot of the screen is the captions'.
        let mut out = launcher.draw_cards(sheet);
        launcher.draw_cancel(&mut out);
        launcher.draw_add_button(&mut out);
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
            &launcher.indexes.words.say("OAG_ADD_DROP_NOTE"),
        ));
    }
    out
}

fn list_draw(launcher: &Launcher) -> Vec<Draw> {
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
    let words = &launcher.indexes.words;
    out.push(text(
        MARGIN,
        40.0,
        1.0,
        DIM,
        &words.say("OAG_LAUNCHER_SELECT_IMAGE"),
    ));

    for (index, row) in launcher.rows().iter().enumerate() {
        let y = FIRST_ROW + index as f32 * ROW;
        let selected =
            index == launcher.cursor() && row.is_selectable() && !launcher.add_button_focused();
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
            State::Playable(_) => continue,
            State::NeedsIndex { .. } | State::Refused(_) => {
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
        &oag_ui::hints::line_text(&hint_entries(words)),
    ));

    // Bottom right: the one screen every build shows before anything else can go wrong, which
    // makes it the answer to "which build is this" for a bug report.
    out.push(Draw::Text {
        x: SCREEN.0 - MARGIN,
        y: SCREEN.1 - 20.0,
        scale: 1.0,
        color: DIM,
        border: None,
        align: Align::Right,
        text: launcher.build_text(),
        wrap_width: None,
    });

    out
}

/// Which build this is: a release's version, or its commit under the pointer; any other build's
/// commit and its date.
fn build_label(release: &str, hash: &str, date: &str, hovered: bool) -> String {
    match (release.is_empty(), hovered) {
        (false, false) => release.to_string(),
        (false, true) => hash.to_string(),
        (true, _) if date.is_empty() => hash.to_string(),
        (true, _) => format!("{hash} {date}"),
    }
}

impl Launcher {
    /// What the corner says: under the pointer, a release's commit in the version's place.
    fn build_text(&self) -> String {
        build_label(
            oag_net::RELEASE_VERSION,
            oag_net::GIT_HASH,
            oag_net::BUILD_DATE,
            self.build_hovered,
        )
    }

    /// The letters kept free for [`Self::build_text`]: its longer form, so that nothing beside
    /// it moves when the pointer changes it.
    fn build_letters(&self) -> usize {
        [false, true]
            .map(|hovered| {
                build_label(
                    oag_net::RELEASE_VERSION,
                    oag_net::GIT_HASH,
                    oag_net::BUILD_DATE,
                    hovered,
                )
                .chars()
                .count()
            })
            .into_iter()
            .max()
            .unwrap_or_default()
    }

    /// The corner's text as a target, a little larger than its letters.
    fn build_target(&self) -> [f32; 4] {
        if let Some(rect) = self.route_build_target() {
            return rect;
        }
        let y = if self.is_cards() {
            12.0
        } else {
            SCREEN.1 - 20.0
        };
        let width = self.build_letters() as f32 * BUILD_ADVANCE;
        [SCREEN.0 - MARGIN - width, y - 3.0, width + 3.0, 14.0]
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
/// About a letter's width in the corner's text, for its target alone.
const BUILD_ADVANCE: f32 = 6.0;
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

/// How tall a footer hint is: the engine's own 5x7 face is 7 rows at scale 1, and a row of
/// the list is [`ROW`].
const HINT_HEIGHT: f32 = ROW;

/// The list's footer keys: ENTER and X start the row under the cursor (the cross), ESCAPE quits.
fn hint_entries(words: &package::Words) -> Vec<Entry> {
    vec![
        Entry::new(None, words.say("OAG_LAUNCHER_UP_DOWN")),
        Entry::button(Button::Cross, words.say("OAG_LAUNCHER_START")).after("   "),
        Entry::new(Some(Press::Escape), words.say("OAG_LAUNCHER_QUIT")).after("   "),
    ]
}

/// The key hints [`draw_list`] puts on screen: the footer's.
#[must_use]
pub fn hints(launcher: &Launcher) -> Vec<Hint> {
    if launcher.notice().is_some() || launcher.add_screen() {
        return Vec::new();
    }
    let entries = launcher
        .card_hint_entries()
        .unwrap_or_else(|| hint_entries(&launcher.indexes.words));
    let steam = launcher
        .steam_hint()
        .filter(|_| !launcher.steam_message_shown());
    let place = |x, y, align, scale| route::HintLine { x, y, align, scale };
    let (footer, offer) = match launcher.route_screen() {
        Some((_, layout)) => (layout.footer, layout.steam),
        None => (
            place(MARGIN, SCREEN.1 - 20.0, Align::Left, 1.0),
            place(SCREEN.0 - MARGIN, 24.0, Align::Right, 1.0),
        ),
    };
    let lines = [
        (Some(entries.as_slice()), footer),
        (steam.as_deref(), offer),
    ];
    lines
        .into_iter()
        .filter_map(|(entries, at)| {
            let line = Line {
                entries: entries?,
                x: at.x,
                y: at.y,
                align: at.align,
                height: HINT_HEIGHT * at.scale,
            };
            Some(oag_ui::hints::legend(
                oag_ui::font::builtin(),
                at.scale,
                &[line],
            ))
        })
        .flatten()
        .collect()
}

#[cfg(test)]
mod tests;
