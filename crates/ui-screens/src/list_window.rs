//! A list longer than the strip it is shown in: which row is first.
//!
//! **The law is Wipeout Pure's, measured on its own screens** (`docs/ui/selection-screens.md`,
//! "Pure's lists scroll"): the window holds still until the cursor passes its top or bottom row,
//! then moves the least that keeps the cursor inside it, with no row of lookahead, and the ends
//! stop the cursor rather than wrapping it.
//!
//! The wheel and a finger drag are ours (a disc has neither): they move the view and push the
//! cursor only as far as keeps it inside, the rule `oag_ui::menu`'s long pages follow, and a drag
//! coasts through [`oag_ui::kinetic`].

use oag_ui::kinetic::{Extent, Kinetic};
use oag_ui::pointer::Pointer;

/// The window's first row, and the touch scroll that moves it.
#[derive(Debug, Clone, Default)]
pub struct ListWindow {
    first: usize,
    coast: Kinetic,
}

impl ListWindow {
    /// The first row as it was last left.
    #[must_use]
    pub fn top(&self) -> usize {
        self.first
    }

    /// The first row of a window of `visible` rows over `total`, once it holds `selected`.
    #[must_use]
    pub fn first(&self, selected: usize, visible: usize, total: usize) -> usize {
        let start = self.first.min(total.saturating_sub(visible));
        if selected < start {
            selected
        } else if selected >= start + visible {
            selected + 1 - visible
        } else {
            start
        }
    }

    /// Moves the window to follow a cursor that moved by something other than this window's own
    /// wheel or drag, which also stops a coast.
    pub fn follow(&mut self, selected: usize, visible: usize, total: usize) {
        self.first = self.first(selected, visible, total);
        self.coast.set(self.first as f32);
    }

    /// Stops a coast where the window is: the cursor was moved by a pad.
    pub fn stop(&mut self) {
        self.coast.set(self.first as f32);
    }

    /// Whether a finger holds the window or it is still coasting or settling.
    #[must_use]
    pub fn is_moving(&self) -> bool {
        !self.coast.is_still()
    }

    /// Moves the view `by` rows (down the list when positive), clamped at both ends. Returns the
    /// cursor, pushed just far enough to stay inside the new window.
    pub fn scroll_by(&mut self, by: i64, selected: usize, visible: usize, total: usize) -> usize {
        let last = total.saturating_sub(visible);
        let first = (self.first(selected, visible, total) as i64 + by).clamp(0, last as i64);
        self.first = first as usize;
        self.coast.set(self.first as f32);
        self.keep_inside(selected, visible, total)
    }

    /// One tick of a finger whose travel down the screen is `rows` rows. Returns the pointer as
    /// the list should read it (without a tap that only caught a coasting list). Follow with
    /// [`Self::settle`].
    pub fn gesture(
        &mut self,
        pointer: &Pointer,
        rows: f32,
        visible: usize,
        total: usize,
    ) -> Pointer {
        if self.coast.is_still() {
            self.coast.set(self.first as f32);
        }
        // The content follows the finger, so a finger moving down reveals the rows above.
        self.coast.gesture(pointer, -rows, &extent(visible, total))
    }

    /// Advances a coast by `dt` seconds. Follow with [`Self::settle`].
    pub fn tick(&mut self, dt: f32, visible: usize, total: usize) {
        self.coast.tick(dt, &extent(visible, total));
    }

    /// Puts the window on the row nearest where the finger or coast is. Returns the cursor,
    /// pushed inside the window.
    pub fn settle(&mut self, selected: usize, visible: usize, total: usize) -> usize {
        if !self.coast.is_still() {
            let last = total.saturating_sub(visible);
            self.first = (self.coast.offset().round().max(0.0) as usize).min(last);
        }
        self.keep_inside(selected, visible, total)
    }

    fn keep_inside(&self, selected: usize, visible: usize, total: usize) -> usize {
        let end = (self.first + visible).min(total).saturating_sub(1);
        selected.clamp(self.first.min(end), end)
    }
}

fn extent(visible: usize, total: usize) -> Extent {
    Extent::rows(total.saturating_sub(visible) as f32)
}

#[cfg(test)]
mod tests;
