//! The screens over the menus on the activity stack (ADR-0104): opening one is a push, BACK on
//! one is its own step back and, at its first step, a pop.

use crate::app::screen_stage::Screen;
use crate::app::stage::Stage;

use super::Session;

impl Session {
    /// `screen` in the place of a screen of its own kind on top, else pushed over what is there:
    /// a screen opened again while it is open starts over rather than stacking twice.
    pub(crate) fn open_screen(&mut self, screen: Screen) {
        match self.stack.screen_mut() {
            Some(top) if std::mem::discriminant(top) == std::mem::discriminant(&screen) => {
                *top = screen;
            }
            _ => self.push_screen(screen),
        }
    }

    /// `screen` over the menus on screen, in the menus' run. Nothing happens when the menus are
    /// not on screen: a screen is only ever drawn with them.
    pub(crate) fn push_screen(&mut self, screen: Screen) {
        if self.stack.menus().is_none() {
            return;
        }
        let run = self.stack.top_run();
        self.stack.push(Stage::Screen(Box::new(screen)), run);
    }

    /// The screen on top off the stack, back to what it was pushed over. `None` when the top is
    /// not a screen.
    pub(crate) fn pop_screen(&mut self) -> Option<Screen> {
        self.stack.screen()?;
        match self.pop_activity()? {
            Stage::Screen(screen) => Some(*screen),
            _ => None,
        }
    }

    /// Whether the screen on top takes this tick's input and BACK: it does unless the menus'
    /// modal prompt is open over a screen that yields to it ([`Screen::yields_to_prompt`]).
    pub(crate) fn screen_takes_input(&self) -> bool {
        self.stack.screen().is_some_and(|screen| {
            !(screen.yields_to_prompt()
                && self
                    .stack
                    .menus()
                    .is_some_and(|menus| menus.prompt.is_some()))
        })
    }

    /// BACK on the screen on top: the screen's own Back event, which steps back inside it or
    /// pops it.
    pub(crate) fn screen_back(&mut self) {
        let Some(screen) = self.stack.screen() else {
            return;
        };
        match screen {
            Screen::Campaign(_) => self.handle_campaign(oag_ui_screens::campaign::Event::Back),
            Screen::Picker(_) => self.handle_picker(oag_ui_screens::picker::Event::Back),
            Screen::PureChain(_) => {
                self.handle_pure_chain(oag_ui_screens::pure_chain::Event::Back);
            }
            Screen::Join(_) => self.escape_join(),
            Screen::WindowLayout(_) => {
                self.handle_window_layout(oag_ui_screens::window_layout::Event::Back);
            }
            Screen::SeatAssign(_) => {
                self.handle_seat_assign(oag_ui_screens::seat_assign::Event::Back);
            }
        }
    }

    /// The people LOCAL MULTIPLAYER's join screen seated, while a step of the flow holds them.
    pub(crate) fn seated_lobby(&self) -> Option<&oag_input::lobby::Lobby> {
        self.stack.screens().find_map(|screen| match screen {
            Screen::Join(open) => Some(open.lobby()),
            _ => None,
        })
    }

    /// One tick of the screen on top: its pad and pointer input, whole.
    pub(crate) fn tick_screen(&mut self, grid: &oag_ui::pointer::Pointer) {
        let Some(screen) = self.stack.screen() else {
            return;
        };
        match screen {
            Screen::Campaign(_) => self.tick_campaign(grid),
            Screen::Picker(_) => self.tick_picker(grid),
            Screen::PureChain(_) => self.tick_pure_chain(grid),
            Screen::Join(_) => self.tick_join(grid),
            Screen::WindowLayout(_) => self.tick_window_layout(grid),
            Screen::SeatAssign(_) => self.tick_seat_assign(grid),
        }
    }
}
