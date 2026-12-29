//! What a page of tiles drawn over this tree needs from it: the page it shows is the tree's own
//! current page and the focused control its cursor, so settings, pins, greyed rows and the pages
//! behind a row behave as they do in the list.

use super::{Menu, MenuEvent};

impl Menu {
    /// Whether the page `id` is the current one or under it.
    #[must_use]
    pub fn is_within(&self, id: &str) -> bool {
        self.stack
            .iter()
            .any(|&page| self.definition.pages[page].id == id)
    }

    /// Replaces what stands above the page `base` with `pages`, indices into
    /// [`super::Definition::pages`], and puts the cursor of the last one on `row`.
    pub fn show_under(&mut self, base: &str, pages: &[usize], row: usize) {
        let Some(at) = self
            .stack
            .iter()
            .position(|&page| self.definition.pages[page].id == base)
        else {
            return;
        };
        self.stack.truncate(at + 1);
        self.stack.extend_from_slice(pages);
        self.move_to_row(row);
    }

    /// The pages above `base`, as indices into [`super::Definition::pages`].
    #[must_use]
    pub fn chain_above(&self, base: &str) -> &[usize] {
        self.stack
            .iter()
            .position(|&page| self.definition.pages[page].id == base)
            .map_or(&[], |at| &self.stack[at + 1..])
    }

    /// Leaves the page `base` and everything above it.
    pub fn leave(&mut self, base: &str) -> Vec<MenuEvent> {
        self.show_under(base, &[], self.selected());
        self.back()
    }

    /// Steps the focused row, as LEFT and RIGHT do.
    pub fn step_row(&mut self, step: i32) -> Option<MenuEvent> {
        self.adjust(step)
    }

    /// Activates the focused row, as CROSS does.
    pub fn confirm_row(&mut self) -> Vec<MenuEvent> {
        self.activate()
    }

    /// Sets the focused row to its `at`th value.
    pub fn set_row(&mut self, at: usize) -> Option<MenuEvent> {
        self.choose(at)
    }

    /// Puts the focused row back on its default, as SQUARE does.
    pub fn reset_focused(&mut self) -> Option<MenuEvent> {
        self.reset()
    }
}
