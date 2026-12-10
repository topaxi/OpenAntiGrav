//! The held event's card on a pause screen: where it draws and how the pointer and the
//! shoulder buttons turn its pages. The original's card is touch only
//! (`docs/ghidra/functions/vita-2048-eu-v104/campaign-event-card.md`, "The card on the pause
//! screen"), so the shoulders are **chosen**.

use oag_core::buttons::{Button, Input};
use oag_ui::font::Atlas;
use oag_ui::frontend::Draw;
use oag_ui_screens::pause::PauseScreen;

use super::{MenuStage, PauseView};

impl PauseView {
    /// The card's draws on `screen`, empty where it authors no callout or there is no card.
    pub(super) fn card_draws(&self, screen: &PauseScreen, atlas: Option<&Atlas>) -> Vec<Draw> {
        match (&self.card, screen.mode_callout()) {
            (Some(card), Some(at)) => card.draws(at, atlas),
            _ => Vec::new(),
        }
    }
}

impl MenuStage {
    /// The card and its callout, on the pause page itself: a confirm screen's dimming takes the
    /// pointer from the card under it.
    fn turnable_card(&mut self) -> Option<([f32; 2], &mut oag_ui::frontend::PauseCard)> {
        if self.menu.page().id != oag_ui::menu::PAUSE_PAGE {
            return None;
        }
        let view = self.pause_view.as_mut()?;
        let at = view.screen.mode_callout()?;
        Some((at, view.card.as_mut()?))
    }

    /// A click or a tap on the card turns a page. Whether the card took it.
    pub(crate) fn tap_pause_card(&mut self, point: (f32, f32)) -> bool {
        self.turnable_card()
            .is_some_and(|(at, card)| card.tap(at, point))
    }

    /// The shoulder buttons turn the card's pages.
    pub(crate) fn step_pause_card(&mut self, input: &mut Input) {
        for (button, on) in [(Button::L, false), (Button::R, true)] {
            if !input.is_pressed(button) {
                continue;
            }
            if let Some((_, card)) = self.turnable_card() {
                input.consume_press(button);
                card.turn(on);
            }
        }
    }

    /// The pause card's page and page count, for the drive state.
    pub(crate) fn pause_card_pages(&self) -> Option<(usize, usize)> {
        let view = self.pause_view.as_ref()?;
        view.screen.mode_callout()?;
        let card = view.card.as_ref()?;
        Some((card.page(), card.pages()))
    }
}
