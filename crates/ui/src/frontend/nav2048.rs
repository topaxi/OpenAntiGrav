//! Moving between Wipeout 2048's campaign map, `Home` and the mode grid, and back the way the
//! player came (`docs/formats/2048-frontend.md`, "Between the map, Home and the mode grid").
//!
//! `Home` is opened from the map (its `<TouchHomeButton>`, or the help button) and, on top of the
//! disc's own controls, from the mode grid (a house square and the help button). Leaving it, by its
//! tick or by back, returns to whichever of the two is on [`TouchState::history`].
//!
//! [`TouchState::history`]: super::touch::TouchState::history

use oag_2048::frontend::states as w2048;
use oag_gameplay::cue::TouchCue;

use super::*;

/// The house square on the mode grid, top right, a 44-unit square like the map's at the other
/// corner (the grid's own header block has the top left). **Chosen, not measured**: the disc
/// authors no house on this screen.
pub(super) const GRID_HOME_RECT: [f32; 4] = [900.0, 16.0, 44.0, 44.0];

impl Frontend {
    /// `Home`, remembering `from` to come back to.
    pub(super) fn open_home(&mut self, from: &str) {
        self.touch_sound(TouchCue::Select);
        self.touch_sound(TouchCue::Summary);
        self.touch.history.push(from.to_string());
        self.reset_touch_cursor();
        self.on_screen_for = 0.0;
        self.machine.fire(w2048::HOME);
    }

    /// The mode grid, the root: nothing is behind it.
    pub(super) fn open_mode_grid(&mut self) {
        self.touch.history.clear();
        self.reset_touch_cursor();
        self.on_screen_for = 0.0;
        self.machine.fire(w2048::GAME_MODE_CHOICE);
    }

    /// Takes the screen `Home` was opened from off the history, with every hop made under it
    /// since (`Home`'s own destinations come back by a named redirect, which only piles up).
    pub(super) fn home_origin(&mut self) -> Option<String> {
        let at = self.touch.history.iter().rposition(|screen| {
            screen == w2048::NEW_FE_SHELL || screen == w2048::GAME_MODE_CHOICE
        })?;
        let origin = self.touch.history[at].clone();
        self.touch.history.truncate(at);
        Some(origin)
    }

    /// Whether the mode grid carries this build's way to `Home`: never under
    /// [`Frontend::use_original_controls`].
    pub(super) fn grid_has_home(&self) -> bool {
        !self.touch.original_controls && self.machine.contains(w2048::HOME)
    }
}
