//! The replay viewer's screen: a bar with the built prefix and the playhead, five controls and
//! the banner for a build that stops matching the recording. The rules of playback and seeking
//! are `oag_raceplay::viewer`; this is what is drawn over the picture and what a click on it
//! means.
//!
//! Everything is in the overlay grid, over the surface, as photo mode's screen is
//! (`crate::photo`). **Chosen, not measured:** the layout and the words.

pub mod touch_layout;

use oag_ui::frontend::{Align, Draw};
use oag_ui::hints::Entry;

/// The ids of the screen's words, in `assets/ui/strings/english.toml`.
pub mod strings {
    pub const OPENING: &str = "OAG_REPLAY_OPENING";
    pub const MISMATCH: &str = "OAG_REPLAY_MISMATCH";
    pub const STOPPED: &str = "OAG_REPLAY_STOPPED";
    pub const PLAY: &str = "OAG_REPLAY_PLAY";
    pub const PAUSE: &str = "OAG_REPLAY_PAUSE";
    pub const EXIT: &str = "OAG_REPLAY_EXIT";
    pub const PHOTO: &str = "OAG_REPLAY_PHOTO";
    pub const SPEED: &str = "OAG_REPLAY_SPEED";
    pub const SKIP: &str = "OAG_REPLAY_SKIP";
    pub const ENDED: &str = "OAG_REPLAY_ENDED";
    pub const POSE_VIEW: &str = "OAG_REPLAY_POSE_VIEW";
    pub const POSE_END: &str = "OAG_REPLAY_POSE_END";
    pub const CRAFT: &str = "OAG_REPLAY_CRAFT";
    pub const HUD: &str = "OAG_REPLAY_HUD";
    pub const SCRUB: &str = "OAG_REPLAY_SCRUB";
    pub const JOG: &str = "OAG_REPLAY_JOG";
    pub const CAMERA: &str = "OAG_REPLAY_CAMERA";
}

/// A line of text over whatever is on screen, in a band across the middle of `grid`: what a
/// dropped screenshot that did not open says. The text wraps inside nine tenths of the width.
#[must_use]
pub fn notice_draw(grid: (f32, f32), text: &str) -> Vec<Draw> {
    let width = grid.0 * 0.9;
    let lines = (text.chars().count() as f32 * CHAR_WIDTH / width)
        .ceil()
        .max(1.0);
    let height = LINE * lines + 10.0;
    let top = (grid.1 - height) / 2.0;
    vec![
        Draw::Fill {
            rect: [0.0, top, grid.0, height],
            color: WARNING,
        },
        Draw::Text {
            x: grid.0 / 2.0,
            y: top + 5.0,
            scale: SCALE,
            color: TEXT,
            border: None,
            align: Align::Centre,
            text: text.to_string(),
            wrap_width: Some(width),
        },
    ]
}

/// What can be clicked, in the order the chips are drawn, and the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// Play, or pause.
    Play,
    /// Five seconds back.
    Back,
    /// Five seconds on.
    Forward,
    /// The next speed.
    Speed,
    /// Open photo mode at the tick on screen.
    Photo,
    /// Leave the viewer.
    Exit,
    /// The bar: a click seeks to where it lands.
    Bar,
    /// The race's HUD, on or off (touch layout only).
    Hud,
    /// The next camera view (touch layout only).
    Camera,
    /// The previous craft (touch layout only).
    Previous,
    /// The next craft (touch layout only).
    Next,
}

/// The chips, in order.
pub const CHIPS: [Control; 6] = [
    Control::Play,
    Control::Back,
    Control::Forward,
    Control::Speed,
    Control::Photo,
    Control::Exit,
];

const MARGIN: f32 = 8.0;
const GAP: f32 = 4.0;
const CHIP_WIDTH: f32 = 46.0;
const CHIP_HEIGHT: f32 = 14.0;
const BAR_HEIGHT: f32 = 5.0;
/// The lines of keys under the chips, the time's line included.
const KEY_LINES: usize = 2;
/// How far the bar is drawn in from each end of the chip row: the HUD's lap box and position
/// reach under the row's ends on a narrower aspect than the PSP's.
const BAR_INSET: f32 = 20.0;
const BAND: [f32; 4] = [0.0, 0.0, 0.0, 0.6];
const TRACK: [f32; 4] = [1.0, 1.0, 1.0, 0.18];
const BUILT: [f32; 4] = [1.0, 1.0, 1.0, 0.38];
const PLAYED: [f32; 4] = [0.35, 0.8, 1.0, 1.0];
const WARNING: [f32; 4] = [0.85, 0.35, 0.05, 0.9];
const TEXT: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const SCALE: f32 = 0.75;
const LINE: f32 = 9.5;
/// What a character of the viewer's text is wide at [`SCALE`], for sizing a band to its text.
const CHAR_WIDTH: f32 = 4.7;

/// Where a chip sits on the overlay grid `grid` (width, height): `[x, y, w, h]`. The chips are a
/// row across the top, centred, between the lap box and the position of every title's HUD; the
/// bottom of the picture is the HUD's own (times, speed, shield), so nothing of ours goes there.
#[must_use]
pub fn chip_rect(chip: Control, grid: (f32, f32)) -> [f32; 4] {
    chip_over(chip, grid, false)
}

/// [`chip_rect`], hard against the top edge over a results page, whose title is just below.
fn chip_over(chip: Control, grid: (f32, f32), results: bool) -> [f32; 4] {
    let index = CHIPS.iter().position(|&c| c == chip).unwrap_or(0);
    [
        (grid.0 - row_width()) / 2.0 + index as f32 * (CHIP_WIDTH + GAP),
        top(results),
        CHIP_WIDTH,
        CHIP_HEIGHT,
    ]
}

/// Where the row of chips starts.
fn top(results: bool) -> f32 {
    if results { 1.0 } else { MARGIN }
}

/// The width of the row of chips.
fn row_width() -> f32 {
    CHIP_WIDTH * CHIPS.len() as f32 + GAP * (CHIPS.len() - 1) as f32
}

/// Where the bar sits: `[x, y, w, h]`, a thin strip under the lines of keys, centred under the
/// chips and inset from their ends. The top is the one band no title's HUD uses at this width
/// on any aspect; the bottom edge is the HUD's current time and shield.
#[must_use]
pub fn bar_rect(grid: (f32, f32)) -> [f32; 4] {
    bar_under(grid, KEY_LINES)
}

/// [`bar_rect`] over a results page, which the lines of keys would cover: the bar sits straight
/// under the chips, at the top edge.
#[must_use]
pub fn bar_rect_compact(grid: (f32, f32)) -> [f32; 4] {
    bar_under(grid, 0)
}

fn bar_under(grid: (f32, f32), lines: usize) -> [f32; 4] {
    [
        (grid.0 - row_width()) / 2.0 + BAR_INSET,
        top(lines == 0) + CHIP_HEIGHT + LINE * lines as f32 + if lines == 0 { 1.0 } else { 7.0 },
        row_width() - 2.0 * BAR_INSET,
        BAR_HEIGHT,
    ]
}

/// What a point on the grid is over, if anything. The bar is taller to the pointer than it is
/// drawn, so a finger lands on it.
#[must_use]
pub fn control_at(grid: (f32, f32), at: (f32, f32), results: bool) -> Option<Control> {
    let inside = |[x, y, w, h]: [f32; 4]| at.0 >= x && at.0 < x + w && at.1 >= y && at.1 < y + h;
    let [x, y, w, h] = if results {
        bar_rect_compact(grid)
    } else {
        bar_rect(grid)
    };
    if inside([x, y - 3.0, w, h + 6.0]) {
        return Some(Control::Bar);
    }
    CHIPS
        .into_iter()
        .find(|&chip| inside(chip_over(chip, grid, results)))
}

/// The tick a click at `x` on the bar means, out of `ticks`.
#[must_use]
pub fn tick_at(grid: (f32, f32), x: f32, ticks: u64) -> u64 {
    let [left, _, width, _] = bar_rect(grid);
    let fraction = ((x - left) / width).clamp(0.0, 1.0);
    (fraction as f64 * ticks as f64).round() as u64
}

/// `m:ss` of a tick count at 60 ticks a second.
#[must_use]
pub fn clock(ticks: u64) -> String {
    let seconds = ticks / 60;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// What a frame of the viewer shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    /// The playhead.
    pub at: u64,
    /// The recording's length.
    pub ticks: u64,
    /// The last tick built, `None` while the opening pass has not cut the first keyframe.
    pub built: Option<u64>,
    /// The viewer is not yet on the tick it opens on, and says so.
    pub opening: bool,
    /// Playing, not paused.
    pub playing: bool,
    /// The speed in sixteenths of real time.
    pub speed: u32,
    /// The tick the build stops matching the recording at, when it does.
    pub mismatch: Option<u64>,
    /// The playhead has reached the end of what can be played.
    pub at_end: bool,
    /// The race's results page is up: only the chips and the bar are drawn over it.
    pub results: bool,
    /// The playhead is past what the build reproduces, in the recorded poses.
    pub pose_view: bool,
    /// The pose track ends before the recording does: its end is named, not shown as the end
    /// of the replay.
    pub track_short: bool,
    /// Why the race was never rebuilt (a mod it needs is not here), said in place of the
    /// build-mismatch line.
    pub reason: Option<String>,
}

/// The speed as the chip says it: `1X`, `0.5X`.
#[must_use]
pub fn speed_label(speed: u32) -> String {
    match speed {
        16 => "1X".to_string(),
        8 => "0.5X".to_string(),
        other => format!("{}X", other / 16),
    }
}

/// Where the lines of keys are centred.
fn key_centre(grid: (f32, f32)) -> f32 {
    let first = chip_rect(Control::Play, grid);
    let last = chip_rect(Control::Exit, grid);
    (first[0] + last[0] + last[2]) / 2.0
}

/// The lines under the chips: the time, with the first line of keys beside it, then the rest.
fn key_lines(view: &View, keys: &[Vec<Entry>]) -> Vec<Vec<Entry>> {
    let time = format!("{} / {}", clock(view.at), clock(view.ticks));
    let mut first = vec![Entry::new(None, time)];
    for (i, entry) in keys.first().into_iter().flatten().enumerate() {
        first.push(if i == 0 {
            entry.clone().after("    ")
        } else {
            entry.clone()
        });
    }
    std::iter::once(first)
        .chain(keys.iter().skip(1).cloned())
        .take(KEY_LINES)
        .collect()
}

/// The hints among the lines of keys: an entry that names one control is a click target.
#[must_use]
pub fn legend_hints(
    view: &View,
    grid: (f32, f32),
    keys: &[Vec<Entry>],
) -> Vec<oag_ui::hints::Hint> {
    if view.results {
        return Vec::new();
    }
    let first = chip_rect(Control::Play, grid);
    let lines = key_lines(view, keys);
    let placed: Vec<oag_ui::hints::Line> = lines
        .iter()
        .enumerate()
        .map(|(i, entries)| oag_ui::hints::Line {
            entries,
            x: key_centre(grid),
            y: first[1] + CHIP_HEIGHT + 2.0 + LINE * i as f32 + 2.0,
            align: Align::Centre,
            height: LINE,
        })
        .collect();
    oag_ui::hints::legend(oag_ui::font::builtin(), SCALE, &placed)
}

/// The screen over the picture, as draws in `grid`; `say` is the text of a project id and
/// `keys` the lines of what the keys do: the first beside the time, the rest under it.
#[must_use]
pub fn draw_list(
    view: &View,
    grid: (f32, f32),
    say: &dyn Fn(&str) -> String,
    keys: &[Vec<Entry>],
) -> Vec<Draw> {
    let text = |x: f32, y: f32, text: String, align: Align| Draw::Text {
        x,
        y,
        scale: SCALE,
        color: TEXT,
        border: None,
        align,
        text,
        wrap_width: None,
    };
    let mut list = Vec::new();
    let [x, y, w, h] = if view.results {
        bar_rect_compact(grid)
    } else {
        bar_rect(grid)
    };
    let fraction = |tick: u64| {
        if view.ticks == 0 {
            0.0
        } else {
            (tick.min(view.ticks) as f32 / view.ticks as f32).clamp(0.0, 1.0)
        }
    };
    list.push(Draw::Fill {
        rect: [x - 2.0, y - 2.0, w + 4.0, h + 4.0],
        color: BAND,
    });
    list.push(Draw::Fill {
        rect: [x, y, w, h],
        color: TRACK,
    });
    if let Some(built) = view.built {
        list.push(Draw::Fill {
            rect: [x, y, w * fraction(built), h],
            color: BUILT,
        });
    }
    list.push(Draw::Fill {
        rect: [x, y, w * fraction(view.at), h],
        color: PLAYED,
    });
    list.push(Draw::Fill {
        rect: [x + w * fraction(view.at) - 1.0, y - 2.0, 2.0, h + 4.0],
        color: TEXT,
    });
    let first = chip_rect(Control::Play, grid);
    let centre = key_centre(grid);
    let lines = if view.results {
        Vec::new()
    } else {
        key_lines(view, keys)
    };
    for (i, line) in lines.iter().enumerate() {
        let line = oag_ui::hints::line_text(line);
        let width = line.chars().count() as f32 * CHAR_WIDTH + 12.0;
        let y = first[1] + CHIP_HEIGHT + 2.0 + LINE * i as f32;
        list.push(Draw::Fill {
            rect: [centre - width / 2.0, y, width, LINE + 2.0],
            color: BAND,
        });
        list.push(text(centre, y + 2.0, line, Align::Centre));
    }
    for chip in CHIPS {
        let rect = chip_over(chip, grid, view.results);
        let label = match chip {
            Control::Play => say(if view.playing && !view.at_end {
                strings::PAUSE
            } else {
                strings::PLAY
            }),
            Control::Back => format!("-{}", say(strings::SKIP)),
            Control::Forward => format!("+{}", say(strings::SKIP)),
            Control::Speed => speed_label(view.speed),
            Control::Photo => say(strings::PHOTO),
            Control::Exit => say(strings::EXIT),
            Control::Bar | Control::Hud | Control::Camera | Control::Previous | Control::Next => {
                String::new()
            }
        };
        list.push(Draw::Fill { rect, color: BAND });
        list.push(text(
            rect[0] + rect[2] / 2.0,
            rect[1] + 3.0,
            label,
            Align::Centre,
        ));
    }
    list.extend(banners(view, grid, say, y + h));
    list
}

/// The opening line, the mismatch banner and the end line, under `bar_bottom`.
fn banners(
    view: &View,
    grid: (f32, f32),
    say: &dyn Fn(&str) -> String,
    bar_bottom: f32,
) -> Vec<Draw> {
    let text = |x: f32, y: f32, text: String, align: Align| Draw::Text {
        x,
        y,
        scale: SCALE,
        color: TEXT,
        border: None,
        align,
        text,
        wrap_width: None,
    };
    let mut list = Vec::new();
    if view.opening {
        list.push(Draw::Fill {
            rect: [0.0, grid.1 * 0.5 - 10.0, grid.0, 20.0],
            color: BAND,
        });
        list.push(text(
            grid.0 / 2.0,
            grid.1 * 0.5 - 4.0,
            say(strings::OPENING),
            Align::Centre,
        ));
    }
    if let Some(stops) = view.mismatch {
        let top = bar_bottom + 6.0;
        list.push(Draw::Fill {
            rect: [0.0, top, grid.0, 2.0 * LINE + 6.0],
            color: WARNING,
        });
        list.push(text(
            grid.0 / 2.0,
            top + 3.0,
            view.reason
                .clone()
                .unwrap_or_else(|| say(strings::MISMATCH).replace("%s", &clock(stops))),
            Align::Centre,
        ));
        let line = if view.pose_view && view.at_end && view.track_short {
            Some(strings::POSE_END)
        } else if view.pose_view {
            Some(strings::POSE_VIEW)
        } else {
            view.at_end.then_some(strings::STOPPED)
        };
        if let Some(id) = line {
            list.push(text(grid.0 / 2.0, top + 3.0 + LINE, say(id), Align::Centre));
        }
    } else if view.at_end && !view.results {
        list.push(text(
            grid.0 / 2.0,
            grid.1 * 0.5 - 4.0,
            say(strings::ENDED),
            Align::Centre,
        ));
    }
    list
}

#[cfg(test)]
mod tests;
