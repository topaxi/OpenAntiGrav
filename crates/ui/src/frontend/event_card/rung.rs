//! The difficulty a cell's card shows: one value for every downloadable campaign's cell, turned
//! by a tap on the badge's box (`docs/ghidra/functions/vita-2048-eu-v104/campaign-event-card.md`,
//! "The rung").

use super::{CardPaint, Page, target::BOX};
use crate::frontend::Frontend;
use crate::pointer::contains;

impl Frontend {
    /// Shows every cell's card at difficulty `rung`: `0` Easy, `1` Medium, `2` Hard.
    pub fn set_cell_rung(&mut self, rung: usize) {
        for targets in self
            .campaign
            .events
            .iter_mut()
            .chain(
                self.campaign
                    .parked
                    .iter_mut()
                    .flat_map(|map| &mut map.events),
            )
            .filter_map(|event| event.card.target.as_mut())
        {
            targets.rung = rung.min(2);
        }
    }

    /// The difficulty the player turned the card to since the last call, for the caller to
    /// remember.
    pub fn take_cell_rung(&mut self) -> Option<usize> {
        self.campaign.rung_chosen.take()
    }

    /// The difficulty the open card shows, `None` unless it is a cell's on its target page.
    fn open_card_rung(&self) -> Option<usize> {
        let card = self.campaign.card?;
        let event = self.campaign.events.get(self.campaign.selected)?;
        if CardPaint::card_pages(event).get(card.page) != Some(&Page::Target) {
            return None;
        }
        event.card.target.as_ref().map(|targets| targets.rung)
    }

    /// Whether the open card shows a difficulty to turn.
    pub(super) fn has_cell_rung(&self) -> bool {
        self.open_card_rung().is_some()
    }

    /// Turns the open card's difficulty on, Easy to Medium to Hard and back.
    pub(super) fn turn_cell_rung(&mut self) {
        if let Some(rung) = self.open_card_rung() {
            let next = (rung + 1) % 3;
            self.set_cell_rung(next);
            self.campaign.rung_chosen = Some(next);
        }
    }

    /// A click at `at` on the open card's difficulty box. Whether the box took it.
    pub(super) fn tap_cell_rung(&mut self, at: (f32, f32)) -> bool {
        if self.open_card_rung().is_none() || !contains(BOX, at) {
            return false;
        }
        self.turn_cell_rung();
        true
    }
}
