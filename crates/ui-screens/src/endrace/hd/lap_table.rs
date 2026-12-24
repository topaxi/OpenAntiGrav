//! HD's lap tables: `0x0022c068`'s mode-10 (Speed Lap) and mode-5 (Time Trial) frame and
//! headers, with the rows of `0x00227b30` and `0x002239a8`
//! (`docs/ghidra/functions/ps3-hdfury-eu/speed-lap-end.md`, "The results table" and "Time Trial's
//! table"). Positions are the grid `Item`'s own, as the race grid's are.

use oag_ui::language::StringTable;
use oag_ui::screen::Screen;

use super::super::{LapSplit, LapTable};
use super::{GRID_HEAD_Y, find_block, format_ticks};

/// Where one mode's filler puts its rows.
struct Rows {
    most: usize,
    top: f32,
    pitch: f32,
    /// Lap number, time, speedup pads.
    column_x: [f32; 3],
}

const SPEED_LAP: Rows = Rows {
    most: 7,
    top: 94.0,
    pitch: 41.0,
    column_x: [40.0, 238.0, 516.0],
};
const TIME_TRIAL: Rows = Rows {
    most: 5,
    top: 96.0,
    pitch: 51.0,
    column_x: [40.0, 240.0, 516.0],
};
/// Time Trial's total row, on `GridBottomBlock`.
const TOTAL_Y: f32 = 360.0;
const HIGHLIGHT_TOP: f32 = 92.0;
/// `GridHead4` is hidden.
pub(super) const HEADS: [(&str, f32, f32, Option<&str>); 3] = [
    ("GridHead1", 0.0, 190.0, Some("IG_HUD_LAP")),
    ("GridHead2", 198.0, 270.0, Some("IG_HUD_TIME")),
    ("GridHead3", 476.0, 315.0, Some("MSC_SPEED_PADS")),
];

/// The laps a run shows and where the grid sits.
pub(super) struct LapGrid<'a> {
    pub(super) origin: (f32, f32),
    table: &'a LapTable,
}

impl<'a> LapGrid<'a> {
    pub(super) fn of(table: &'a LapTable, screen: &Screen) -> Option<Self> {
        let head = find_block(screen, "GridHead1")?;
        Some(Self {
            origin: (head.x, head.y - GRID_HEAD_Y),
            table,
        })
    }

    fn rows(&self) -> (&'static Rows, &'a [LapSplit]) {
        let (rows, laps) = match self.table {
            LapTable::SpeedLap(laps) => (&SPEED_LAP, laps),
            LapTable::TimeTrial { laps, .. } => (&TIME_TRIAL, laps),
        };
        (rows, &laps[..laps.len().min(rows.most)])
    }

    /// Whether this mode hides the frame's fill `name`: Speed Lap's rows run into the bottom
    /// block, which is what Time Trial's total row stands on.
    pub(super) fn hides(&self, name: Option<&str>) -> bool {
        match name {
            Some("GridTopBar") => true,
            Some("GridBottomBlock") => matches!(self.table, LapTable::SpeedLap(_)),
            _ => false,
        }
    }

    /// The row of a Speed Lap's fastest lap, `None` before any. Time Trial marks none.
    pub(super) fn best_row(&self) -> Option<usize> {
        let LapTable::SpeedLap(_) = self.table else {
            return None;
        };
        let (_, laps) = self.rows();
        (0..laps.len()).min_by_key(|&row| laps[row].ticks)
    }

    /// Where `GridHighlight` sits, `None` with no lap to mark.
    pub(super) fn highlight_y(&self) -> Option<f32> {
        self.best_row()
            .map(|row| self.origin.1 + HIGHLIGHT_TOP + row as f32 * SPEED_LAP.pitch)
    }

    /// Cell `Grid{col}.{row}`: its text and place.
    pub(super) fn cell(&self, col: usize, row: usize) -> Option<(String, f32, f32)> {
        let (rows, laps) = self.rows();
        let lap = laps.get(row)?;
        let content = match col {
            0 => lap.lap.to_string(),
            1 => format_ticks(u64::from(lap.ticks)),
            2 => lap.boosts?.to_string(),
            _ => return None,
        };
        Some((
            content,
            self.origin.0 + rows.column_x[col],
            self.origin.1 + rows.top + row as f32 * rows.pitch,
        ))
    }

    /// Time Trial's total row, `Grid{col}.h`: its text and place.
    pub(super) fn total_cell(
        &self,
        name: &str,
        strings: &StringTable,
    ) -> Option<(String, f32, f32)> {
        let LapTable::TimeTrial { laps, total_ticks } = self.table else {
            return None;
        };
        let (col, content) = match name {
            "Grid0.h" => (0, strings.get_or_id("IG_HUD_TOTAL").to_string()),
            "Grid1.h" => (1, format_ticks((*total_ticks)?)),
            "Grid2.h" => (
                2,
                laps.iter()
                    .filter_map(|lap| lap.boosts)
                    .sum::<u32>()
                    .to_string(),
            ),
            _ => return None,
        };
        Some((
            content,
            self.origin.0 + TIME_TRIAL.column_x[col],
            self.origin.1 + TOTAL_Y,
        ))
    }

    pub(super) fn head_text(strings: &StringTable, caption: Option<&str>) -> String {
        caption.map_or_else(String::new, |id| strings.get_or_id(id).to_string())
    }
}

#[cfg(test)]
mod tests;
