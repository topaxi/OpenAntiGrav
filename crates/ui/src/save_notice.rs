//! The save notice: an icon in the top right corner while a slow save runs, and a line that
//! says a save failed (`docs/ui/save-notice.md`).
//!
//! Plain state over ticks: no thread, clock or file. The caller says which sources are writing
//! and which failed, once a tick at 60 Hz, draws the title's picture at [`icon_rect`] with its
//! pulse's alpha, and words the failure with [`failed_text`].

use oag_title::save_icon::{Pulse, SaveIcon, Spot};
use oag_title::save_words::SaveWords;

use crate::frontend::{Align, Draw};
use crate::language::StringTable;

/// The icon's entry in a sheet of pictures.
pub const SHEET_ICON: &str = "save-icon/profile";

/// A save still running after this many ticks raises the icon.
pub const RAISE_AFTER: u32 = 30;
/// The shortest time the icon stays up, in ticks.
pub const MIN_SHOWN: u32 = 60;

/// The ids of the engine's own words, in `assets/ui/strings/english.toml`.
pub mod words {
    /// The prompt's question where the disc words none.
    pub const FAILED: &str = "OAG_SAVE_FAILED";
    /// The line of a save that failed, which is up where there is nothing to answer too.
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
    /// Every source, in the order one of several is named.
    pub const ALL: [Self; 7] = [
        Self::Records,
        Self::Ghost,
        Self::Settings,
        Self::Replay,
        Self::Music,
        Self::Pilot,
        Self::Keep,
    ];

    /// Whether a slow write of this source raises the icon. The others only report failures.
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

/// What is on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Notice {
    /// This source is being saved: the icon.
    Saving {
        /// What is being written.
        source: Source,
        /// Ticks since the icon came up, which its title's pulse turns into opacity.
        ticks: u32,
    },
    /// This source was not saved: the line.
    Failed(Source),
}

/// The notice's state between ticks.
#[derive(Debug, Clone, Default)]
pub struct SaveNotice {
    pending_for: u32,
    /// The source the icon stands for and how many ticks it has been up.
    shown: Option<(Source, u32)>,
    notice: Option<Notice>,
}

impl SaveNotice {
    /// One tick: `pending` are the sources being written now, `failed` those whose last write
    /// failed and has not been answered. A failure shows at once, whatever else runs.
    pub fn tick(&mut self, pending: Sources, failed: Sources) -> Option<Notice> {
        let pending = pending.progress();
        self.pending_for = if pending.is_some() {
            self.pending_for.saturating_add(1)
        } else {
            0
        };
        self.shown = match (self.shown, pending) {
            (Some((_, shown)), Some(source)) => Some((source, shown.saturating_add(1))),
            (Some((source, shown)), None) if shown < MIN_SHOWN => Some((source, shown + 1)),
            (None, Some(source)) if self.pending_for >= RAISE_AFTER => Some((source, 1)),
            _ => None,
        };
        self.notice = match failed.first() {
            Some(source) => {
                // The icon does not come back for what failed once it is answered.
                self.shown = None;
                Some(Notice::Failed(source))
            }
            None => self.shown.map(|(source, shown)| Notice::Saving {
                source,
                ticks: shown - 1,
            }),
        };
        self.notice
    }

    /// The notice as the last tick left it.
    #[must_use]
    pub fn notice(&self) -> Option<Notice> {
        self.notice
    }
}

/// Which failure the menus are asking about, so that one question is up at a time.
#[derive(Debug, Clone, Default)]
pub struct Asking {
    asked: Option<Source>,
}

impl Asking {
    /// The source to ask about now, if any. `showing` is the source of the save prompt on
    /// screen and `free` whether the menus can take a prompt. A prompt that went away without an
    /// answer leaves its failure, which is asked again once the menus are free.
    pub fn ask(
        &mut self,
        failed: Sources,
        showing: Option<Source>,
        free: bool,
    ) -> Option<Source> {
        if let Some(asked) = self.asked {
            if showing != Some(asked) {
                self.asked = None;
            }
            return None;
        }
        let source = failed.first().filter(|_| free)?;
        self.asked = Some(source);
        Some(source)
    }

    /// The source the prompt on screen asks about, whose line is not drawn under it.
    #[must_use]
    pub fn asked(&self) -> Option<Source> {
        self.asked
    }

    /// The prompt was answered.
    pub fn answered(&mut self) {
        self.asked = None;
    }
}

/// Where the icon stands and how opaque it is `ticks` after it came up, on the title's own
/// `icon`, over a race or a menu. Without a title, 2048's.
#[must_use]
pub fn icon_look(icon: Option<SaveIcon>, racing: bool, ticks: u32) -> (Spot, f32) {
    let spot = match icon {
        Some(icon) if racing => icon.race,
        Some(icon) => icon.menu,
        None => Spot::CORNER,
    };
    (spot, icon.map_or(Pulse::VITA, |icon| icon.pulse).alpha(ticks))
}

/// Where a failure's line stands: at the top of a race, else in the right-hand corner above any
/// of the `footer` boxes that reaches it.
#[must_use]
pub fn failed_place(racing: bool, text: &str, grid: (f32, f32), footer: &[[f32; 4]]) -> Place {
    if racing {
        Place::Top
    } else {
        Place::Corner {
            bottom: corner_above(text, grid, footer),
        }
    }
}

/// 2048's screen and the icon's height on it.
const PANEL_HEIGHT: f32 = 544.0;
const PANEL_WIDTH: f32 = 960.0;
const ICON_HEIGHT: f32 = 64.0;

/// The icon's box `[x, y, width, height]` in a `grid` of square units `(width, height)`, for a
/// picture `aspect` times as wide as it is tall, at `spot`. Measured against the picture: 2048's
/// screen shape fitted into the grid, which is where the menus and HUD stand in a window of
/// another shape.
#[must_use]
pub fn icon_rect(grid: (f32, f32), aspect: f32, spot: Spot) -> [f32; 4] {
    let scale = (grid.0 / PANEL_WIDTH).min(grid.1 / PANEL_HEIGHT);
    let (wide, high) = (PANEL_WIDTH * scale, PANEL_HEIGHT * scale);
    let (left, top) = ((grid.0 - wide) * 0.5, (grid.1 - high) * 0.5);
    let height = ICON_HEIGHT * scale;
    let width = height * aspect;
    [
        left + wide - f32::from(spot.right) * scale - width,
        top + f32::from(spot.top) * scale,
        width,
        height,
    ]
}

/// The icon's picture at `rect`, `uv` naming it in the caller's sheet.
#[must_use]
pub fn draw_icon(rect: [f32; 4], uv: [f32; 4], alpha: f32) -> Draw {
    Draw::Sprite {
        rect,
        uv,
        color: [1.0, 1.0, 1.0, alpha],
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

/// The line of a save that failed.
#[must_use]
pub fn failed_text(strings: &StringTable) -> String {
    say(strings, &[], words::FAILED_LINE, "SAVE FAILED")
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

/// The failure line's box and its words.
#[must_use]
pub fn draw(text: &str, grid: (f32, f32), place: Place) -> Vec<Draw> {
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
            color: WARNING,
            border: None,
            align: Align::Centre,
            text: text.to_string(),
            wrap_width: None,
        },
    ]
}

#[cfg(test)]
mod tests;
