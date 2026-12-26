//! Adding a game from the chooser's first screen or a dropped file
//! (`docs/ui/launcher.md`, "Adding a game").
//!
//! The screen walks one path: ask (the file's name, what it costs, copy or move), work (progress,
//! cancel), report. Everything that reads or writes a file runs on a worker the stage starts
//! (`crate::app::launcher_stage`); this module is the state those workers are asked from and
//! answer into, and what is drawn for each step. The copy itself is `oag_install`.

use std::path::{Path, PathBuf};

use oag_gameplay::input::{Button, Input};
use oag_install::{Mode, Plan};
use oag_mobile::documents::Trouble;
use oag_ui::frontend::Draw;
use oag_ui::pointer::Pointer;

use oag_ui_screens::shell::launcher::button::HEIGHT;

use super::{Candidate, Launcher, State};
use oag_hud::sprite::Sheet;
use oag_ui_screens::shell::launcher::ROW;
use oag_ui_screens::shell::launcher::page::{self, LEFT, TITLE_LETTERS};

/// Between a button and the note under it.
const NOTE_GAP: f32 = 4.0;

mod packs;
pub(crate) mod recognise;
mod shared;
mod skin;
mod team;
mod update;
pub use packs::{placed_names, settle_packs};
pub use recognise::Folders;
pub use skin::{into_team, offer_downloadable, settle as settle_skins, with_info};
#[cfg(test)]
pub(crate) use team::SkinGame;
pub use team::{Choice, Choices, Unteamed};
pub use update::{Update, updates_beside};

/// What a file added from the chooser is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A game: a disc image, a package, with its update.
    Game,
    /// A DLC pack for Pulse or Pure.
    Dlc,
    /// A mod or a texture pack.
    Mod,
    /// A player skin, or a zip of them.
    Skin,
    /// Several player skins added at once.
    Skins,
}

/// What a file is, judged before anything is copied.
#[derive(Debug, Clone)]
pub enum Verdict {
    /// A game, or the companion of one.
    Game {
        /// What to call it on the screen: the title's name, else the file's.
        name: String,
    },
    /// A DLC pack.
    Dlc {
        /// The file's name.
        name: String,
        /// The game it is for.
        game: &'static str,
        /// Whether that game is among the chooser's rows.
        installed: bool,
        /// Whether it goes beside the game (a Vita DLC `.vpk`) and not in the DLC folder.
        in_games: bool,
    },
    /// A mod, or a texture pack.
    Mod {
        /// The name its manifest gives it.
        name: String,
        /// Whether it is a texture pack.
        texture_pack: bool,
        /// Whether it carries code the extension host runs.
        code: bool,
    },
    /// A player skin, or a zip of them.
    Skin {
        /// What the skin is called, or the zip's file name.
        name: String,
        /// How many files were picked.
        count: usize,
        /// The team they are all for, as Ship Select shows it. `None` for a zip or several
        /// teams.
        team: Option<String>,
        /// Where it goes, under the skins folder.
        folder: PathBuf,
    },
    /// Skins that name no team: the player is asked before anything is copied.
    Unteamed(Vec<Unteamed>),
    /// Not one, and the reason in the launcher's own words.
    Refused(Vec<String>),
}

impl Verdict {
    /// The folder this kind of file goes in, `None` for a refusal.
    #[must_use]
    pub fn kind(&self) -> Option<Kind> {
        match self {
            Self::Game { .. } => Some(Kind::Game),
            Self::Dlc { in_games, .. } => Some(if *in_games { Kind::Game } else { Kind::Dlc }),
            Self::Mod { .. } => Some(Kind::Mod),
            Self::Skin { .. } => Some(Kind::Skin),
            Self::Unteamed(_) | Self::Refused(_) => None,
        }
    }

    /// What the question says about the file besides its name.
    #[must_use]
    pub fn notes(&self, words: &super::package::Words) -> Vec<String> {
        match self {
            Self::Game { .. } | Self::Unteamed(_) | Self::Refused(_) => Vec::new(),
            Self::Dlc {
                game, installed, ..
            } => {
                let mut lines = vec![words.say("OAG_ADD_KIND_DLC").replace("{game}", game)];
                if !installed {
                    lines.push(words.say("OAG_ADD_DLC_NO_GAME").replace("{game}", game));
                }
                lines
            }
            Self::Skin { team, .. } => vec![match team {
                Some(team) => words.say("OAG_ADD_KIND_SKIN").replace("{team}", team),
                None => words.say("OAG_ADD_KIND_SKINS"),
            }],
            Self::Mod {
                texture_pack, code, ..
            } => vec![words.say(if *texture_pack {
                "OAG_ADD_KIND_PACK"
            } else if *code {
                "OAG_ADD_KIND_MOD_CODE"
            } else {
                "OAG_ADD_KIND_MOD"
            })],
        }
    }

    /// What to call it on the screen.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Game { name }
            | Self::Dlc { name, .. }
            | Self::Mod { name, .. }
            | Self::Skin { name, .. } => name,
            Self::Unteamed(_) | Self::Refused(_) => "",
        }
    }
}

/// The extensions a file the chooser adds has: a game's, a file manager's `.zip` of one, and a
/// mod's own.
const KINDS: [&str; 6] = ["chd", "iso", "vpk", "zip", "pkg", "oagmod"];

/// A picture is no game, but a skin may be picked as a document.
const PICTURE: &str = "png";

/// Refuses by name alone: the reason when one of `names` is not a kind of file a game comes in.
/// For a document, whose bytes cannot be read before a copy; the copy is judged whole afterwards.
#[must_use]
pub fn name_verdict(names: &[String], words: &super::package::Words) -> Option<Vec<String>> {
    names.iter().find_map(|name| {
        let kind = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
        (!kind
            .as_deref()
            .is_some_and(|k| KINDS.contains(&k) || k == PICTURE))
        .then(|| not_a_game(name, words))
    })
}

/// Judges `files` as one batch: a mod, a skin or a DLC pack by its content, else a game, where an Omega
/// update `.pkg` is fine beside its game or when the games folder `target` already holds it.
/// `installed` names the games the chooser lists, `chosen` the team picked for a skin that names
/// none.
///
/// Reads the files' headers, so: a worker.
#[must_use]
pub fn verdict(
    files: &[PathBuf],
    target: &Path,
    installed: &[String],
    words: &super::package::Words,
    chosen: &Choices,
) -> Verdict {
    let mut found = Vec::new();
    // A skin's info file is judged with its picture.
    let files: Vec<PathBuf> = files
        .iter()
        .filter(|f| !skin::is_info_of(f, files))
        .cloned()
        .collect();
    // A Vita package is a zip too: the game reader names it first.
    for file in files.iter().filter(|f| !oag_disc::vpk::is_package(f)) {
        match recognise::extra(file, installed, words) {
            Some(Ok(extra)) => found.push(match (extra, chosen.get(file)) {
                (recognise::Extra::Nameless(skin), Some(choice)) => {
                    recognise::Extra::teamed(skin, choice)
                }
                (extra, _) => extra,
            }),
            Some(Err(lines)) => return Verdict::Refused(lines),
            None => {}
        }
    }
    if !found.is_empty() {
        return recognise::batch(&files, found, installed, words);
    }
    game_verdict(&files, target, installed, words)
}

fn game_verdict(
    files: &[PathBuf],
    target: &Path,
    installed: &[String],
    words: &super::package::Words,
) -> Verdict {
    let mut name = None;
    let mut companions = 0;
    let mut patches = 0;
    let mut dlc = None;
    for file in files {
        let shown = file
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let kind = file
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase());
        if !kind.as_deref().is_some_and(|k| KINDS.contains(&k)) {
            return Verdict::Refused(not_a_game(&shown, words));
        }
        if let Some(category) = companion_category(file) {
            match recognise::vita_companion(file, &category, installed) {
                Some(Verdict::Dlc {
                    name,
                    game,
                    installed,
                    ..
                }) => {
                    dlc.get_or_insert((name, game, installed));
                }
                _ => patches += 1,
            }
            companions += 1;
            continue;
        }
        if kind.as_deref() == Some("pkg") && !oag_source::source::is_listed_ps4_package(file) {
            if oag_disc::ps4_pkg::category(file).as_deref() == Some("gp") {
                companions += 1;
                continue;
            }
            return Verdict::Refused(not_a_game(&shown, words));
        }
        let row = super::examine(file);
        if row.is_selectable() {
            name.get_or_insert_with(|| game_name(&row));
        } else {
            return Verdict::Refused(refusal_lines(&row, words));
        }
    }
    match name {
        Some(name) => Verdict::Game { name },
        None if patches == 0
            && let Some((name, game, installed)) = dlc =>
        {
            Verdict::Dlc {
                name,
                game,
                installed,
                in_games: true,
            }
        }
        None if companions > 0 && games_folder_holds_package(target) => Verdict::Game {
            name: files
                .first()
                .and_then(|f| f.file_name())
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        },
        None => Verdict::Refused(vec![words.say("OAG_ADD_NEEDS_BASE")]),
    }
}

/// The `CATEGORY` of a Vita package that is a patch (`gp`) or DLC (`ac`), not a game.
fn companion_category(file: &Path) -> Option<String> {
    oag_disc::vpk::is_package(file)
        .then(|| oag_disc::vpk::category(file))
        .flatten()
        .filter(|category| category != "gd")
}

/// Whether the games folder holds a game this update could belong to: an Omega package, or a
/// Vita game that is listed.
fn games_folder_holds_package(target: &Path) -> bool {
    std::fs::read_dir(target)
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| {
            let path = e.path();
            oag_source::source::is_listed_ps4_package(&path)
                || (oag_disc::vpk::is_package(&path)
                    && oag_disc::vpk::category(&path).as_deref() == Some("gd"))
        })
}

fn game_name(row: &Candidate) -> String {
    match &row.state {
        State::Playable(title) => title.name.to_string(),
        _ => row.name.clone(),
    }
}

/// The file's name, then the sentence for a file that is not a game.
fn not_a_game(name: &str, words: &super::package::Words) -> Vec<String> {
    vec![format!("{name}:"), words.say("OAG_ADD_NOT_A_GAME")]
}

fn refusal_lines(row: &Candidate, words: &super::package::Words) -> Vec<String> {
    let lines = super::Chooser::new(Vec::new()).package_lines(row);
    if !lines.is_empty() {
        return lines;
    }
    not_a_game(&row.name, words)
}

/// What the checking worker found.
#[derive(Debug)]
pub enum Checked {
    /// A file ready to ask about.
    Ask {
        /// The files, as the player chose them.
        files: Vec<PathBuf>,
        /// What to call it.
        game: String,
        /// What the add costs.
        plan: Plan,
        /// What it is, besides its name.
        notes: Vec<String>,
        /// The teams picked for skins that name none.
        teams: Choices,
    },
    /// Skins that name no team, asked about first.
    Teams {
        /// The files, as the player chose them.
        files: Vec<PathBuf>,
        pictures: Vec<Unteamed>,
    },
    /// Every file is in the games folder already; these are its rows.
    Already(Vec<Candidate>),
    /// Every file is in the folder its kind goes in already.
    Placed,
    /// Not a game, and why.
    Refused(Vec<String>),
}

/// How the copy worker ended.
#[derive(Debug)]
pub enum Added {
    /// The files are in the games folder; these are their rows.
    Done {
        /// What was added.
        kind: Kind,
        /// The name of the game, DLC or mod.
        game: String,
        /// Its rows: those of a game.
        rows: Vec<Candidate>,
        /// For DLC, the game it is for.
        for_game: Option<&'static str>,
        /// Originals a move could not remove.
        left_behind: Vec<PathBuf>,
        /// An update folder beside the game could not be added with it.
        without_update: bool,
    },
    /// The player stopped it.
    Cancelled,
    /// It failed, in words.
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Add,
    Folder,
    Quit,
    Copy,
    Move,
    Cancel,
    Ok,
    Confirm,
    Play,
    InPlace,
    GamesFolder,
    Forget,
    /// The team, or the game, at this place in the list.
    Pick(usize),
}

impl Action {
    fn id(self) -> &'static str {
        match self {
            Self::Add => "OAG_ADD_BUTTON_ADD",
            Self::Folder => "OAG_ADD_BUTTON_FOLDER",
            Self::Quit => "OAG_ADD_BUTTON_QUIT",
            Self::Copy => "OAG_ADD_BUTTON_COPY",
            Self::Move => "OAG_ADD_BUTTON_MOVE",
            Self::Cancel => "OAG_ADD_BUTTON_CANCEL",
            Self::Ok | Self::Confirm => "OAG_ADD_BUTTON_OK",
            Self::Play => "OAG_ADD_BUTTON_OK",
            Self::InPlace => "OAG_ADD_BUTTON_IN_PLACE",
            Self::GamesFolder => "OAG_ADD_BUTTON_GAMES_FOLDER",
            Self::Forget => "OAG_SHARED_REMOVE",
            // Its words are a team's or a game's name.
            Self::Pick(_) => "",
        }
    }
}

#[derive(Debug)]
enum Step {
    /// Nothing under way: the first screen when there is no game, else the chooser.
    Idle,
    /// The system's file window is open.
    Picking,
    /// Which to add: files, or a folder of games.
    Choose,
    /// A gone game's row was picked.
    Gone { key: String },
    /// A worker is judging the files.
    Checking,
    /// Waiting for the player's choice.
    Ask {
        files: Vec<PathBuf>,
        game: String,
        plan: Plan,
        notes: Vec<String>,
        /// The teams picked for skins that name none.
        teams: Choices,
    },
    /// The copy runs.
    Working {
        game: String,
        mode: Mode,
        percent: u8,
        cancelled: bool,
    },
    /// The copy waits for the player: what it turned out to be is known only now, and the
    /// player says whether it goes in.
    Confirm { game: String, notes: Vec<String> },
    /// Which team a skin that names none is for.
    Team(Box<team::Questions>),
    /// An ending the player acknowledges.
    Report {
        /// What was copied: the title, where the first line is not one.
        title: String,
        lines: Vec<String>,
        play: Option<String>,
        /// It says that something did not work.
        wrong: bool,
    },
}

/// A copy the stage is to start.
#[derive(Debug)]
pub struct CopyRequest {
    pub files: Vec<PathBuf>,
    pub mode: Mode,
    /// What the screen calls it.
    pub game: String,
    /// The bytes the question priced.
    pub total: u64,
    pub teams: Choices,
}

/// The add flow's state, beside the chooser's.
#[derive(Debug)]
pub(super) struct Add {
    step: Step,
    focus: usize,
    /// Whether the first screen (no game yet) is the home of [`Step::Idle`].
    first: bool,
    folders: Folders,
    /// A drop collected, not yet taken by the stage.
    queued: Vec<PathBuf>,
    want_pick: bool,
    want_folder: bool,
    want_check: Option<(Vec<PathBuf>, Choices)>,
    want_copy: Option<(Vec<PathBuf>, Mode)>,
    /// The answers to a copy worker's team question, not yet taken by the stage.
    teams_answer: Option<Vec<Choice>>,
    /// The player's answer to a [`Step::Confirm`], not yet taken by the stage.
    answer: Option<bool>,
    quit: bool,
    /// A line on the first screen after something that did not open.
    note: Option<String>,
    /// A phone's first screen: no games folder to open, no drop, no quit.
    phone: bool,
    /// The window system delivers no dropped file, so no line offers one.
    no_drop: bool,
    /// The files being added are picked documents: they cannot be moved, only copied.
    documents: bool,
    /// This device can read a game where it is, and a folder of games.
    shared: bool,
    /// Every picked document is one that can be read where it is.
    in_place: bool,
    want_in_place: Option<Vec<PathBuf>>,
    want_games_folder: bool,
    want_forget: Option<String>,
}

impl Add {
    pub(super) fn new() -> Self {
        Self {
            step: Step::Idle,
            focus: 0,
            first: false,
            folders: Folders::default(),
            queued: Vec::new(),
            want_pick: false,
            want_folder: false,
            want_check: None,
            want_copy: None,
            teams_answer: None,
            answer: None,
            quit: false,
            note: None,
            phone: false,
            no_drop: false,
            documents: false,
            shared: oag_mobile::documents::available(),
            in_place: false,
            want_in_place: None,
            want_games_folder: false,
            want_forget: None,
        }
    }

    pub(super) fn first_screen(folder: PathBuf) -> Self {
        Self {
            first: true,
            phone: oag_mobile::MOBILE,
            folders: Folders {
                games: folder,
                ..Folders::default()
            },
            ..Self::new()
        }
    }
}

/// Whether the window system behind `display` delivers a file dropped on the window. winit's
/// Wayland backend delivers none; XWayland is an X11 display and does.
#[must_use]
pub fn drops_files(display: winit::raw_window_handle::RawDisplayHandle) -> bool {
    !matches!(
        display,
        winit::raw_window_handle::RawDisplayHandle::Wayland(_)
    )
}

/// How much larger a phone draws this screen: its glyphs, at the size a desktop window shows them,
/// are under two millimetres tall on a 6-inch panel.
const PHONE_SCALE: f32 = 1.5;
/// Where a page's last button has to end on a phone.
const PAGE_END: f32 = 268.0;

/// `trouble` as `OAG_ADD_FAILED` carries it: that sentence ends with its own full stop.
pub fn trouble_reason(trouble: Trouble, words: &super::package::Words) -> String {
    let sentence = words.say(trouble.string_id());
    sentence.trim_end_matches('.').to_string()
}

/// `heading` cut to `columns` characters with `...`, a file's extension kept: a file name has no
/// length of its own.
fn shorten(heading: &str, columns: usize) -> String {
    if heading.chars().count() <= columns {
        return heading.to_string();
    }
    let extension = heading
        .rfind('.')
        .map(|at| &heading[at + 1..])
        .filter(|end| (1..=6).contains(&end.len()) && end.chars().all(char::is_alphanumeric))
        .unwrap_or("");
    let room = columns.saturating_sub(3 + extension.chars().count());
    let kept: String = heading.chars().take(room).collect();
    format!("{}...{extension}", kept.trim_end())
}

fn size(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.1} GB", bytes as f64 / 1e9)
    } else {
        format!("{} MB", bytes.div_ceil(1_000_000))
    }
}

impl Launcher {
    /// The first screen of a desktop run with no game: add one, open the games folder, quit.
    #[must_use]
    pub fn first_screen(folder: PathBuf) -> Self {
        let mut launcher = Self::not_found(Vec::new());
        launcher.add = Add::first_screen(folder);
        launcher
    }

    /// This chooser as the first screen: for a desktop run whose rows are all refused, so the player
    /// is not left with a list nothing can be done from.
    #[must_use]
    pub fn with_first_screen(mut self, folder: PathBuf) -> Self {
        self.add = Add::first_screen(folder);
        self
    }

    /// Whether this screen is the add flow or the first screen, and so draws itself.
    pub(super) fn add_screen(&self) -> bool {
        self.add.first && !self.has_selectable() || !matches!(self.add.step, Step::Idle)
    }

    /// The state a script waits on while the add flow is the screen.
    #[must_use]
    pub fn add_page(&self) -> Option<&'static str> {
        self.add_screen().then_some(match self.add.step {
            Step::Idle => "launcher-add",
            Step::Picking => "launcher-add-picking",
            Step::Choose => "launcher-add-choose",
            Step::Gone { .. } => "launcher-add-gone",
            Step::Checking => "launcher-add-checking",
            Step::Ask { .. } => "launcher-add-ask",
            Step::Working { .. } => "launcher-add-working",
            Step::Confirm { .. } => "launcher-add-confirm",
            Step::Team(_) => "launcher-add-team",
            Step::Report { .. } => "launcher-add-report",
        })
    }

    /// A file dropped on the window: judged and added, on the same terms as one picked.
    pub fn dropped(&mut self, path: &Path) {
        self.set_hovering(false);
        if matches!(self.add.step, Step::Idle | Step::Report { .. }) {
            if matches!(self.add.step, Step::Report { .. }) {
                self.add.step = Step::Idle;
            }
            self.add.queued.push(path.to_path_buf());
        }
    }

    /// The files dropped since the last call, once the screen is free to take them.
    pub fn take_check_request(&mut self) -> Option<(Vec<PathBuf>, Choices)> {
        if matches!(self.add.step, Step::Idle) && !self.add.queued.is_empty() {
            let files = std::mem::take(&mut self.add.queued);
            self.add.want_check = Some((files, Choices::new()));
        }
        let files = self.add.want_check.take()?;
        self.add.step = Step::Checking;
        self.add.note = None;
        Some(files)
    }

    /// The games folder, for a worker's judging and copying.
    #[must_use]
    pub fn games_folder(&self) -> &Path {
        &self.add.folders.games
    }

    /// Where each kind of file is added to.
    #[must_use]
    pub fn folders(&self) -> &Folders {
        &self.add.folders
    }

    /// This chooser adds each kind of file to `folders`.
    #[must_use]
    pub fn with_folders(mut self, folders: Folders) -> Self {
        self.add.folders = folders;
        self
    }

    /// The games the chooser lists as playable, for a DLC pack to say whether its game is there.
    #[must_use]
    pub fn installed_games(&self) -> Vec<String> {
        self.rows()
            .iter()
            .filter_map(|row| match &row.state {
                State::Playable(title) => Some(title.name.to_string()),
                _ => None,
            })
            .collect()
    }

    /// Whether the player pressed ADD A GAME: the stage opens the system's file window.
    pub fn take_pick_request(&mut self) -> bool {
        let pressed = self.take_add_press();
        if pressed && self.offers_games_folder() {
            self.add.focus = 0;
            self.add.step = Step::Choose;
            return false;
        }
        let wanted = std::mem::take(&mut self.add.want_pick) | pressed;
        if wanted {
            self.add.step = Step::Picking;
            self.add.note = None;
        }
        wanted
    }

    /// The window closed: with files, they are checked as a drop is; with none, back where it was.
    pub fn set_picked(&mut self, files: Vec<PathBuf>) {
        self.add.documents = false;
        self.add.in_place = false;
        self.set_chosen(files);
    }

    /// The phone's picker closed: the files are documents, known by stand-in paths. They are
    /// copied as any file, but never moved (there is no file to rename or remove).
    pub fn set_picked_documents(&mut self, files: Vec<PathBuf>) {
        self.add.documents = !files.is_empty();
        self.add.in_place = self.add.documents
            && files.iter().all(|f| {
                f.file_name()
                    .is_some_and(|n| shared::in_place_name(&n.to_string_lossy()))
            });
        self.set_chosen(files);
    }

    fn set_chosen(&mut self, files: Vec<PathBuf>) {
        if files.is_empty() {
            self.add.step = Step::Idle;
        } else {
            self.add.want_check = Some((files, Choices::new()));
            self.add.step = Step::Idle;
        }
    }

    /// The window is one that no file can be dropped on ([`crate::launcher::drops_files`]).
    pub fn set_no_drop(&mut self) {
        self.add.no_drop = true;
    }

    /// The system has no file window to open.
    pub fn set_no_dialog(&mut self) {
        let first = self.add.first && !self.has_selectable();
        let id = if first && !self.add.phone {
            "OAG_ADD_NO_DIALOG"
        } else if self.add.phone || self.add.no_drop {
            // Neither offers a drop, and the chooser has no OPEN GAMES FOLDER to point at.
            "OAG_ADD_NO_PICKER"
        } else {
            "OAG_ADD_NO_DIALOG_DROP"
        };
        let line = self.words().say(id);
        if first {
            self.add.step = Step::Idle;
            self.add.note = Some(line);
        } else {
            // The chooser has no line to put a note on: the report says it.
            self.report_wrong(vec![line]);
        }
    }

    /// A picked document cannot be used: reported as a copy that failed.
    pub fn set_pick_failed(&mut self, trouble: Trouble) {
        self.add.documents = false;
        self.finish_add(Added::Failed(trouble_reason(trouble, self.words())));
    }

    /// Whether the player pressed OPEN GAMES FOLDER: the stage opens it.
    pub fn take_folder_request(&mut self) -> Option<PathBuf> {
        std::mem::take(&mut self.add.want_folder).then(|| self.add.folders.games.clone())
    }

    /// The folder would not open.
    pub fn set_no_folder(&mut self) {
        let folder = self
            .add
            .folders
            .games
            .display()
            .to_string()
            .replace('\\', "/");
        self.add.note = Some(
            self.words()
                .say("OAG_ADD_FOLDER_FAILED")
                .replace("{folder}", &folder),
        );
    }

    /// Whether the player pressed QUIT.
    pub fn take_quit(&mut self) -> bool {
        std::mem::take(&mut self.add.quit)
    }

    /// The checking worker's answer.
    pub fn set_checked(&mut self, checked: Checked) -> Option<String> {
        match checked {
            Checked::Refused(lines) => self.report_wrong(lines),
            Checked::Already(rows) => {
                let play = rows
                    .iter()
                    .find(|r| r.is_playable())
                    .map(|r| r.source.clone());
                self.take_rows(rows);
                let lines = vec![self.words().say("OAG_ADD_ALREADY")];
                self.report(lines, play);
            }
            Checked::Placed => {
                let lines = vec![self.words().say("OAG_ADD_ALREADY_PLACED")];
                self.report(lines, None);
            }
            Checked::Teams { files, pictures } => {
                self.ask_teams(pictures, team::Then::Check(files));
            }
            Checked::Ask {
                files,
                game,
                plan,
                notes,
                teams,
            } => {
                self.add.step = Step::Ask {
                    files,
                    game,
                    plan,
                    notes,
                    teams,
                };
                // COPY is the safe first choice; when a copy does not fit, using
                // the file in place, else CANCEL.
                let buttons = self.ask_buttons();
                self.add.focus = [Action::Copy, Action::InPlace]
                    .iter()
                    .find_map(|wanted| buttons.iter().position(|a| a == wanted))
                    .unwrap_or(buttons.len() - 1);
            }
        }
        None
    }

    /// The copy the stage is to start, once.
    pub fn take_copy_request(&mut self) -> Option<CopyRequest> {
        let (files, mode) = self.add.want_copy.take()?;
        let Step::Ask {
            game, plan, teams, ..
        } = std::mem::replace(&mut self.add.step, Step::Idle)
        else {
            return None;
        };
        self.add.step = Step::Working {
            game: game.clone(),
            mode,
            percent: 0,
            cancelled: false,
        };
        Some(CopyRequest {
            files,
            mode,
            game,
            total: plan.total,
            teams,
        })
    }

    /// The copy worker asks whether what it staged may go in: shows what it is. A copy that is no
    /// longer running (the player cancelled) is not asked about.
    pub fn set_confirm(&mut self, game: String, notes: Vec<String>) {
        if matches!(
            self.add.step,
            Step::Working {
                cancelled: false,
                ..
            }
        ) {
            self.add.step = Step::Confirm { game, notes };
            self.add.focus = 0;
        }
    }

    /// The player's answer to the question [`Self::set_confirm`] showed, once.
    pub fn take_confirm_answer(&mut self) -> Option<bool> {
        self.add.answer.take()
    }

    /// The window went away (Android left the foreground): a question waiting for the player is
    /// answered no, so the staged file is not kept for a player who is not looking.
    pub fn window_lost(&mut self) {
        match self.add.step {
            Step::Confirm { .. } => self.refuse_confirm(),
            Step::Team(_) => self.close_teams(),
            _ => {}
        }
    }

    fn refuse_confirm(&mut self) {
        self.add.answer = Some(false);
        let game = match &self.add.step {
            Step::Confirm { game, .. } => game.clone(),
            _ => String::new(),
        };
        self.add.step = Step::Working {
            game,
            mode: Mode::Copy,
            percent: 100,
            cancelled: true,
        };
    }

    /// How far the copy is.
    pub fn set_copy_percent(&mut self, value: u8) {
        if let Step::Working { percent, .. } = &mut self.add.step {
            *percent = value.min(100);
        }
    }

    /// Whether the player asked the copy to stop.
    #[must_use]
    pub fn copy_cancelled(&self) -> bool {
        matches!(
            self.add.step,
            Step::Working {
                cancelled: true,
                ..
            }
        )
    }

    /// Asks the running copy to stop, or backs out of the question. Says whether anything of the
    /// add flow took the press, so Escape does not also quit.
    pub fn escape_add(&mut self) -> bool {
        match &mut self.add.step {
            Step::Idle => false,
            Step::Working { cancelled, .. } => {
                *cancelled = true;
                true
            }
            Step::Ask { .. } | Step::Choose | Step::Gone { .. } => {
                self.add.step = Step::Idle;
                true
            }
            Step::Confirm { .. } => {
                self.refuse_confirm();
                true
            }
            Step::Team(_) => {
                self.close_teams();
                true
            }
            Step::Report { .. } => {
                self.add.step = Step::Idle;
                true
            }
            Step::Picking | Step::Checking => true,
        }
    }

    /// The copy worker's answer. Returns the source to start when the game is added and plays.
    pub fn finish_add(&mut self, added: Added) -> Option<String> {
        let copied = match &self.add.step {
            Step::Working { game, .. } => game.to_uppercase(),
            _ => String::new(),
        };
        match added {
            Added::Cancelled => {
                let lines = vec![self.words().say("OAG_ADD_CANCELLED")];
                self.report(lines, None);
            }
            Added::Failed(why) => {
                let lines = vec![self.words().say("OAG_ADD_FAILED").replace("{reason}", &why)];
                self.report_wrong(lines);
            }
            Added::Done {
                kind,
                game,
                rows,
                for_game,
                left_behind,
                without_update,
            } => {
                for path in &left_behind {
                    log::warn!(
                        "the move could not remove the original {}; the game is added",
                        path.display()
                    );
                }
                let play = rows
                    .iter()
                    .find(|r| r.is_playable())
                    .map(|r| r.source.clone());
                self.take_rows(rows);
                let kept: Vec<String> = left_behind
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect();
                let id = match (kind, kept.is_empty()) {
                    (Kind::Game, true) => "OAG_ADD_DONE",
                    (Kind::Game, false) => "OAG_ADD_DONE_LEFT",
                    (Kind::Dlc, true) => "OAG_ADD_DONE_DLC",
                    (Kind::Mod, true) => "OAG_ADD_DONE_MOD",
                    (Kind::Skin, true) => "OAG_ADD_DONE_SKIN",
                    (Kind::Skins, true) => "OAG_ADD_DONE_SKINS",
                    (Kind::Dlc | Kind::Mod | Kind::Skin | Kind::Skins, false) => {
                        "OAG_ADD_DONE_EXTRA_LEFT"
                    }
                };
                let line = self
                    .words()
                    .say(id)
                    .replace("{game}", &game)
                    .replace("{name}", &game)
                    .replace("{count}", &game)
                    .replace("{for}", for_game.unwrap_or_default())
                    .replace("{file}", &kept.join(", "));
                let mut lines = vec![line];
                if without_update {
                    lines.push(self.words().say("OAG_ADD_NO_UPDATE"));
                }
                self.report(lines, play);
            }
        }
        if let Step::Report { title, .. } = &mut self.add.step {
            *title = copied;
        }
        None
    }

    fn report(&mut self, lines: Vec<String>, play: Option<String>) {
        self.add.focus = 0;
        self.add.step = Step::Report {
            title: String::new(),
            lines,
            play,
            wrong: false,
        };
    }

    /// [`Self::report`] of something that did not work.
    fn report_wrong(&mut self, lines: Vec<String>) {
        self.add.focus = 0;
        self.add.step = Step::Report {
            title: String::new(),
            lines,
            play: None,
            wrong: true,
        };
    }

    /// Lists `rows` as a drop always did: new ones appended, known ones refreshed, the cursor on
    /// the first.
    fn take_rows(&mut self, rows: Vec<Candidate>) {
        let mut first = None;
        for row in rows {
            let at = self.upsert_row(row);
            first.get_or_insert(at);
        }
        if let Some(at) = first {
            self.set_cursor(at);
            self.follow_row(at, true);
            self.request_index_of_cursor();
        }
    }

    fn request_index_of_cursor(&mut self) {
        // A compressed `.vpk` is prepared when the player picks it, not behind their back.
    }

    fn ask_buttons(&self) -> Vec<Action> {
        let Step::Ask { plan, .. } = &self.add.step else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if self.add.shared && self.add.in_place {
            out.push(Action::InPlace);
        }
        if !self.add.documents && plan.fits(Mode::Move) {
            out.push(Action::Move);
        }
        if plan.fits(Mode::Copy) {
            out.push(Action::Copy);
        }
        out.push(Action::Cancel);
        out
    }

    fn actions(&self) -> Vec<Action> {
        match &self.add.step {
            Step::Idle if self.add.first && !self.has_selectable() => {
                if self.add.phone && self.offers_games_folder() {
                    vec![Action::Add, Action::GamesFolder]
                } else if self.add.phone {
                    vec![Action::Add]
                } else {
                    vec![Action::Add, Action::Folder, Action::Quit]
                }
            }
            Step::Idle | Step::Picking | Step::Checking => Vec::new(),
            Step::Ask { .. } => self.ask_buttons(),
            Step::Choose => vec![Action::Add, Action::GamesFolder, Action::Cancel],
            Step::Gone { .. } => vec![Action::Forget, Action::Cancel],
            Step::Working { .. } => vec![Action::Cancel],
            Step::Confirm { .. } => vec![Action::Confirm, Action::Cancel],
            Step::Team(questions) => questions.actions(),
            Step::Report { play, .. } => vec![if play.is_some() {
                Action::Play
            } else {
                Action::Ok
            }],
        }
    }

    /// The size this screen is drawn at: 1 on a desktop, larger on a phone as far as its last
    /// button stays on the page.
    fn scale(&self) -> f32 {
        if !self.add.phone {
            return 1.0;
        }
        let fits = |&scale: &f32| {
            let buttons = self.button_rects_at(self.buttons_top_at(scale), scale);
            buttons.iter().all(|(_, [_, y, _, h])| y + h <= PAGE_END)
        };
        [PHONE_SCALE, 1.25].into_iter().find(fits).unwrap_or(1.0)
    }

    /// The note under `action`'s button, broken to this screen's width.
    fn note_under(&self, action: Action, scale: f32) -> Vec<String> {
        let id = match action {
            Action::Move => "OAG_ADD_MOVE_NOTE",
            Action::InPlace => "OAG_ADD_IN_PLACE_NOTE",
            _ => return Vec::new(),
        };
        super::package::wrap_at(&self.words().say(id), page::columns(scale))
    }

    /// Where the buttons are, one under another below the text.
    fn button_rects(&self) -> Vec<(Action, [f32; 4])> {
        let scale = self.scale();
        self.button_rects_at(self.buttons_top_at(scale), scale)
    }

    fn button_rects_at(&self, top: f32, s: f32) -> Vec<(Action, [f32; 4])> {
        if let Step::Team(questions) = &self.add.step
            && questions.lists_teams()
        {
            return team::grid(self.actions(), top, s);
        }
        // A note pushes what follows it down.
        let mut notes = 0.0;
        self.actions()
            .into_iter()
            .enumerate()
            .map(|(i, action)| {
                let label = self.button_label(action);
                let width = (label.chars().count() as f32 * 6.0 + 16.0) * s;
                let y = top + i as f32 * (HEIGHT + 4.0) * s + notes;
                let lines = self.note_under(action, s).len();
                if lines > 0 {
                    notes += (NOTE_GAP + ROW * lines as f32) * s;
                }
                (action, [LEFT, y, width, HEIGHT * s])
            })
            .collect()
    }

    fn button_label(&self, action: Action) -> String {
        match (&self.add.step, action) {
            (Step::Team(questions), Action::Pick(at)) => questions.label(at),
            _ => self.words().say(action.id()),
        }
    }

    /// The heading, the lines under it, and how many of those come before the first that says
    /// what is wrong.
    fn lines(&self) -> (String, Vec<String>, usize) {
        let say = |id: &str| self.words().say(id);
        match &self.add.step {
            Step::Idle => {
                let mut lines = vec![say("OAG_ADD_INTRO")];
                // A phone's larger lines leave no room for the gap.
                if !self.add.phone {
                    lines.push(String::new());
                }
                lines.push(say("OAG_ADD_KINDS"));
                if !self.add.phone && !self.add.no_drop {
                    lines.push(say("OAG_ADD_DROP"));
                }
                let wrong = lines.len();
                for row in self.rows() {
                    let why = refusal_lines(row, self.words());
                    if !row.is_selectable() {
                        lines.push(String::new());
                        lines.extend(why);
                    }
                }
                if let Some(note) = &self.add.note {
                    lines.push(String::new());
                    lines.push(note.clone());
                }
                (say("OAG_ADD_HEADING"), lines, wrong)
            }
            Step::Picking | Step::Checking => (say("OAG_ADD_HEADING"), Vec::new(), 0),
            Step::Choose => (say("OAG_ADD_BUTTON_ADD"), Vec::new(), 0),
            Step::Gone { key } => {
                let name = self
                    .rows()
                    .iter()
                    .find(|row| row.source == *key)
                    .map_or_else(String::new, |row| row.name.clone());
                (name, vec![say("OAG_SHARED_GONE")], 0)
            }
            Step::Ask {
                game, plan, notes, ..
            } => {
                let total = size(plan.total);
                let mut lines = notes.clone();
                if !notes.is_empty() {
                    lines.push(String::new());
                }
                lines.push(
                    say("OAG_ADD_ASK_SPACE")
                        .replace("{need}", &total)
                        .replace("{free}", &plan.free.map_or_else(|| "?".to_string(), size)),
                );
                if plan.same_volume {
                    lines.push(say("OAG_ADD_ASK_SAME_DRIVE"));
                }
                let wrong = lines.len();
                // Using it in place needs no room, so there is nothing to free.
                if !plan.fits(Mode::Copy) && !(self.add.shared && self.add.in_place) {
                    lines.push(String::new());
                    lines.push(say(if plan.fits(Mode::Move) {
                        "OAG_ADD_NO_ROOM"
                    } else {
                        "OAG_ADD_NO_ROOM_NONE"
                    }));
                }
                (
                    say("OAG_ADD_ASK_HEAD").replace("{game}", &game.to_uppercase()),
                    lines,
                    wrong,
                )
            }
            Step::Working {
                game,
                mode,
                percent,
                ..
            } => {
                let id = if *mode == Mode::Move {
                    "OAG_ADD_MOVING"
                } else {
                    "OAG_ADD_COPYING"
                };
                (
                    game.to_uppercase(),
                    vec![say(id).replace("{percent}", &percent.to_string())],
                    1,
                )
            }
            Step::Confirm { game, notes } => (
                say("OAG_ADD_ASK_HEAD").replace("{game}", &game.to_uppercase()),
                notes.clone(),
                notes.len(),
            ),
            Step::Team(questions) => (
                say("OAG_ADD_ASK_HEAD").replace("{game}", &questions.name().to_uppercase()),
                vec![say(if questions.lists_teams() {
                    "OAG_ADD_SKIN_WHICH_TEAM"
                } else {
                    "OAG_ADD_SKIN_WHICH_GAME"
                })],
                1,
            ),
            Step::Report {
                title,
                lines,
                wrong,
                ..
            } => {
                // A short first line is the title: a file's name, or that a game is ready.
                let first = lines.first().map_or("", String::as_str);
                let fits = first.chars().count() <= TITLE_LETTERS;
                let name = first
                    .strip_suffix(':')
                    .filter(|_| *wrong)
                    .map(str::trim_end);
                let (title, rest, named) = match name {
                    Some(name) if fits => (name.to_string(), lines[1..].to_vec(), 0),
                    // The title is cut, so the name is told in full too.
                    Some(name) => (name.to_string(), lines.clone(), 1),
                    None if *wrong && !title.is_empty() => (title.clone(), lines.clone(), 0),
                    None if fits && !lines.is_empty() => {
                        (first.to_string(), lines[1..].to_vec(), 0)
                    }
                    None if title.is_empty() => (say("OAG_ADD_BUTTON_ADD"), lines.clone(), 0),
                    None => (title.clone(), lines.clone(), 0),
                };
                let good = if *wrong { named } else { rest.len() };
                (title, rest, good)
            }
        }
    }

    /// What the add flow draws over the whole screen.
    pub(super) fn draw_add(&self, sheet: &Sheet) -> Vec<Draw> {
        let theme = *self.theme();
        let s = self.scale();
        let (_, lines, wrong) = self.lines();
        let mut page = self.page(sheet, &self.add_title(), theme.text);
        let mut y = self.text_top();
        for (i, line) in lines.iter().enumerate() {
            let colour = if i < wrong { theme.text } else { theme.error };
            let rows = super::package::wrap_at(line, page::columns(s));
            let first = i == wrong || i > wrong && lines[i - 1].is_empty();
            if first && !rows.is_empty() {
                page.fault(y + 3.5 * (s - 1.0));
            }
            for row in &rows {
                page.text([LEFT, y], s, colour, row);
                y += ROW * s;
            }
            if rows.is_empty() {
                y += ROW * s;
            }
        }
        if let Step::Working { percent, .. } = &self.add.step {
            page.progress(y + 8.0, f32::from(*percent) / 100.0);
        }
        let grid = matches!(&self.add.step, Step::Team(q) if q.lists_teams());
        let rects = self.button_rects();
        let last = rects.len().saturating_sub(1);
        for (i, (action, rect)) in rects.into_iter().enumerate() {
            let focused = i == self.add.focus;
            let label = self.button_label(action);
            if grid && i != last {
                page.button_apart(rect, s, &label, focused);
            } else {
                page.button(rect, s, &label, focused);
            }
            for (row, line) in self.note_under(action, s).iter().enumerate() {
                let y = rect[1] + (HEIGHT + NOTE_GAP + ROW * row as f32) * s;
                page.text([LEFT, y], s, theme.quiet_text, line);
            }
        }
        page.finish()
    }

    /// The title of the add flow's screen, cut to what the title's face holds.
    pub(super) fn add_title(&self) -> String {
        shorten(&self.lines().0, TITLE_LETTERS)
    }

    /// Where the text starts.
    fn text_top(&self) -> f32 {
        self.page_top(!self.lines().0.is_empty())
    }

    fn press(&mut self, action: Action) -> Option<String> {
        if self.press_shared(action) {
            return None;
        }
        match action {
            Action::Add => self.add.want_pick = true,
            Action::Folder => self.add.want_folder = true,
            Action::Quit => self.add.quit = true,
            Action::Copy | Action::Move => {
                if let Step::Ask { files, .. } = &self.add.step {
                    let mode = if action == Action::Move {
                        Mode::Move
                    } else {
                        Mode::Copy
                    };
                    self.add.want_copy = Some((files.clone(), mode));
                }
            }
            Action::Cancel => {
                self.escape_add();
            }
            Action::Ok => self.add.step = Step::Idle,
            Action::Pick(at) => self.pick(at),
            Action::Confirm => {
                if let Step::Confirm { game, .. } = &self.add.step {
                    self.add.step = Step::Working {
                        game: game.clone(),
                        mode: Mode::Copy,
                        percent: 100,
                        cancelled: false,
                    };
                    self.add.answer = Some(true);
                }
            }
            Action::InPlace | Action::GamesFolder | Action::Forget => {}
            Action::Play => {
                if let Step::Report { play, .. } = std::mem::replace(&mut self.add.step, Step::Idle)
                {
                    return play;
                }
            }
        }
        None
    }

    /// Where the button reading `label` is, for a test's pointer.
    #[cfg(test)]
    pub(crate) fn set_phone(&mut self, phone: bool) {
        self.add.phone = phone;
        self.add.shared = phone;
    }

    #[cfg(test)]
    pub(crate) fn focused_button(&self) -> (String, [f32; 4]) {
        self.all_buttons().swap_remove(self.add.focus)
    }

    #[cfg(test)]
    pub(crate) fn all_buttons(&self) -> Vec<(String, [f32; 4])> {
        self.button_rects()
            .into_iter()
            .map(|(action, rect)| (self.button_label(action), rect))
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn button_at(&self, label: &str) -> Option<[f32; 4]> {
        self.button_rects()
            .into_iter()
            .find(|(action, _)| self.button_label(*action) == label)
            .map(|(_, rect)| rect)
    }

    /// A tick of keys and pad on the add screen. The source to start, when a finished add plays.
    pub(crate) fn update_add(&mut self, input: &mut Input, back: Button) -> Option<String> {
        if input.take(back) && self.escape_add() {
            return None;
        }
        let actions = self.actions();
        if actions.is_empty() {
            return None;
        }
        if matches!(&self.add.step, Step::Team(q) if q.lists_teams()) {
            let buttons = self.button_rects();
            self.add.focus = team::step(self.add.focus, &buttons, input);
        } else {
            if input.take(Button::Down) {
                self.add.focus = (self.add.focus + 1) % actions.len();
            }
            if input.take(Button::Up) {
                self.add.focus = (self.add.focus + actions.len() - 1) % actions.len();
            }
        }
        if input.take(Button::Cross) | input.take(Button::Start) {
            let action = actions[self.add.focus.min(actions.len() - 1)];
            return self.press(action);
        }
        None
    }

    /// Where the first button goes: under the lines, and the bar of a running copy.
    fn buttons_top_at(&self, s: f32) -> f32 {
        let (_, lines, _) = self.lines();
        let mut y = self.text_top();
        for line in &lines {
            y += ROW * s * super::package::wrap_at(line, page::columns(s)).len().max(1) as f32;
        }
        if matches!(self.add.step, Step::Working { .. }) {
            y += 18.0;
        }
        y + 8.0
    }

    /// A tick of the pointer on the add screen: hover focuses, a click presses.
    pub(crate) fn pointer_add(&mut self, pointer: &Pointer) -> Option<String> {
        let rects = self.button_rects();
        let over = pointer.at.and_then(|(px, py)| {
            rects
                .iter()
                .position(|(_, [x, y, w, h])| px >= *x && px < x + w && py >= *y && py < y + h)
        });
        if pointer.moved
            && let Some(at) = over
        {
            self.add.focus = at;
        }
        if pointer.clicked
            && let Some(at) = over
        {
            self.add.focus = at;
            return self.press(rects[at].0);
        }
        None
    }
}

#[cfg(test)]
mod tests;
