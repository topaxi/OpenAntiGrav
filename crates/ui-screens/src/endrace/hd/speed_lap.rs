//! HD's Speed Lap table: `0x0022c068`'s mode-10 frame and headers, `0x00227b30`'s rows
//! (`docs/ghidra/functions/ps3-hdfury-eu/speed-lap-end.md`, "The results table"). Positions are
//! the grid `Item`'s own, as the race grid's are.

use oag_ui::language::StringTable;
use oag_ui::screen::Screen;

use super::super::LapSplit;
use super::{GRID_HEAD_Y, find_block, format_ticks};

/// The most laps the table has rows for.
const ROWS: usize = 7;
const ROW_TOP: f32 = 94.0;
const ROW_PITCH: f32 = 41.0;
const HIGHLIGHT_TOP: f32 = 92.0;
/// Lap number, time, speedup pads.
const COLUMN_X: [f32; 3] = [40.0, 238.0, 516.0];
/// `GridHead4` is hidden.
pub(super) const HEADS: [(&str, f32, f32, Option<&str>); 3] = [
    ("GridHead1", 0.0, 190.0, Some("IG_HUD_LAP")),
    ("GridHead2", 198.0, 270.0, Some("IG_HUD_TIME")),
    ("GridHead3", 476.0, 315.0, Some("MSC_SPEED_PADS")),
];

/// The laps a Speed Lap run shows and where the grid sits.
pub(super) struct SpeedLapGrid<'a> {
    pub(super) origin: (f32, f32),
    laps: &'a [LapSplit],
}

impl<'a> SpeedLapGrid<'a> {
    pub(super) fn of(laps: &'a [LapSplit], screen: &Screen) -> Option<Self> {
        let head = find_block(screen, "GridHead1")?;
        Some(Self {
            origin: (head.x, head.y - GRID_HEAD_Y),
            laps: &laps[..laps.len().min(ROWS)],
        })
    }

    /// The row of the fastest lap, `None` before any lap.
    pub(super) fn best_row(&self) -> Option<usize> {
        (0..self.laps.len()).min_by_key(|&row| self.laps[row].ticks)
    }

    /// Where `GridHighlight` sits, `None` with no lap to mark.
    pub(super) fn highlight_y(&self) -> Option<f32> {
        self.best_row()
            .map(|row| self.origin.1 + HIGHLIGHT_TOP + row as f32 * ROW_PITCH)
    }

    /// Cell `Grid{col}.{row}`: its text and place.
    pub(super) fn cell(&self, col: usize, row: usize) -> Option<(String, f32, f32)> {
        let lap = self.laps.get(row)?;
        let content = match col {
            0 => lap.lap.to_string(),
            1 => format_ticks(u64::from(lap.ticks)),
            2 => lap.boosts?.to_string(),
            _ => return None,
        };
        Some((
            content,
            self.origin.0 + COLUMN_X[col],
            self.origin.1 + ROW_TOP + row as f32 * ROW_PITCH,
        ))
    }

    pub(super) fn head_text(strings: &StringTable, caption: Option<&str>) -> String {
        caption.map_or_else(String::new, |id| strings.get_or_id(id).to_string())
    }
}

#[cfg(test)]
mod tests;
