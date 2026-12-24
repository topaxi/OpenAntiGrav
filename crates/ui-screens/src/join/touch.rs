//! The rows while a finger is what spoke last ([`Skin::touch_rows`]): each a finger tall, and
//! scrolled where they do not all fit above the footer.

use oag_ui::frontend::{Align, Draw};
use oag_ui::menu::{Frame, Skin};
use oag_ui::pointer::Pointer;

use super::{Join, Layout, ROWS_BOTTOM, Row, WRAPPED_HINT_ROWS, row_blocks_in};

/// The least a row is, as a share of the grid's height: 7 mm on a 6.2 inch phone in landscape
/// is 0.106 of it, and HD draws its menus at nine tenths of the grid. **Chosen, not measured.**
pub(crate) const TOUCH_ROW: f32 = 0.12;

/// The fewest rows a scrolled list shows: one alone does not read as a list.
const SCROLLED_ROWS: usize = 2;

/// Seconds between two pointer ticks.
const TICK: f32 = 1.0 / 60.0;

/// Which part of its line a row takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    Whole,
    /// The second of the two pinned rows.
    Right,
}

impl Layout {
    /// These rows made [`TOUCH_ROW`] tall, the text kept at its size and centred in them, and as
    /// many shown as end above the footer. Where they do not all fit, the START and BACK at the
    /// end take the last line between them and the rows above scroll, two of them at the least.
    pub(super) fn tall(mut self, rows: &[Row], height: f32) -> Self {
        let usual = self.text_line;
        let pitch = self.line;
        let line = (height * TOUCH_ROW).max(pitch);
        let below = match (self.hint_below, self.hint_wraps) {
            (_, true) => WRAPPED_HINT_ROWS,
            (true, false) => 0.7,
            (false, false) => 0.0,
        } + self.footnote_rows();
        let bottom = self.floor.map_or(height * ROWS_BOTTOM, |floor| {
            floor.min(height * ROWS_BOTTOM)
        });
        let room = bottom - self.top - below * usual;
        let fit = (room / line).floor().max(1.0) as usize;
        if rows.len() <= fit {
            self.visible = rows.len();
        } else {
            self.pinned = rows
                .iter()
                .rev()
                .take_while(|row| matches!(row, Row::Start | Row::Back))
                .count();
            self.visible = fit
                .saturating_sub(usize::from(self.pinned > 0))
                .max(SCROLLED_ROWS);
        }
        match self.blocks.as_mut() {
            Some(blocks) => {
                let taller = blocks.height * line / pitch;
                self.text_pad += (taller - blocks.height) * 0.5;
                blocks.height = taller;
            }
            None => self.text_pad += (line - pitch) * 0.5,
        }
        self.line = line;
        self
    }

    /// The lines `rows` rows take on the screen.
    pub(super) fn lines(&self, rows: usize) -> usize {
        let scrolled = (rows - self.pinned).saturating_sub(self.first);
        scrolled.min(self.visible) + usize::from(self.pinned > 0)
    }

    /// The line and side row `index` of `rows` is drawn on, `None` while it is scrolled away.
    pub(super) fn place(&self, index: usize, rows: usize) -> Option<(usize, Side)> {
        let scrolled = rows - self.pinned;
        if index >= scrolled {
            let side = if index == scrolled {
                Side::Whole
            } else {
                Side::Right
            };
            return Some((self.lines(rows) - 1, side));
        }
        let line = index.checked_sub(self.first)?;
        (line < self.visible).then_some((line, Side::Whole))
    }

    /// The row a tap on `line` at `x` lands on.
    pub(super) fn row_on(&self, line: usize, x: f32, rows: usize) -> usize {
        if self.pinned == 0 || line + 1 < self.lines(rows) {
            return self.first + line;
        }
        let split = self
            .blocks
            .as_ref()
            .map_or(self.width * 0.5, |blocks| blocks.value_x);
        rows - self.pinned + usize::from(self.pinned > 1 && x >= split)
    }

    /// Where a row's label is drawn.
    pub(super) fn label_at(&self, side: Side) -> (f32, Align) {
        match (side, &self.blocks) {
            (Side::Whole, _) => (self.text_x, Align::Left),
            (Side::Right, Some(blocks)) => (blocks.value_x + self.text_x - blocks.x, Align::Left),
            (Side::Right, None) => (self.right_x, Align::Right),
        }
    }

    /// A thin bar beside scrolled rows, saying there are more and where these are in them.
    pub(super) fn scroll_mark(&self, rows: usize, ink: [f32; 4]) -> Vec<Draw> {
        let scrolled = rows - self.pinned;
        if self.visible >= scrolled {
            return Vec::new();
        }
        let x = self
            .blocks
            .as_ref()
            .map_or(self.right_x, |blocks| blocks.value_x + blocks.value_width)
            + self.width * 0.008;
        let height = self.visible as f32 * self.line;
        let bar = |from: f32, tall: f32, alpha: f32| Draw::Fill {
            rect: [x, self.top + from, self.width * 0.006, tall],
            color: [ink[0], ink[1], ink[2], ink[3] * alpha],
        };
        let each = height / scrolled as f32;
        vec![
            bar(0.0, height, 0.25),
            bar(self.first as f32 * each, self.visible as f32 * each, 1.0),
        ]
    }
}

impl Join {
    /// The first of the `scrolled` rows shown: the window's, moved to hold the cursor.
    pub(super) fn first_shown(&self, visible: usize, scrolled: usize) -> usize {
        self.window.first(self.anchor(scrolled), visible, scrolled)
    }

    /// The row the window keeps on screen: the cursor's where it is one that scrolls, else
    /// the window's own first.
    fn anchor(&self, scrolled: usize) -> usize {
        let rows = self.rows();
        self.cursor()
            .and_then(|row| rows.iter().position(|r| *r == row))
            .filter(|at| *at < scrolled)
            .unwrap_or_else(|| self.window.top().min(scrolled.saturating_sub(1)))
    }

    /// The boxes of the pinned line: START in the label's block and BACK in the value's.
    pub(super) fn pinned_blocks(&self, layout: &Layout, frame: &Frame, rows: &[Row]) -> Vec<Draw> {
        let mut out = Vec::new();
        let (Some(blocks), true) = (layout.blocks.as_ref(), layout.pinned > 0) else {
            return out;
        };
        for (n, row) in rows[rows.len() - layout.pinned..].iter().enumerate() {
            let mut one = layout.clone();
            one.top += (layout.lines(rows.len()) - 1) as f32 * layout.line;
            if n > 0
                && let Some(one) = one.blocks.as_mut()
            {
                one.x = blocks.value_x;
                one.label_width = blocks.value_width;
            }
            let hovered = self.cursor() == Some(*row);
            out.extend(row_blocks_in(&one, frame, &[(hovered, false)]));
        }
        out
    }

    /// One tick of the wheel and of a finger's drag on rows that do not all fit. Returns the
    /// pointer as the rows should read it.
    pub(super) fn scroll(&mut self, pointer: &Pointer, skin: &Skin) -> Pointer {
        let layout = self.layout(skin);
        let visible = layout.visible;
        let total = self.rows().len() - layout.pinned;
        if !skin.touch_rows() || visible >= total {
            return *pointer;
        }
        let selected = self.anchor(total);
        if !self.window.is_moving() {
            self.window.follow(selected, visible, total);
        }
        let seen = self
            .window
            .gesture(pointer, pointer.drag.1 / layout.line, visible, total);
        self.window.tick(TICK, visible, total);
        let mut kept = selected;
        if pointer.scroll != 0 {
            kept = self
                .window
                .scroll_by(i64::from(pointer.scroll), kept, visible, total);
        }
        kept = self.window.settle(kept, visible, total);
        // Only a cursor on a scrolled row is carried along; one on START or BACK stays.
        let carried = self
            .cursor()
            .is_some_and(|row| self.rows()[..total].contains(&row));
        if kept != selected && carried {
            self.hover = Some(self.rows()[kept]);
        }
        seen
    }
}
