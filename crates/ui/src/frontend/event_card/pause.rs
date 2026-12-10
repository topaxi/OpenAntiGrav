//! The event card on a race's pause screen: `<Callout CurGameMode="true">`
//! (`docs/ghidra/functions/vita-2048-eu-v104/campaign-event-card.md`, "The card on the pause
//! screen").
//!
//! The panel is the card's own, with no picture and no buttons: the race load cleared both
//! picture flags, so it stands slid to its rest, [`CARD_SLIDE`] left of where the screen
//! authors the callout. The countdown turned it to its first page
//! (`FUN_810518c2`).

use super::{Backdrop, CardPaint, Draw, LaunchedCard};
use crate::font::Atlas;
use crate::pointer::contains;

/// How far the card without a picture slides left of its callout (`0x434a0000`).
pub const CARD_SLIDE: f32 = 202.0;

/// The page turn's hit area, the card's body in the card's own grid.
const TAP: [f32; 4] = super::BODY;

/// The card a race's pause screen draws, and the page it is on.
#[derive(Debug, Clone)]
pub struct PauseCard {
    card: LaunchedCard,
    page: usize,
}

impl PauseCard {
    /// The card of `card`'s event, on its first page.
    #[must_use]
    pub fn new(card: LaunchedCard) -> Self {
        Self { card, page: 0 }
    }

    /// The line under the title, which a Tournament cell words as its current leg
    /// (`"%s (%d/%d)"`).
    #[must_use]
    pub fn with_subtitle(mut self, line: String) -> Self {
        self.card.event.card.kind_label = Some(line);
        self.card.event.card.description = None;
        self
    }

    /// The card with its texts' atlas, on the current page. A campaign event's card lists
    /// the mode page too, which the race manager appended; a grid cell's does not
    /// (`DAT_8153fee8`).
    fn paint<'a>(&'a self, atlas: Option<&'a Atlas>) -> CardPaint<'a> {
        let mode_page = self.card.event.card.target.is_none();
        CardPaint {
            page: self.page,
            bold_face: self.card.face,
            ..self.card.paint(mode_page, atlas)
        }
    }

    /// How many pages the card lists.
    #[must_use]
    pub fn pages(&self) -> usize {
        self.paint(None).pages().len()
    }

    /// The page on screen.
    #[must_use]
    pub fn page(&self) -> usize {
        self.page
    }

    /// The card's draws for a callout authored at `at`.
    #[must_use]
    pub fn draws(&self, at: [f32; 2], atlas: Option<&Atlas>) -> Vec<Draw> {
        let mut out = Vec::new();
        self.paint(atlas).draw_panel(Backdrop::None, &mut out);
        for draw in &mut out {
            draw.shift_x(at[0] - CARD_SLIDE);
            draw.shift_y(at[1]);
        }
        out
    }

    /// A click or a tap at `point` for a callout authored at `at`: the left half of the body
    /// turns back a page, the right half on. Whether the card took it.
    pub fn tap(&mut self, at: [f32; 2], point: (f32, f32)) -> bool {
        let local = (point.0 - (at[0] - CARD_SLIDE), point.1 - at[1]);
        // The difficulty is fixed once the race runs, so its box takes the tap and does
        // nothing.
        if self.card.event.card.target.is_some()
            && self.page == 0
            && contains(super::target::BOX, local)
        {
            return true;
        }
        let pages = self.pages();
        if pages < 2 || !contains(TAP, local) {
            return false;
        }
        self.turn(local.0 >= super::ARROW_TAP[1]);
        true
    }

    /// One page on, or one back.
    pub fn turn(&mut self, on: bool) {
        let pages = self.pages();
        self.page = (self.page + if on { 1 } else { pages - 1 }) % pages;
    }
}

#[cfg(test)]
mod tests;
