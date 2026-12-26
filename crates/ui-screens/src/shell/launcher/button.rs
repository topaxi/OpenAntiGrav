//! The caller's button under the cards or the list (the desktop's ADD GAME, DLC OR MOD), reached by
//! pointer, touch, and by down from the last card or row on keys and pad.

use oag_gameplay::input::{Button, Input};
use oag_ui::frontend::Draw;
use oag_ui::pointer::Pointer;

use super::Chooser;
use super::route::kit::{Ink, SMALL};
use oag_hud::sprite::Sheet;

pub const HEIGHT: f32 = 16.0;

impl Chooser {
    /// Whether this chooser offers the button: a list of games to choose from, a caller that gave
    /// one, and nothing else going on.
    pub fn shows_add_button(&self) -> bool {
        self.add_button.is_some() && self.notice().is_none() && self.indexing().is_none()
    }

    pub(in crate::shell::launcher) fn add_button_label(&self) -> String {
        self.add_button
            .map_or_else(String::new, |id| self.words().say(id))
    }

    /// The button's rectangle in the 480x272 screen.
    pub fn add_button_rect(&self) -> [f32; 4] {
        if let Some((_, layout)) = self.route_screen() {
            return layout.add;
        }
        self.edges().add
    }

    /// Whether the cursor of keys and pad is on the button, not on a game.
    pub fn add_button_focused(&self) -> bool {
        self.on_button && self.shows_add_button()
    }

    /// The button's label while the cursor of keys and pad is on it: what a script reads.
    #[must_use]
    pub fn add_button_focus(&self) -> Option<String> {
        self.add_button_focused().then(|| self.add_button_label())
    }

    /// Puts the cursor of keys and pad on the button, when there is one.
    pub fn reach_add_button(&mut self) -> bool {
        let reached = self.shows_add_button();
        self.on_button |= reached;
        reached
    }

    /// The button, drawn.
    pub fn draw_add_button(&self, sheet: &Sheet, out: &mut Vec<Draw>) {
        if !self.shows_add_button() {
            return;
        }
        let focused = self.add_button_focused();
        let rect = self.add_button_rect();
        let mut ink = Ink::new(sheet, self.art_pixels, self.theme);
        ink.button(rect, SMALL, &self.add_button_label(), focused);
        if focused {
            ink.signal([rect[0] - 4.0, rect[1] + rect[3] / 2.0], 0.75);
        }
        out.append(&mut ink.out);
    }

    /// A tick of the pointer: hover focuses the button, a click presses it. Says whether the
    /// pointer was over it, so the cards and rows under it are left alone.
    pub(in crate::shell::launcher) fn pointer_add_button(&mut self, pointer: &Pointer) -> bool {
        if !self.shows_add_button() {
            return false;
        }
        let [x, y, w, h] = self.add_button_rect();
        let over = pointer
            .at
            .is_some_and(|(px, py)| px >= x && px < x + w && py >= y && py < y + h);
        if over {
            if pointer.moved || pointer.clicked {
                self.on_button = true;
            }
            if pointer.clicked {
                self.add_pressed = true;
            }
        } else if pointer.moved || pointer.clicked {
            self.on_button = false;
        }
        over
    }

    /// A tick of keys and pad while the button has the focus. Says whether it took the tick.
    pub(in crate::shell::launcher) fn update_add_button(&mut self, input: &mut Input) -> bool {
        if !self.add_button_focused() {
            return false;
        }
        if input.take(Button::Up) {
            self.on_button = false;
        }
        if input.take(Button::Cross) | input.take(Button::Start) {
            self.add_pressed = true;
        }
        // Down wraps to the first game, as it does from the last.
        if input.take(Button::Down) {
            self.on_button = false;
            self.focus_first();
        }
        // The only thing on this row: sideways has nowhere to go.
        for button in [Button::Left, Button::Right] {
            input.take(button);
        }
        true
    }

    /// Moves the cursor to the first game that opens.
    fn focus_first(&mut self) {
        if self.is_cards() {
            self.focus_first_card();
        } else if let Some(first) = self.rows.iter().position(|row| row.is_selectable()) {
            self.cursor = first;
        }
    }

    /// Whether down from the cursor leaves the list: no playable row below it.
    pub(in crate::shell::launcher) fn cursor_is_last_selectable(&self) -> bool {
        self.rows
            .iter()
            .skip(self.cursor + 1)
            .all(|row| !row.is_selectable())
    }
}
