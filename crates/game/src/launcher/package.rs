//! The chooser's side of a `.vpk`: why one is refused, said in plain words, and
//! the one-time unpack of a compressed one (`docs/formats/vita-package.md`).
//!
//! A refused file is a dim row with two lines under the list: what is wrong and
//! what to do. A compressed one is a row the player confirms; the unpack runs on
//! a worker the stage owns, and the row shows how far it got.

use std::path::Path;

use oag_disc::Platform;
use oag_disc::vpk::{Problem, UnpackError};
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;

use super::{Candidate, Launcher, MARGIN, SCREEN, SELECTED, State, text};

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
    /// It opened and then would not start.
    Boot,
}

impl Refusal {
    fn of(problem: &Problem) -> Self {
        match problem {
            Problem::Damaged(_) | Problem::NeedsUnpack { .. } => Self::Damaged,
            Problem::Encrypted { .. } => Self::Password,
            Problem::Method { .. } => Self::Method,
            Problem::LockedFiles { .. } => Self::Locked,
        }
    }

    fn id(&self) -> &'static str {
        match self {
            Self::Damaged => "OAG_VPK_DAMAGED",
            Self::Password => "OAG_VPK_PASSWORD",
            Self::Method => "OAG_VPK_METHOD",
            Self::Locked => "OAG_VPK_LOCKED",
            Self::Unknown(_) => "OAG_VPK_UNKNOWN",
            Self::NoFiles(_) => "OAG_VPK_NO_FILES",
            Self::Boot => "OAG_VPK_BOOT",
        }
    }

    fn title_id(&self) -> &str {
        match self {
            Self::Unknown(id) | Self::NoFiles(id) => id,
            _ => "",
        }
    }
}

/// How a started unpack ended short of a playable file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnpackFailure {
    /// The disk is full.
    NoSpace,
    /// Anything else the file system said.
    Other,
}

/// The unpack the player started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unpacking {
    /// The row being unpacked.
    pub source: String,
    /// How far, 0 to 100.
    pub percent: u8,
}

/// The chooser's unpack state, beside the list's.
#[derive(Debug, Default)]
pub(super) struct Unpacks {
    /// A row the player confirmed that the stage has not started yet.
    wanted: Option<String>,
    running: Option<Unpacking>,
    cancel: bool,
    words: Words,
}

/// What the refusals say, from the project's string table.
#[derive(Debug)]
pub(super) struct Words(StringTable);

impl Default for Words {
    fn default() -> Self {
        Self(oag_ui::strings::project_table(None))
    }
}

impl Words {
    fn say(&self, id: &str) -> String {
        self.0.get(id).unwrap_or(id).to_string()
    }
}

/// The most characters a line of the 480-unit screen holds, and the most of a
/// file name that goes before a sentence.
const LINE: usize = 74;
const NAME: usize = 22;

fn short_name(name: &str) -> String {
    if name.chars().count() <= NAME {
        return name.to_string();
    }
    let kept: String = name.chars().take(NAME - 3).collect();
    format!("{kept}...")
}

fn gigabytes(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.1} GB", bytes as f64 / 1e9)
    } else {
        format!("{} MB", bytes.div_ceil(1_000_000))
    }
}

/// What a `.vpk` at `path` is: playable, in need of unpacking, or refused.
pub(super) fn examine(source: String, name: String) -> Candidate {
    let path = Path::new(&source);
    let (serial, state) = match oag_disc::vpk::check(path) {
        Err(problem) => {
            log::warn!("{name}: {problem}");
            // The serial is a courtesy; a damaged file has none to give.
            let serial = oag_disc::DiscImage::open(path)
                .and_then(|mut disc| disc.identify())
                .ok()
                .and_then(|info| info.serial);
            (serial, State::Refused(Refusal::of(&problem)))
        }
        Ok(checked) if checked.unpack > 0 => (
            checked.title_id,
            State::NeedsUnpack {
                bytes: checked.unpack,
                failed: None,
            },
        ),
        Ok(checked) => {
            let state = match oag_source::title::identify(&source) {
                Some(title) => State::Playable(title),
                None => {
                    let id = checked.title_id.clone().unwrap_or_else(|| "no ID".into());
                    State::Refused(match oag_source::title::by_serial(&id) {
                        Some(_) => Refusal::NoFiles(id),
                        None => Refusal::Unknown(id),
                    })
                }
            };
            (checked.title_id, state)
        }
    };
    Candidate {
        source,
        name,
        platform: Platform::Vita,
        serial,
        state,
    }
}

/// Unpacks `source` before a run that has no chooser to show progress on.
///
/// # Errors
///
/// [`UnpackError`].
pub fn ensure_unpacked(source: &str) -> Result<(), UnpackError> {
    if !oag_source::title::is_vpk(source) {
        return Ok(());
    }
    let path = Path::new(source);
    // A refused file is left for the open to say why.
    let Ok(checked) = oag_disc::vpk::check(path) else {
        return Ok(());
    };
    if checked.unpack == 0 {
        return Ok(());
    }
    log::info!(
        "{source}: unpacking {} once into {}",
        gigabytes(checked.unpack),
        oag_disc::vpk::cache_dir().display()
    );
    let (done, cancel) = Default::default();
    let started = web_time::Instant::now();
    oag_disc::vpk::unpack_set(
        path,
        oag_disc::vpk::Watch {
            done: &done,
            cancel: &cancel,
        },
    )?;
    log::info!(
        "{source}: unpacked in {:.1} s",
        started.elapsed().as_secs_f32()
    );
    Ok(())
}

impl Launcher {
    /// The refusals' words in `table`'s language.
    #[must_use]
    pub fn with_strings(mut self, table: StringTable) -> Self {
        self.unpacks.words = Words(table);
        self
    }

    /// The unpack in progress.
    #[must_use]
    pub fn unpacking(&self) -> Option<&Unpacking> {
        self.unpacks.running.as_ref()
    }

    /// If the row under the cursor needs unpacking, asks for it and says so.
    pub(super) fn request_unpack(&mut self) -> bool {
        let Some(row) = self.rows.get(self.cursor) else {
            return false;
        };
        if !matches!(row.state, State::NeedsUnpack { .. }) {
            return false;
        }
        if self.unpacks.running.is_none() {
            self.unpacks.wanted = Some(row.source.clone());
        }
        true
    }

    /// The unpack the stage is to start, once.
    pub fn take_unpack_request(&mut self) -> Option<String> {
        let source = self.unpacks.wanted.take()?;
        self.unpacks.running = Some(Unpacking {
            source: source.clone(),
            percent: 0,
        });
        self.unpacks.cancel = false;
        Some(source)
    }

    /// How far the running unpack is.
    pub fn set_unpack_percent(&mut self, percent: u8) {
        if let Some(running) = &mut self.unpacks.running {
            running.percent = percent.min(100);
        }
    }

    /// Asks the running unpack to stop. Says whether there was one.
    pub fn cancel_unpack(&mut self) -> bool {
        self.unpacks.cancel |= self.unpacks.running.is_some();
        self.unpacks.running.is_some()
    }

    /// Whether the player asked the running unpack to stop.
    #[must_use]
    pub fn unpack_cancelled(&self) -> bool {
        self.unpacks.cancel
    }

    /// Takes the end of an unpack: `row` is the file read again after it, or
    /// why it stopped. Returns the source to boot when it now plays.
    pub fn finish_unpack(&mut self, outcome: Result<Candidate, UnpackError>) -> Option<String> {
        let running = self.unpacks.running.take()?;
        self.unpacks.cancel = false;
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
                if let State::NeedsUnpack { failed, .. } = &mut self.rows[at].state {
                    *failed = match error {
                        UnpackError::Cancelled => None,
                        UnpackError::NoSpace { .. } => Some(UnpackFailure::NoSpace),
                        UnpackError::Io(_) => Some(UnpackFailure::Other),
                        UnpackError::Damaged(_) => {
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
        self.unpacks.words.say("OAG_VPK_CANCEL")
    }

    /// A row's headline, in the launcher's language where it is one of ours.
    #[must_use]
    pub(super) fn row_title(&self, row: &Candidate) -> String {
        match row.state {
            State::NeedsUnpack { .. } => {
                match self.unpacking().filter(|u| u.source == row.source) {
                    Some(running) => self
                        .unpacks
                        .words
                        .say("OAG_VPK_UNPACKING")
                        .replace("{percent}", &running.percent.to_string()),
                    None => self.unpacks.words.say("OAG_VPK_NEEDS_UNPACK"),
                }
            }
            _ => row.title().to_string(),
        }
    }

    /// The lines under the list for a `.vpk` row: what is wrong and what to do.
    /// Empty for a row that has nothing of this kind to say.
    #[must_use]
    pub fn package_lines(&self, row: &Candidate) -> Vec<String> {
        let words = &self.unpacks.words;
        let name = short_name(&row.name);
        let (what, fix) = match &row.state {
            State::Refused(refusal) => {
                let id = refusal.title_id();
                (
                    words.say(refusal.id()).replace("{id}", id),
                    words.say(&format!("{}_FIX", refusal.id())),
                )
            }
            State::NeedsUnpack { bytes, failed } => {
                let size = gigabytes(*bytes);
                match (self.unpacking().filter(|u| u.source == row.source), failed) {
                    (Some(running), _) => (
                        words
                            .say("OAG_VPK_UNPACKING")
                            .replace("{percent}", &running.percent.to_string()),
                        words.say("OAG_VPK_UNPACKING_FIX"),
                    ),
                    (None, Some(UnpackFailure::NoSpace)) => (
                        words.say("OAG_VPK_NO_SPACE"),
                        words.say("OAG_VPK_NO_SPACE_FIX").replace("{size}", &size),
                    ),
                    (None, Some(UnpackFailure::Other)) => {
                        (words.say("OAG_VPK_FAILED"), words.say("OAG_VPK_FAILED_FIX"))
                    }
                    (None, None) => (
                        words.say("OAG_VPK_COMPRESSED"),
                        words.say("OAG_VPK_UNPACK_FIX").replace("{size}", &size),
                    ),
                }
            }
            _ => return Vec::new(),
        };
        let first = format!("{name}: {what}");
        let first: String = first.chars().take(LINE).collect();
        vec![first, format!("  {fix}")]
    }

    /// The CANCEL target while an unpack runs, as `[x, y, w, h]`.
    #[must_use]
    pub fn cancel_target(&self) -> Option<[f32; 4]> {
        self.unpacks.running.as_ref()?;
        let width = self.cancel_word().chars().count() as f32 * 6.0 + 12.0;
        Some([SCREEN.0 - MARGIN - width, 32.0, width, 14.0])
    }

    /// Draws the CANCEL target.
    pub(super) fn draw_cancel(&self, out: &mut Vec<Draw>) {
        let Some([x, y, w, h]) = self.cancel_target() else {
            return;
        };
        out.push(Draw::Fill {
            rect: [x, y, w, h],
            color: super::HIGHLIGHT,
        });
        out.push(text(x + 6.0, y + 3.0, 1.0, SELECTED, &self.cancel_word()));
    }
}

#[cfg(test)]
mod tests;
