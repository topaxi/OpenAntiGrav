//! The chooser's own ADD GAME, DLC OR MOD button: under the cards or the list, reached by pointer,
//! touch, and by down from the last card or row on keys and pad.

use oag_gameplay::input::{Button, Input};
use oag_ui::frontend::Draw;
use oag_ui::pointer::Pointer;

use super::{BUTTON_HEIGHT, Launcher};
use crate::launcher::{HIGHLIGHT, MARGIN, SELECTED, TEXT, text};

/// Where the button's top edge is: under the cards' area and above the footer's keys.
pub(in crate::launcher) const TOP: f32 = 230.0;

impl Launcher {
    /// Whether this chooser offers the button: a list of games to choose from, on a system with a
    /// file window, and nothing else going on.
    pub(in crate::launcher) fn shows_add_button(&self) -> bool {
        cfg!(not(any(target_arch = "wasm32", target_os = "ios")))
            && !self.add_screen()
            && self.notice().is_none()
            && self.indexing().is_none()
    }

    pub(in crate::launcher) fn add_button_label(&self) -> String {
        self.indexes.words.say("OAG_ADD_BUTTON_ADD")
    }

    /// The button's rectangle in the 480x272 screen.
    pub(in crate::launcher) fn add_button_rect(&self) -> [f32; 4] {
        if let Some((_, _, layout)) = self.proto_screen() {
            return layout.add;
        }
        let width = self.add_button_label().chars().count() as f32 * 6.0 + 16.0;
        [MARGIN, TOP, width, BUTTON_HEIGHT]
    }

    /// Whether the cursor of keys and pad is on the button, not on a game.
    pub(in crate::launcher) fn add_button_focused(&self) -> bool {
        self.add.on_button && self.shows_add_button()
    }

    /// The button's label while the cursor of keys and pad is on it: what a script reads.
    #[must_use]
    pub fn add_button_focus(&self) -> Option<String> {
        self.add_button_focused().then(|| self.add_button_label())
    }

    /// Puts the cursor of keys and pad on the button, when there is one.
    pub(in crate::launcher) fn reach_add_button(&mut self) -> bool {
        let reached = self.shows_add_button();
        self.add.on_button |= reached;
        reached
    }

    /// The button, drawn.
    pub(in crate::launcher) fn draw_add_button(&self, out: &mut Vec<Draw>) {
        if !self.shows_add_button() {
            return;
        }
        let focused = self.add_button_focused();
        let [x, y, w, h] = self.add_button_rect();
        out.push(Draw::Fill {
            rect: [x, y, w, h],
            color: if focused {
                HIGHLIGHT
            } else {
                [0.10, 0.13, 0.20, 1.0]
            },
        });
        out.push(text(
            x + 8.0,
            y + 4.0,
            1.0,
            if focused { SELECTED } else { TEXT },
            &self.add_button_label(),
        ));
    }

    /// A tick of the pointer: hover focuses the button, a click presses it. Says whether the
    /// pointer was over it, so the cards and rows under it are left alone.
    pub(in crate::launcher) fn pointer_add_button(&mut self, pointer: &Pointer) -> bool {
        if !self.shows_add_button() {
            return false;
        }
        let [x, y, w, h] = self.add_button_rect();
        let over = pointer
            .at
            .is_some_and(|(px, py)| px >= x && px < x + w && py >= y && py < y + h);
        if over {
            if pointer.moved || pointer.clicked {
                self.add.on_button = true;
            }
            if pointer.clicked {
                self.add.want_pick = true;
            }
        } else if pointer.moved || pointer.clicked {
            self.add.on_button = false;
        }
        over
    }

    /// A tick of keys and pad while the button has the focus. Says whether it took the tick.
    pub(in crate::launcher) fn update_add_button(&mut self, input: &mut Input) -> bool {
        if !self.add_button_focused() {
            return false;
        }
        if input.take(Button::Up) {
            self.add.on_button = false;
        }
        if input.take(Button::Cross) | input.take(Button::Start) {
            self.add.want_pick = true;
        }
        // Down wraps to the first game, as it does from the last.
        if input.take(Button::Down) {
            self.add.on_button = false;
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
    pub(in crate::launcher) fn cursor_is_last_selectable(&self) -> bool {
        self.rows
            .iter()
            .skip(self.cursor + 1)
            .all(|row| !row.is_selectable())
    }
}
