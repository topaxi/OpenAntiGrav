//! What the race just left opened on Pure (`n3ds_drive::pure_reveal`), a page per entry before
//! the player is back on the menu or the campaign's screens.

use alloc::vec::Vec;
use std::format;
use std::string::String;

use n3ds_drive::Input;
use n3ds_drive::pure_reveal::Reveals;
use psp::sys::CtrlButtons;

use super::Front;
use crate::pages::{Band, sheet_bands};
use oag_records::Store;

/// The reveal between a race and the menu.
#[derive(Default)]
pub(super) struct Reveal {
    /// The records as they stood at the race's launch and its class, until the pages are read.
    pub unread: Option<(Store, String)>,
    pub pages: Option<(Reveals, Vec<Band>)>,
}

impl Front {
    /// Reads or turns the reveal's pages. `true` while they have the screen.
    #[inline(never)]
    pub(super) fn update_reveal(&mut self, input: &mut Input) -> bool {
        if let Some((before, class)) = self.reveal.unread.take() {
            self.note = None;
            match self.read_reveal(&before, &class) {
                Ok(pages) => self.reveal.pages = pages,
                Err(error) => self.lines.push(error),
            }
            return true;
        }
        let held = crate::pad().buttons.contains(CtrlButtons::START);
        let start = held && !core::mem::replace(&mut self.start_held, held);
        self.start_held = held;
        let Some((pages, _)) = &mut self.reveal.pages else {
            return false;
        };
        if pages.press(input, start) {
            self.reveal.pages = None;
        }
        true
    }

    fn read_reveal(
        &mut self,
        before: &Store,
        class: &str,
    ) -> Result<Option<(Reveals, Vec<Band>)>, String> {
        let Some(source) = &self.pure_pages else {
            return Ok(None);
        };
        let started = crate::now();
        let free = crate::free().1;
        let Some(pages) = Reveals::open(
            source,
            &self.source,
            self.offer.title(),
            &self.strings,
            (before, &self.records),
            class,
        )?
        else {
            return Ok(None);
        };
        let bands = sheet_bands(pages.sheet())?;
        self.lines.push(format!(
            "Show Unlocks read in {} ms; heap grew by {} B; first page {}",
            crate::now().wrapping_sub(started) / 1000,
            free.saturating_sub(crate::free().1),
            pages.words()
        ));
        Ok(Some((pages, bands)))
    }

    /// Draws the reveal's page, `true` where one is up.
    #[inline(never)]
    pub(super) fn draw_reveal(&mut self) -> bool {
        let Some((pages, _)) = &self.reveal.pages else {
            return false;
        };
        let placed = |src: &str| pages.sheet().get(src);
        let list = pages.list(&placed);
        self.paint(&list);
        true
    }
}
