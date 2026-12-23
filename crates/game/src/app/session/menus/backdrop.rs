//! What carries the menus' looping movie from one menu stage to the next.
//!
//! The movie stops while no menu stage is on screen, and while a race is parked
//! under one, so the playhead and the picture it was drawing travel together and
//! the feed is restarted only when there is nothing to carry.

use super::super::Session;
use crate::app::frontend_stage::HeldFrame;
use crate::app::menu_stage::Backdrop;
use crate::app::stage::Stage;
use oag_ui::frontend;

/// Which picture [`Session::open_menus`] should seed the new renderer's
/// planes with.
///
/// **The front end's own held frame on the boot path** (`frontend_held`,
/// only ever `Some` when the stage being replaced is [`crate::app::stage::Stage::Frontend`]).
/// **The menus' own last picture everywhere else** (`parked_held`, only consulted when
/// `is_parked`): off the menus being replaced, or off what
/// [`Session::keep_menu_backdrop`] put aside. `None` whenever the candidate for the
/// path taken is itself `None` - a source with no backdrop at all seeds nothing on
/// either path.
///
/// **Takes the two candidates and `is_parked` rather than `&Stage`
/// itself**, which is what makes this a plain function over data instead of
/// a method that needs a live stage - and a live `Stage::Race` carries a
/// whole GPU scene, which has no business existing just to be matched on in
/// a test. See `main/tests.rs`.
pub(crate) fn backdrop_seed(
    frontend_held: Option<&HeldFrame>,
    is_parked: bool,
    parked_held: Option<&HeldFrame>,
) -> Option<HeldFrame> {
    let held = if is_parked {
        parked_held
    } else {
        frontend_held
    };
    held.map(|held| HeldFrame {
        index: held.index,
        picture: held.picture.clone(),
    })
}

impl Session {
    /// Puts the menus' movie aside as their stage is left behind. With no menus on the
    /// stack it keeps what it already holds.
    pub(crate) fn keep_menu_backdrop(&mut self) {
        if let Some(backdrop) = self.stack.menus_mut().and_then(|m| m.backdrop.take()) {
            log::debug!(
                "menu backdrop: kept at position {}",
                backdrop.player.position()
            );
            self.held_menu_backdrop = Some(backdrop);
        }
    }

    /// The movie the next menu stage goes on with: the menus being replaced, else what was
    /// put aside.
    fn parked_backdrop(&self) -> Option<&Backdrop> {
        self.stack
            .menus()
            .and_then(|menus| menus.backdrop.as_ref())
            .or(self.held_menu_backdrop.as_ref())
    }

    /// The picture for the next menu stage's planes.
    pub(super) fn next_backdrop_picture(&self) -> Option<HeldFrame> {
        let frontend_held = match self.stack.top() {
            Stage::Frontend(stage) => stage.held_backdrop.as_ref(),
            _ => None,
        };
        let is_parked = !matches!(self.stack.top(), Stage::Frontend(_));
        backdrop_seed(
            frontend_held,
            is_parked,
            self.parked_backdrop().and_then(|b| b.held.as_ref()),
        )
    }

    /// The playhead the next menu stage goes on with, taken from wherever it is.
    pub(super) fn next_backdrop_playhead(&mut self) -> Option<frontend::Player> {
        if let Stage::Frontend(stage) = self.stack.top_mut() {
            return stage.frontend.take_backdrop();
        }
        let player = self
            .stack
            .menus_mut()
            .and_then(|menus| menus.backdrop.take())
            .or_else(|| self.held_menu_backdrop.take())
            .map(|backdrop| backdrop.player)?;
        log::debug!(
            "menu backdrop: going on from position {}",
            player.position()
        );
        Some(player)
    }
}
