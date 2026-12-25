//! A list page: one row per item, the item's on/off value on the right
//! ([`Page::item_page`](super::Page::item_page)). MODS is one.
//!
//! On such a page a `choice` row is an item, not a setting to step:
//!
//! - **accept opens** the item ([`MenuEvent::OpenItem`], its row id; the owner opens the page
//!   `item_page` names),
//! - **Square steps** its value in place, with the footer's Square prompt reading the words
//!   [`Menu::set_item_toggle_label`] gave (left and right step it too, as on any value row),
//! - rows stand in the order they were built in.

use super::{Entry, Menu, MenuEvent};

impl Menu {
    /// The words of the footer's Square prompt on a list page's item that can be toggled.
    pub fn set_item_toggle_label(&mut self, label: &str) {
        label.clone_into(&mut self.item_toggle_label);
    }

    /// Whether `row` of the page on screen is an item of a list page.
    #[must_use]
    pub fn is_item(&self, row: usize) -> bool {
        self.page().item_page.is_some()
            && matches!(self.page().entries.get(row), Some(Entry::Choice { .. }))
    }

    /// Whether `row` draws, and answers a click on, step arrows: a value row does, except an
    /// item of a list page that has a single value and so nothing to step to.
    #[must_use]
    pub fn offers_arrows(&self, row: usize, entry: &Entry) -> bool {
        entry.is_adjustable()
            && !(self.is_item(row)
                && matches!(entry, Entry::Choice { values, .. } if values.len() < 2))
    }

    /// Whether `row` is an item with a value to step to.
    #[must_use]
    pub fn can_toggle(&self, row: usize) -> bool {
        self.is_item(row)
            && matches!(self.page().entries.get(row),
                Some(entry @ Entry::Choice { values, .. })
                    if values.len() > 1 && !self.is_disabled(entry))
    }

    /// The Square prompt's words while the selected row can be toggled.
    pub(super) fn item_toggle_offered(&self) -> Option<&str> {
        (!self.item_toggle_label.is_empty() && self.can_toggle(self.selected()))
            .then_some(self.item_toggle_label.as_str())
    }

    /// Accept on an item: the event naming it, `None` on any other row.
    pub(super) fn open_item(&self) -> Option<MenuEvent> {
        let row = self.selected();
        if !self.is_item(row) {
            return None;
        }
        let id = self.page().meta.get(row)?.id.clone()?;
        Some(MenuEvent::OpenItem(id))
    }

    /// Puts the cursor of page `id`, on screen or not, on the row `row_id`.
    pub fn point_item(&mut self, id: &str, row_id: &str) {
        let Some(at) = self.definition.pages.iter().position(|page| page.id == id) else {
            return;
        };
        let Some(row) = self.definition.pages[at].row_with_id(row_id) else {
            return;
        };
        if self.cursor[at] != row {
            self.cursor[at] = row;
            self.pointed[at] = None;
        }
    }
}
