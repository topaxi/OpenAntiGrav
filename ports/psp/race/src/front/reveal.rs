//! What the race just left opened on Pure (`n3ds_drive::pure_reveal`), a page per entry before
//! the player is back on the menu or the campaign's screens.

use alloc::vec::Vec;
use std::format;
use std::string::String;

use n3ds_drive::Input;
use n3ds_drive::pure_reveal::Between;
use oag_records::Store;
use psp::sys::CtrlButtons;

use super::Front;
use crate::pages::{Band, sheet_bands};

/// The reveal between a race and the menu.
pub(super) struct Reveal {
    between: Between,
    /// The class of the race just run, until the pages are read.
    pub unread: Option<String>,
    bands: Vec<Band>,
}

impl Reveal {
    pub(super) fn new(records: Store) -> Self {
        Self {
            between: Between::new(records),
            unread: None,
            bands: Vec::new(),
        }
    }

    pub(super) fn bands(&self) -> Option<&[Band]> {
        self.between.pages().map(|_| self.bands.as_slice())
    }
}

impl Front {
    /// Reads or turns the reveal's pages. `true` while they have the screen.
    #[inline(never)]
    pub(super) fn update_reveal(&mut self, input: &mut Input) -> bool {
        if let Some(class) = self.reveal.unread.take() {
            self.note = None;
            self.read_reveal(&class);
            return true;
        }
        let held = crate::pad().buttons.contains(CtrlButtons::START);
        let start = held && !core::mem::replace(&mut self.start_held, held);
        self.start_held = held;
        if self.reveal.between.pages().is_none() {
            return false;
        }
        if self.reveal.between.press(input, start) {
            self.reveal.bands.clear();
        }
        true
    }

    fn read_reveal(&mut self, class: &str) {
        let started = crate::now();
        let free = crate::free().1;
        match self.reveal.between.returned(
            self.pure_pages.as_ref(),
            &self.source,
            self.offer.title(),
            &self.strings,
            self.records.clone(),
            class,
        ) {
            Ok(false) => self.reveal.bands.clear(),
            Err(error) => self.lines.push(error),
            Ok(true) => {
                let Some(pages) = self.reveal.between.pages() else {
                    return;
                };
                match sheet_bands(pages.sheet()) {
                    Ok(bands) => {
                        self.reveal.bands = bands;
                        self.lines.push(format!(
                            "Show Unlocks read in {} ms; heap grew by {} B; first page {}",
                            crate::now().wrapping_sub(started) / 1000,
                            free.saturating_sub(crate::free().1),
                            pages.words()
                        ));
                    }
                    Err(error) => {
                        self.reveal.between.give_up();
                        self.lines.push(error);
                    }
                }
            }
        }
    }

    /// Draws the reveal's page, `true` where one is up.
    #[inline(never)]
    pub(super) fn draw_reveal(&mut self) -> bool {
        let Some(pages) = self.reveal.between.pages() else {
            return false;
        };
        let placed = |src: &str| pages.sheet().get(src);
        let list = pages.list(&placed);
        self.paint(&list);
        true
    }
}
