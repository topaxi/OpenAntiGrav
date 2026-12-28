//! Pure's boot notice about saving, held up before the first menu until it is accepted
//! (`docs/ui/save-notice.md`, "Pure's boot notice").

use oag_core::buttons::{Button, Input};
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui::storage_warning::Page;

/// The notice while it is up.
#[derive(Debug)]
pub struct BootWarning {
    page: Page,
    ticks: u32,
}

impl BootWarning {
    /// The notice for a disc that has one, on a run a person attends.
    #[must_use]
    pub fn new(page: Option<&Page>, attended: bool) -> Option<Self> {
        page.filter(|_| attended).map(|page| Self {
            page: page.clone(),
            ticks: 0,
        })
    }

    /// One frame's presses; true once cross has accepted it, the press taken.
    pub fn update(&mut self, input: &mut Input) -> bool {
        self.ticks = self.ticks.saturating_add(1);
        let accepted = input.is_pressed(Button::Cross);
        if accepted {
            input.consume_press(Button::Cross);
        }
        accepted
    }

    /// The pictures since it came up, for the icon's pulse.
    #[must_use]
    pub fn ticks(&self) -> u32 {
        self.ticks
    }

    /// The whole screen but the icon, `width` wide.
    #[must_use]
    pub fn list(&self, strings: &StringTable, width: f32) -> Vec<Draw> {
        self.page.list(strings, width)
    }
}

#[cfg(test)]
mod tests;
