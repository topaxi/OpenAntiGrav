//! The chooser shown when a run names no disc image and this machine has more
//! than one.
//!
//! [`crate::source`] has always been able to find *an* image; what it could not
//! do is admit there were others. On a machine holding several pressings the
//! first one on the search path won and the rest were invisible, reachable only
//! by naming a path on the command line. This module is the other half:
//! `source::candidates` lists every image, [`survey`] says what each one
//! actually is, and [`Launcher`] is the desktop's chooser: the shared
//! [`Chooser`] with adding files and finding images around it.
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

use oag_ui::frontend::Draw;
use oag_ui::hints::Hint;
use oag_ui_screens::shell::launcher::{
    Build, Candidate, Chooser, State, cards, depth, package, route, steam,
};

pub(crate) mod add;
pub mod dialog;
pub use add::{
    Added, Checked, Choice, Choices, CopyRequest, Folders, Kind, Unteamed, Update, Verdict,
    drops_files, into_team, name_verdict, offer_downloadable, placed_names, settle_packs,
    settle_skins, trouble_reason, updates_beside, verdict, with_info,
};
pub mod art;
pub(crate) mod backdrop;
pub mod vpk;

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
        return vpk::examine(source, name);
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

/// The desktop's chooser: the shared [`Chooser`] with the files it can add.
#[derive(Debug)]
pub struct Launcher {
    chooser: Chooser,
    /// Adding a game: the first screen, a picked or dropped file, the copy.
    add: add::Add,
}

impl std::ops::Deref for Launcher {
    type Target = Chooser;

    fn deref(&self) -> &Chooser {
        &self.chooser
    }
}

impl std::ops::DerefMut for Launcher {
    fn deref_mut(&mut self) -> &mut Chooser {
        &mut self.chooser
    }
}

/// This build, as the chooser's corner names it.
pub(crate) const BUILD: Build = Build {
    release: oag_net::RELEASE_VERSION,
    hash: oag_net::GIT_HASH,
    date: oag_net::BUILD_DATE,
};

impl Launcher {
    fn around(chooser: Chooser) -> Self {
        let chooser = chooser.with_build(BUILD);
        // A system with no file window offers no ADD button.
        let chooser = if cfg!(not(any(target_arch = "wasm32", target_os = "ios"))) {
            chooser.with_add_button("OAG_ADD_BUTTON_ADD")
        } else {
            chooser
        };
        Self {
            chooser,
            add: add::Add::new(),
        }
    }

    /// A chooser over `rows`, see [`Chooser::new`].
    #[must_use]
    pub fn new(rows: Vec<Candidate>) -> Self {
        Self::around(Chooser::new(rows))
    }

    /// The screen that says why there is nothing to choose, see [`Chooser::not_found`].
    #[must_use]
    pub fn not_found(notice: Vec<String>) -> Self {
        Self::around(Chooser::not_found(notice))
    }

    /// The launcher's words in `table`'s language.
    #[must_use]
    pub fn with_strings(mut self, table: oag_ui::language::StringTable) -> Self {
        self.chooser = self.chooser.with_strings(table);
        self
    }

    /// [`Chooser::with_cards`].
    #[must_use]
    pub fn with_cards(
        mut self,
        words: cards::Words,
        remembered: std::collections::BTreeMap<String, String>,
    ) -> Self {
        self.chooser = self.chooser.with_cards(words, remembered);
        self
    }

    /// [`Chooser::with_route`].
    #[must_use]
    pub fn with_route(mut self, on: bool) -> Self {
        self.chooser = self.chooser.with_route(on);
        self
    }

    /// [`Chooser::with_steam`].
    #[must_use]
    pub fn with_steam(
        mut self,
        words: steam::Words,
        registered: std::collections::BTreeSet<String>,
    ) -> Self {
        self.chooser = self.chooser.with_steam(words, registered);
        self
    }

    /// One tick: the add flow's screen takes it where it is up, else [`Chooser::update`].
    pub fn update(&mut self, input: &mut Input, back: Button) -> Option<String> {
        if !self.add_screen() {
            return self.chooser.update(input, back);
        }
        self.chooser.tick_clock();
        let picked = self.update_add(input, back);
        let over = self.add_screen().then(|| self.add_title());
        self.chooser.follow_clock(over);
        picked
    }

    /// The same tick's pointer, on the same terms.
    pub fn pointer(&mut self, pointer: &oag_ui::pointer::Pointer) -> Option<String> {
        if !self.add_screen() {
            return self.chooser.pointer(pointer);
        }
        self.chooser.hover_build(pointer);
        let picked = if pointer.is_idle() {
            None
        } else {
            self.pointer_add(pointer)
        };
        let over = self.add_screen().then(|| self.add_title());
        self.chooser.follow_clock(over);
        picked
    }

    /// The add button's label while the cursor of keys and pad is on it: what a script reads.
    #[must_use]
    pub fn add_button_focus(&self) -> Option<String> {
        (!self.add_screen())
            .then(|| self.chooser.add_button_focus())
            .flatten()
    }

    /// The card look's view and layout, `None` when another screen draws.
    #[must_use]
    pub fn route_screen(&self) -> Option<(route::View, route::Layout)> {
        (!self.add_screen())
            .then(|| self.chooser.route_screen())
            .flatten()
    }
}

/// The list's draw list, or the add flow's where that is up.
#[must_use]
pub fn draw_list(launcher: &Launcher) -> Vec<Draw> {
    let sheet = oag_hud::sprite::Sheet::default();
    if launcher.add_screen() {
        return launcher.with_drop_note(launcher.draw_add(&sheet), &sheet);
    }
    launcher.chooser.draw_list()
}

/// What the stage draws: the cards or the list ([`Chooser::draw`]), or the add flow's screen.
/// `sheet` is the one [`art`] builds, which the list needs none of.
#[must_use]
pub fn draw(launcher: &Launcher, sheet: &oag_hud::sprite::Sheet) -> Vec<Draw> {
    draw_layered(launcher, sheet).0
}

/// [`draw`] with the draws that stand in front of the screen in stereo 3D: none of the add
/// flow's screen, which lies on it.
#[must_use]
pub fn draw_layered(
    launcher: &Launcher,
    sheet: &oag_hud::sprite::Sheet,
) -> (Vec<Draw>, Vec<depth::Layer>) {
    if launcher.add_screen() {
        let list = launcher.with_drop_note(launcher.draw_add(sheet), sheet);
        return (list, Vec::new());
    }
    launcher.chooser.draw_layered(sheet)
}

/// The key hints [`draw_list`] puts on screen.
#[must_use]
pub fn hints(launcher: &Launcher) -> Vec<Hint> {
    if launcher.add_screen() {
        return Vec::new();
    }
    launcher.chooser.hints()
}

/// Whether a run's chooser draws cards: `--launcher-list` asks for the list for
/// one run, `[launcher] style = "list"` for every run.
#[must_use]
pub fn wants_cards(list_flag: bool, style: crate::settings::launcher::LauncherStyle) -> bool {
    !list_flag && style != crate::settings::launcher::LauncherStyle::List
}

#[cfg(test)]
mod tests;
