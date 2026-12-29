//! Which rows of a page are on screen: the window that follows the cursor, or the selected
//! row alone.

use super::Menu;
#[cfg(doc)]
use super::{DEFAULT_VISIBLE_ROWS, Skin};

impl Menu {
    /// First row of the page being drawn that is actually on screen.
    ///
    /// Zero on every page that fits, which is most of them; the graphics and
    /// controls pages do not, and a row a player cannot see is a row they
    /// cannot set. Derived from the stored push rather than returned raw, so
    /// this is always a window that holds the cursor - see [`window_start`] for
    /// the rule and for why the list moves on the second-last visible row.
    #[must_use]
    pub fn scroll(&self) -> usize {
        if self.solo {
            return self.selected();
        }
        let pointed = self.pointed[self.current()] == Some(self.selected());
        window_start(
            self.scroll[self.current()],
            self.selected(),
            self.page().entries.len(),
            self.visible,
            usize::from(!pointed),
        )
    }

    /// How many rows fit on screen, which the row pitch decides.
    ///
    /// Set by whoever is drawing, from the live [`Skin`], because the pitch is
    /// the title's and this type has no font: see [`super::visible_rows`]. Left at
    /// [`DEFAULT_VISIBLE_ROWS`] by a caller that never sets it, so a menu built
    /// in a test scrolls the same way one on screen does.
    pub fn set_visible_rows(&mut self, rows: usize) {
        self.visible = rows.max(3);
    }

    /// What [`Self::set_visible_rows`] last said.
    #[must_use]
    pub fn visible_rows(&self) -> usize {
        if self.solo { 1 } else { self.visible }
    }

    /// A copy that draws the selected row alone, where the first row stands: no other row,
    /// no note under it and no scroll arrows.
    #[must_use]
    pub fn solo(&self) -> Self {
        Self {
            solo: true,
            ..self.clone()
        }
    }

    pub(super) fn is_solo(&self) -> bool {
        self.solo
    }
}

/// Where the visible window starts, given where it was pushed to and where the
/// cursor is.
///
/// `lookahead` is the rows kept drawn past the selected one at each end. A pad
/// or a keyboard asks for one: the row after the selected one is always drawn,
/// so a player moving down sees where they are going before they get there, and
/// the list starts moving when the cursor reaches the **second-last** visible
/// row rather than the last, the same on the way up. A pointer asks for none:
/// the window only has to hold the row it is on. That is the `floor`/`ceiling`
/// pair below.
///
/// `pushed` is a hint and this is a pure function of it, which is what lets
/// [`Menu::scroll`] be correct on a page whose stored window predates a jump:
/// anything out of range is clamped back into one rather than trusted. The two
/// ends cannot fight - `floor <= ceiling` needs only `visible >= 3` - so
/// the `max` last is safe.
///
/// `visible` is passed in rather than a constant because the row pitch is now
/// the title's, and a skin with a taller face fits fewer rows.
fn window_start(
    pushed: usize,
    selected: usize,
    rows: usize,
    visible: usize,
    lookahead: usize,
) -> usize {
    let visible = visible.max(3);
    // A page that fits never scrolls, whatever it was left holding.
    if rows <= visible {
        return 0;
    }
    let last = rows - visible;
    // Far enough down that the row under the cursor is drawn - unless the
    // cursor is on the final row, where `min(rows)` says there is nothing left
    // to keep visible and the window stops at the end of the list.
    let floor = (selected + 1 + lookahead).min(rows).saturating_sub(visible);
    // Not so far down that the row above the cursor is cut off, and not past
    // the top of the list when the cursor is on the first row.
    let ceiling = selected.saturating_sub(lookahead);
    pushed.min(last).min(ceiling).max(floor)
}
