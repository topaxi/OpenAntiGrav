//! A selection screen that lists its entries (Pure's `<Menu>` screens) rather than showing one:
//! the window of rows it draws and takes a pointer on, [`crate::list_window`]'s law.
//!
//! A picker lists once [`Picker::fit`] has read its layout; until then it steps and wraps the way
//! the one-at-a-time screens do.

use std::ops::Range;

use oag_ui::pointer::Pointer;

use super::{Event, Layout, Picker};
use crate::list_window::ListWindow;

/// The rows shown at once and where the window is.
#[derive(Debug, Clone)]
pub(super) struct Listing {
    rows: usize,
    window: ListWindow,
}

impl Layout {
    /// How many rows a listing screen shows: the height its `<Menu>`'s viewport states over the
    /// pitch the title measured. `None` for a screen that does not list.
    #[must_use]
    pub fn list_rows(&self) -> Option<usize> {
        let height = self.screen.menu.as_ref()?.rows_height?;
        let pitch = self.entry_pitch? * self.scale[1];
        // The authored 162 over 18 is exactly 9; the margin keeps a float quotient of it whole.
        Some(((height / pitch + 1e-3).floor() as usize).max(1))
    }
}

impl Picker {
    /// Makes a picker over a listing layout scroll the original's way. Does nothing for any
    /// other layout. Call once the picker and its layout are both in hand.
    pub fn fit(&mut self, layout: &Layout) {
        let Some(rows) = layout.list_rows() else {
            return;
        };
        let mut window = ListWindow::default();
        window.follow(self.index, rows, self.entries.len());
        self.listing = Some(Listing { rows, window });
    }

    /// The entries on screen of a listing picker, `None` on a picker that does not list.
    #[must_use]
    pub fn list_window(&self) -> Option<Range<usize>> {
        let listing = self.listing.as_ref()?;
        let total = self.entries.len();
        let first = listing.window.first(self.index, listing.rows, total);
        Some(first..(first + listing.rows).min(total))
    }

    /// Whether the list is longer than its window.
    pub(super) fn overflows(&self) -> bool {
        self.listing
            .as_ref()
            .is_some_and(|listing| self.entries.len() > listing.rows)
    }

    /// Follows a cursor moved by the pad, a click or a hover.
    pub(super) fn follow_list(&mut self) {
        let total = self.entries.len();
        if let Some(listing) = &mut self.listing {
            listing.window.follow(self.index, listing.rows, total);
        }
    }

    /// The wheel over a list longer than its window: the view moves, and the cursor with it only
    /// as far as keeps it inside.
    pub(super) fn wheel_list(&mut self, by: i32) -> Option<Event> {
        let total = self.entries.len();
        let listing = self.listing.as_mut()?;
        let index = listing
            .window
            .scroll_by(i64::from(by), self.index, listing.rows, total);
        self.pushed_to(index)
    }

    /// One tick of a finger over the list, `rows` rows of travel down the screen. Returns the
    /// pointer as the rows should read it and what moved.
    pub(super) fn drag_list(&mut self, pointer: &Pointer, rows: f32) -> (Pointer, Option<Event>) {
        let total = self.entries.len();
        let Some(listing) = &mut self.listing else {
            return (*pointer, None);
        };
        let seen = listing.window.gesture(pointer, rows, listing.rows, total);
        (seen, self.settle_list())
    }

    /// Advances a coasting list.
    pub(super) fn tick_list(&mut self, dt: f32) {
        let total = self.entries.len();
        if let Some(listing) = &mut self.listing {
            listing.window.tick(dt, listing.rows, total);
        }
    }

    /// Puts the window where the finger or coast has it, pushing the cursor inside.
    pub(super) fn settle_list(&mut self) -> Option<Event> {
        let total = self.entries.len();
        let listing = self.listing.as_mut()?;
        let index = listing.window.settle(self.index, listing.rows, total);
        self.pushed_to(index)
    }

    fn pushed_to(&mut self, index: usize) -> Option<Event> {
        if index == self.index || index >= self.entries.len() {
            return None;
        }
        self.land_on(index);
        Some(Event::Moved)
    }
}

#[cfg(test)]
mod tests;
