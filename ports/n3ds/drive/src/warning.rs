//! The boot notice about saving, held up before the first menu until it is answered
//! (`docs/ui/save-notice.md`, "Boot notice").

use oag_core::buttons::Input;
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui::storage_warning::{Answer, Choice, Page};

/// The notice while it is up.
#[derive(Debug)]
pub struct BootWarning {
    page: Page,
    choice: Choice,
    ticks: u32,
}

impl BootWarning {
    /// The notice for a disc that has one, on a run a person attends who has not asked not to
    /// see it again.
    #[must_use]
    pub fn new(page: Option<&Page>, attended: bool, dismissed: bool) -> Option<Self> {
        page.filter(|_| attended && !dismissed).map(|page| Self {
            page: page.clone(),
            choice: Choice::default(),
            ticks: 0,
        })
    }

    /// One frame's presses; the answer once one is given, the press taken.
    pub fn update(&mut self, input: &mut Input) -> Option<Answer> {
        self.ticks = self.ticks.saturating_add(1);
        self.choice.update(input)
    }

    /// The pictures since it came up, for the icon's pulse.
    #[must_use]
    pub fn ticks(&self) -> u32 {
        self.ticks
    }

    /// Whether the icon stands where the consoles' savers paint it, which is Pure's place.
    #[must_use]
    pub fn paints_icon(&self) -> bool {
        self.page.icon() == oag_ui::storage_warning::ICON
    }

    /// The whole screen but the icon, on a grid `size` units big.
    #[must_use]
    pub fn list(&self, strings: &StringTable, size: (f32, f32)) -> Vec<Draw> {
        self.page.list(strings, size, self.choice.selected())
    }
}

#[cfg(test)]
mod tests;
