//! The save notice: a small line while a slow save runs, and one that says a save failed
//! (`docs/ui/save-notice.md`).
//!
//! Plain state over ticks: no thread, clock or file. The caller says which sources are writing
//! and which failed, once a tick at 60 Hz, and draws [`draw`]'s list.

use oag_title::save_words::SaveWords;

use crate::frontend::{Align, Draw};
use crate::language::StringTable;

/// A save still running after this many ticks raises the line.
pub const RAISE_AFTER: u32 = 30;
/// The shortest time the "saving" line stays up, in ticks.
pub const MIN_SHOWN: u32 = 60;
/// How long "saved" stays up, in ticks.
pub const SAVED_FOR: u32 = 60;

/// The ids of the engine's own words, in `assets/ui/strings/english.toml`.
pub mod words {
    /// The line of a save that is running.
    pub const BUSY: &str = "OAG_SAVE_BUSY";
    /// The line of a save that has ended well.
    pub const DONE: &str = "OAG_SAVE_DONE";
    /// The prompt's question where the disc words none.
    pub const FAILED: &str = "OAG_SAVE_FAILED";
    /// The line of a save that failed, which is up where there is nothing to answer too. Its own
    /// name so the line's wording is changed here without changing the prompt's.
    pub const FAILED_LINE: &str = "OAG_SAVE_FAILED_LINE";
    /// The prompt's answer that saves again.
    pub const RETRY: &str = "OAG_SAVE_RETRY";
    /// The prompt's answer that leaves it.
    pub const DISMISS: &str = "OAG_SAVE_DISMISS";
}

/// What is being written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The profile's records.
    Records,
    /// A ghost.
    Ghost,
    /// The settings file.
    Settings,
    /// The replay of a finished race.
    Replay,
    /// Where the race music stands.
    Music,
    /// An AI pilot file.
    Pilot,
    /// A replay the player asked to keep.
    Keep,
}

impl Source {
    /// Every source, in the order a line names one of several.
    pub const ALL: [Self; 7] = [
        Self::Records,
        Self::Ghost,
        Self::Settings,
        Self::Replay,
        Self::Music,
        Self::Pilot,
        Self::Keep,
    ];

    /// Whether a slow write of this source raises the line. The others only report failures.
    #[must_use]
    pub const fn shows_progress(self) -> bool {
        matches!(
            self,
            Self::Records | Self::Ghost | Self::Settings | Self::Replay
        )
    }

    /// Its place in [`Self::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// A set of [`Source`]s.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sources(u8);

impl Sources {
    /// No source.
    pub const NONE: Self = Self(0);

    /// `self` with `source` in it.
    #[must_use]
    pub const fn with(self, source: Source) -> Self {
        Self(self.0 | 1 << source.index())
    }

    /// Whether `source` is in it.
    #[must_use]
    pub const fn has(self, source: Source) -> bool {
        self.0 & 1 << source.index() != 0
    }

    /// The first of them in [`Source::ALL`]'s order.
    #[must_use]
    pub fn first(self) -> Option<Source> {
        Source::ALL.into_iter().find(|source| self.has(*source))
    }

    fn progress(self) -> Option<Source> {
        Source::ALL
            .into_iter()
            .find(|source| source.shows_progress() && self.has(*source))
    }
}

/// What the line says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// This source is being saved.
    Saving(Source),
    /// This source has been saved.
    Saved(Source),
    /// This source was not saved.
    Failed(Source),
}

#[derive(Debug, Clone, Copy, Default)]
enum Phase {
    #[default]
    Hidden,
    Saving {
        source: Source,
        shown: u32,
    },
    Saved {
        source: Source,
        left: u32,
    },
}

/// The line's state between ticks.
#[derive(Debug, Clone, Default)]
pub struct SaveNotice {
    pending_for: u32,
    phase: Phase,
    line: Option<Line>,
}

impl SaveNotice {
    /// One tick: `pending` are the sources being written now, `failed` those whose last write
    /// failed and has not been answered. A failure shows at once, whatever else runs.
    pub fn tick(&mut self, pending: Sources, failed: Sources) -> Option<Line> {
        let pending = pending.progress();
        self.pending_for = if pending.is_some() {
            self.pending_for.saturating_add(1)
        } else {
            0
        };
        self.phase = match self.phase {
            Phase::Saving { source, shown } => match pending {
                Some(source) => Phase::Saving {
                    source,
                    shown: shown.saturating_add(1),
                },
                None if shown < MIN_SHOWN => Phase::Saving {
                    source,
                    shown: shown + 1,
                },
                None => Phase::Saved {
                    source,
                    left: SAVED_FOR,
                },
            },
            rest => match pending {
                Some(source) if self.pending_for >= RAISE_AFTER => {
                    Phase::Saving { source, shown: 1 }
                }
                _ => match rest {
                    Phase::Saved { source, left } if left > 1 => Phase::Saved {
                        source,
                        left: left - 1,
                    },
                    _ => Phase::Hidden,
                },
            },
        };
        self.line = match (failed.first(), self.phase) {
            (Some(source), _) => {
                // What failed must not also read as saved once it is answered.
                self.phase = Phase::Hidden;
                Some(Line::Failed(source))
            }
            (None, Phase::Saving { source, .. }) => Some(Line::Saving(source)),
            (None, Phase::Saved { source, .. }) => Some(Line::Saved(source)),
            (None, Phase::Hidden) => None,
        };
        self.line
    }

    /// The line as the last tick left it.
    #[must_use]
    pub fn line(&self) -> Option<Line> {
        self.line
    }
}

/// The first of `ids` the disc words, or the engine's own `own`. An id the disc writes as
/// `Not Used` (Pulse PS2's table does) counts as absent.
fn say(strings: &StringTable, ids: &[&str], own: &str, last: &str) -> String {
    ids.iter()
        .filter_map(|id| strings.get(id))
        .find(|text| !text.is_empty() && !text.eq_ignore_ascii_case("Not Used"))
        .or_else(|| strings.get(own))
        .unwrap_or(last)
        .to_string()
}

/// The words of `line` for a title wording it with `disc`.
#[must_use]
pub fn text(line: Line, disc: &SaveWords, strings: &StringTable) -> String {
    match line {
        Line::Saving(source) => {
            let ids = match source {
                Source::Records => disc.saving,
                Source::Settings => disc.saving_settings,
                Source::Ghost => disc.saving_ghost,
                _ => &[],
            };
            say(strings, ids, words::BUSY, "SAVING")
        }
        Line::Saved(source) => {
            let ids = match source {
                Source::Records | Source::Settings => disc.saved,
                Source::Ghost => disc.saved_ghost,
                _ => &[],
            };
            say(strings, ids, words::DONE, "SAVED")
        }
        Line::Failed(_) => say(strings, &[], words::FAILED_LINE, "SAVE FAILED. TRY AGAIN?"),
    }
}

/// What is asked about a `source` that was not saved: the disc's own question where it has one.
#[must_use]
pub fn question(source: Source, disc: &SaveWords, strings: &StringTable) -> String {
    let ids = match source {
        Source::Records => disc.retry_profile,
        Source::Ghost => disc.retry_ghost,
        _ => &[],
    };
    say(strings, ids, words::FAILED, "SAVE FAILED. TRY AGAIN?")
}

/// The two answers to [`question`], again and leave it: the disc's yes and no where it words
/// both.
#[must_use]
pub fn answers(strings: &StringTable) -> (String, String) {
    let yes = say(strings, &["FE_YES"], "", "");
    let no = say(strings, &["FE_NO"], "", "");
    if yes.is_empty() || no.is_empty() {
        (
            say(strings, &[], words::RETRY, "TRY AGAIN"),
            say(strings, &[], words::DISMISS, "CONTINUE"),
        )
    } else {
        (yes, no)
    }
}

/// The overlay font's glyph height and character width at scale 1, in grid units.
const GLYPH_HEIGHT: f32 = 10.0;
const CHAR_WIDTH: f32 = 6.0;
const SCALE: f32 = 0.75;
const PADDING: f32 = 3.0;
/// The least gap between the box and the grid's sides.
const MARGIN: f32 = 4.0;
const BACKING: [f32; 4] = [0.02, 0.03, 0.05, 0.85];
const TEXT: [f32; 4] = [0.95, 0.96, 1.0, 1.0];
const WARNING: [f32; 4] = [1.0, 0.72, 0.3, 1.0];

/// Where the line stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    /// A tab flush with the top edge, centred: for a race, whose HUD has the lower corners. Low
    /// enough to clear the pickup icon of a split screen's upper view.
    Top,
    /// The right-hand corner: for the menus. `bottom` is the box's lower edge, the grid's height
    /// unless a footer hint reaches the corner.
    Corner { bottom: f32 },
}

/// The line's box `[x, y, width, height]` in a `grid` wide `(width, height)`.
#[must_use]
pub fn bounds(text: &str, grid: (f32, f32), place: Place) -> [f32; 4] {
    let width = (text.chars().count() as f32 * CHAR_WIDTH * SCALE + 2.0 * PADDING)
        .min(grid.0 - 2.0 * MARGIN);
    let height = GLYPH_HEIGHT * SCALE + 2.0 * PADDING;
    match place {
        Place::Top => [(grid.0 - width) * 0.5, 0.0, width, height],
        Place::Corner { bottom } => [grid.0 - width, bottom - height, width, height],
    }
}

/// The corner box's lower edge that keeps it off every one of `taken`, `[x, y, width, height]`
/// in the same grid: the grid's height, or just above whatever reaches the corner.
#[must_use]
pub fn corner_above(text: &str, grid: (f32, f32), taken: &[[f32; 4]]) -> f32 {
    let mut bottom = grid.1;
    loop {
        let [x, y, width, height] = bounds(text, grid, Place::Corner { bottom });
        let top_of_reached = taken
            .iter()
            .filter(|[left, top, wide, high]| {
                *left < x + width && left + wide > x && *top < y + height && top + high > y
            })
            .map(|[_, top, _, _]| *top)
            .reduce(f32::min);
        match top_of_reached {
            Some(top) if top < bottom => bottom = top,
            _ => return bottom,
        }
    }
}

/// The line's box and its words.
#[must_use]
pub fn draw(line: Line, text: &str, grid: (f32, f32), place: Place) -> Vec<Draw> {
    let rect = bounds(text, grid, place);
    vec![
        Draw::Fill {
            rect,
            color: BACKING,
        },
        Draw::Text {
            x: rect[0] + rect[2] * 0.5,
            y: rect[1] + PADDING,
            scale: SCALE,
            color: if matches!(line, Line::Failed(_)) {
                WARNING
            } else {
                TEXT
            },
            border: None,
            align: Align::Centre,
            text: text.to_string(),
            wrap_width: None,
        },
    ]
}

#[cfg(test)]
mod tests;
