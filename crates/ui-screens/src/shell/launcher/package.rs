//! The chooser's side of a `.vpk`: why one is refused, said in plain words, and
//! the one-time indexing of a compressed one (`docs/formats/vita-package.md`).
//!
//! A refused file is a dim row with two lines under the list: what is wrong and
//! what to do. A compressed one is a row the player confirms; the pass runs on
//! a worker the stage owns, and the row shows how far it got.

use oag_disc::vpk::{IndexError, Problem};
use oag_hud::sprite::Sheet;
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;

use super::route::kit::{Ink, SMALL};
use super::{Candidate, Chooser, State};

/// Why a `.vpk` cannot be played.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Cut short, corrupt or not a ZIP at all.
    Damaged,
    /// A password-protected ZIP.
    Password,
    /// A compression method other than stored and deflate.
    Method,
    /// The game files are still PFS-encrypted.
    Locked,
    /// A Vita game no title of ours claims, by its `TITLE_ID`.
    Unknown(String),
    /// A known game's ID with no game files this engine reads.
    NoFiles(String),
    /// A PS3 disc image that is encrypted. This project does not decrypt.
    Encrypted,
    /// It opened and then would not start.
    Boot,
    /// A file used where it was, which cannot be read any more. The row can be
    /// picked, to take it off the list.
    Gone,
}

impl Refusal {
    pub fn of(problem: &Problem) -> Self {
        match problem {
            Problem::Damaged(_) | Problem::NeedsIndex { .. } => Self::Damaged,
            Problem::Encrypted { .. } => Self::Password,
            Problem::Method { .. } => Self::Method,
            Problem::LockedFiles { .. } => Self::Locked,
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::Damaged => "OAG_VPK_DAMAGED",
            Self::Password => "OAG_VPK_PASSWORD",
            Self::Method => "OAG_VPK_METHOD",
            Self::Locked => "OAG_VPK_LOCKED",
            Self::Unknown(_) => "OAG_VPK_UNKNOWN",
            Self::NoFiles(_) => "OAG_VPK_NO_FILES",
            Self::Encrypted => "OAG_LAUNCHER_ENCRYPTED",
            Self::Boot => "OAG_VPK_BOOT",
            Self::Gone => "OAG_SHARED_GONE",
        }
    }

    fn title_id(&self) -> &str {
        match self {
            Self::Unknown(id) | Self::NoFiles(id) => id,
            _ => "",
        }
    }
}

/// How a started pass ended short of a playable file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexFailure {
    /// The disk is full.
    NoSpace,
    /// Anything else the file system said.
    Other,
}

/// The pass the player started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Indexing {
    /// The row being prepared.
    pub source: String,
    /// How far, 0 to 100.
    pub percent: u8,
}

/// The chooser's indexing state, beside the list's.
#[derive(Debug, Default)]
pub(super) struct Indexes {
    /// A row the player confirmed that the stage has not started yet.
    wanted: Option<String>,
    running: Option<Indexing>,
    cancel: bool,
    /// A gone file's row the player picked that the caller has not taken yet.
    gone: Option<String>,
    pub(super) words: Words,
}

/// What the refusals say, from the project's string table.
#[derive(Debug, Clone)]
pub struct Words(StringTable);

impl Default for Words {
    fn default() -> Self {
        Self(oag_ui::strings::project_table(None))
    }
}

impl Words {
    #[must_use]
    pub fn say(&self, id: &str) -> String {
        self.0.get(id).unwrap_or(id).to_string()
    }
}

/// The most of a file name that goes before a sentence.
const NAME: usize = 22;

fn short_name(name: &str) -> String {
    if name.chars().count() <= NAME {
        return name.to_string();
    }
    let kept: String = name.chars().take(NAME - 3).collect();
    format!("{kept}...")
}

/// The most characters of the engine's 5x7 face a line holds of a page holds.
pub const LINE: usize = 72;

/// `text` broken at spaces into lines of at most [`LINE`] characters, the
/// continuation lines indented.
pub fn wrap(text: &str) -> Vec<String> {
    wrap_at(text, LINE)
}

/// [`wrap`] to `columns` characters, for a screen drawn larger. A word wider than a line, a
/// folder's path, is broken after a `/` where it has one.
pub fn wrap_at(text: &str, columns: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        for (part, piece) in pieces(word, columns.saturating_sub(2).max(1))
            .into_iter()
            .enumerate()
        {
            match lines.last_mut() {
                Some(last)
                    if part == 0 && last.chars().count() + 1 + piece.chars().count() <= columns =>
                {
                    last.push(' ');
                    last.push_str(piece);
                }
                Some(_) => lines.push(format!("  {piece}")),
                None => lines.push(piece.to_string()),
            }
        }
    }
    lines
}

/// `word` in pieces of at most `room` characters.
fn pieces(mut word: &str, room: usize) -> Vec<&str> {
    let mut out = Vec::new();
    while let Some((limit, _)) = word.char_indices().nth(room) {
        let cut = word[..limit].rfind('/').map_or(limit, |slash| slash + 1);
        out.push(&word[..cut]);
        word = &word[cut..];
    }
    out.push(word);
    out
}

fn gigabytes(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.1} GB", bytes as f64 / 1e9)
    } else {
        format!("{} MB", bytes.div_ceil(1_000_000))
    }
}

/// The disk a pass over `bytes` of inflated game data takes.
pub fn index_size(bytes: u64) -> String {
    gigabytes(oag_disc::vpk::index_bytes(bytes))
}

impl Chooser {
    /// The refusals' words in `table`'s language.
    #[must_use]
    pub fn with_strings(mut self, table: StringTable) -> Self {
        self.indexes.words = Words(table);
        self
    }

    /// What the launcher says, in its language.
    #[must_use]
    pub fn words(&self) -> &Words {
        &self.indexes.words
    }

    /// The pass in progress.
    #[must_use]
    pub fn indexing(&self) -> Option<&Indexing> {
        self.indexes.running.as_ref()
    }

    /// If the row under the cursor needs indexing, asks for it and says so.
    pub(super) fn request_index(&mut self) -> bool {
        let Some(row) = self.rows.get(self.cursor) else {
            return false;
        };
        if matches!(row.state, State::Refused(Refusal::Gone)) {
            self.indexes.gone = Some(row.source.clone());
            return true;
        }
        if !matches!(row.state, State::NeedsIndex { .. }) {
            return false;
        }
        if self.indexes.running.is_none() {
            self.indexes.wanted = Some(row.source.clone());
        }
        true
    }

    /// The gone file the player picked, once.
    pub fn take_gone_request(&mut self) -> Option<String> {
        self.indexes.gone.take()
    }

    /// What a card whose game is read where it is says, else `None`.
    #[must_use]
    pub(super) fn shared_label(&self, row: &Candidate) -> Option<String> {
        let source = std::path::Path::new(&row.source);
        oag_disc::mount::is_virtual(source).then(|| {
            let released = source.starts_with(format!("{}/release", oag_disc::mount::VIRTUAL_ROOT));
            self.indexes.words.say(if released {
                "OAG_CARD_FROM_RELEASE"
            } else {
                "OAG_CARD_NOT_COPIED"
            })
        })
    }

    /// The pass the stage is to start, once.
    pub fn take_index_request(&mut self) -> Option<String> {
        let source = self.indexes.wanted.take()?;
        self.indexes.running = Some(Indexing {
            source: source.clone(),
            percent: 0,
        });
        self.indexes.cancel = false;
        Some(source)
    }

    /// How far the running pass is.
    pub fn set_index_percent(&mut self, percent: u8) {
        if let Some(running) = &mut self.indexes.running {
            running.percent = percent.min(100);
        }
    }

    /// Asks the running pass to stop. Says whether there was one.
    pub fn cancel_index(&mut self) -> bool {
        self.indexes.cancel |= self.indexes.running.is_some();
        self.indexes.running.is_some()
    }

    /// Whether the player asked the running pass to stop.
    #[must_use]
    pub fn index_cancelled(&self) -> bool {
        self.indexes.cancel
    }

    /// Takes the end of a pass: `row` is the file read again after it, or
    /// why it stopped. Returns the source to boot when it now plays.
    pub fn finish_index(&mut self, outcome: Result<Candidate, IndexError>) -> Option<String> {
        let running = self.indexes.running.take()?;
        self.indexes.cancel = false;
        let at = self.rows.iter().position(|r| r.source == running.source)?;
        match outcome {
            Ok(row) => {
                self.rows[at] = row;
                self.follow_row(at, true);
                self.cursor = at;
                return self.rows[at].is_playable().then_some(running.source);
            }
            Err(error) => {
                log::warn!("{}: {error}", running.source);
                if let State::NeedsIndex { failed, .. } = &mut self.rows[at].state {
                    *failed = match error {
                        IndexError::Cancelled => None,
                        IndexError::NoSpace { .. } => Some(IndexFailure::NoSpace),
                        IndexError::Io(_) => Some(IndexFailure::Other),
                        IndexError::Damaged(_) => {
                            self.rows[at].state = State::Refused(Refusal::Damaged);
                            return None;
                        }
                    };
                }
            }
        }
        None
    }

    /// A source that would not boot: its row says so, and the chooser stays.
    pub fn mark_failed(&mut self, source: &str) {
        self.stay();
        if let Some(at) = self.rows.iter().position(|r| r.source == source) {
            let row = &mut self.rows[at];
            row.state = match row.state {
                State::Refused(_) => return,
                _ => State::Refused(Refusal::Boot),
            };
        }
    }

    /// The word the CANCEL target and its footer hint say.
    pub(super) fn cancel_word(&self) -> String {
        self.indexes.words.say("OAG_VPK_CANCEL")
    }

    /// A row's headline, in the launcher's language where it is one of ours.
    #[must_use]
    pub(super) fn row_title(&self, row: &Candidate) -> String {
        match row.state {
            // A gone file has no title to read: its name says which it was.
            State::Refused(Refusal::Gone) => row
                .name
                .rsplit_once('.')
                .map_or(row.name.as_str(), |(stem, _)| stem)
                .to_string(),
            State::NeedsIndex { .. } => match self.indexing().filter(|u| u.source == row.source) {
                Some(running) => self
                    .indexes
                    .words
                    .say("OAG_VPK_INDEXING")
                    .replace("{percent}", &running.percent.to_string()),
                None => self.indexes.words.say("OAG_VPK_NEEDS_INDEX"),
            },
            State::Unavailable(_) | State::Refused(_) => {
                self.indexes.words.say("OAG_LAUNCHER_WILL_NOT_OPEN")
            }
            State::Playable(_) => row.title().to_string(),
        }
    }

    /// The lines under the list for a `.vpk` row: what is wrong and what to do.
    /// Empty for a row that has nothing of this kind to say.
    #[must_use]
    pub fn package_lines(&self, row: &Candidate) -> Vec<String> {
        let words = &self.indexes.words;
        let name = short_name(&row.name);
        let (what, fix) = match &row.state {
            State::Refused(Refusal::Gone) => {
                return wrap(&format!("{name}: {}", words.say("OAG_SHARED_GONE")));
            }
            State::Refused(Refusal::Encrypted) => {
                return wrap(&format!("{name}: {}", words.say("OAG_LAUNCHER_ENCRYPTED")));
            }
            State::Refused(refusal) => {
                let id = refusal.title_id();
                (
                    words.say(refusal.id()).replace("{id}", id),
                    words.say(&format!("{}_FIX", refusal.id())),
                )
            }
            State::NeedsIndex { bytes, failed } => {
                let size = index_size(*bytes);
                match (self.indexing().filter(|u| u.source == row.source), failed) {
                    (Some(running), _) => (
                        words
                            .say("OAG_VPK_INDEXING")
                            .replace("{percent}", &running.percent.to_string()),
                        words.say("OAG_VPK_INDEXING_FIX"),
                    ),
                    (None, Some(IndexFailure::NoSpace)) => (
                        words.say("OAG_VPK_NO_SPACE"),
                        words.say("OAG_VPK_NO_SPACE_FIX").replace("{size}", &size),
                    ),
                    (None, Some(IndexFailure::Other)) => {
                        (words.say("OAG_VPK_FAILED"), words.say("OAG_VPK_FAILED_FIX"))
                    }
                    (None, None) => (
                        words.say("OAG_VPK_COMPRESSED"),
                        words.say("OAG_VPK_INDEX_FIX").replace("{size}", &size),
                    ),
                }
            }
            _ => return Vec::new(),
        };
        vec![format!("{name}: {what}"), format!("  {fix}")]
    }

    /// The CANCEL target while a pass runs, as `[x, y, w, h]`.
    #[must_use]
    pub fn cancel_target(&self) -> Option<[f32; 4]> {
        self.indexes.running.as_ref()?;
        if let Some((_, layout)) = self.route_screen() {
            return Some(layout.cancel);
        }
        Some(self.edges().cancel)
    }

    /// Draws the CANCEL target.
    pub(super) fn draw_cancel(&self, sheet: &Sheet, out: &mut Vec<Draw>) {
        let Some(rect) = self.cancel_target() else {
            return;
        };
        let mut ink = Ink::new(sheet, self.art_pixels, self.theme);
        ink.button(rect, SMALL, &self.cancel_word(), false);
        out.append(&mut ink.out);
    }
}

#[cfg(test)]
mod wrap_tests {
    use super::wrap_at;

    #[test]
    fn a_path_wider_than_a_line_is_broken_and_nothing_of_it_is_lost() {
        let path =
            "/home/somebody/.local/share/oag/skins/wipeout-pulse/averyveryveryverylongfoldername";
        let lines = wrap_at(&format!("Put it inside {path}"), 24);
        assert!(
            lines.iter().all(|line| line.chars().count() <= 24),
            "{lines:?}"
        );
        let joined: String = lines.iter().map(|line| line.trim_start()).collect();
        assert!(joined.ends_with(path), "{joined}");
        assert!(lines[1].ends_with('/'), "{lines:?}");
    }
}
