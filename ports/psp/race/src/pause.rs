//! A race's pause list: the disc's pause screen over the race where the menu's pages are held,
//! as the desktop draws it, else the port's text list.

use n3ds_drive::Input;
use n3ds_drive::field::Field;
use n3ds_drive::screens::{self, Pause};
use oag_ui::menu::{Action, Menu, MenuEvent};
use psp::sys::{CtrlButtons, SceCtrlData};

use crate::front::Front;
use crate::recorded;
use n3ds_drive::results::Board;

/// What one tick's presses asked of the race.
#[derive(Default)]
pub(crate) struct Press {
    pub restart: bool,
    /// The race is left.
    pub stopped: bool,
    /// CROSS was taken by the list, so it is not thrust.
    pub confirmed: bool,
    /// RACE AGAIN, on the finished race's menu.
    pub again: bool,
}

pub(crate) struct Pausing<'a> {
    front: Option<&'a mut Front>,
    disc: Option<Menu>,
    row: Option<usize>,
    /// The finished race's screens, once it has finished.
    board: Option<Board>,
    input: Input,
}

impl<'a> Pausing<'a> {
    pub fn text() -> Self {
        Self {
            front: None,
            disc: None,
            row: None,
            board: None,
            input: Input::default(),
        }
    }

    pub fn disc(front: &'a mut Front) -> Self {
        Self {
            front: Some(front),
            ..Self::text()
        }
    }

    pub fn paused(&self) -> bool {
        self.disc.is_some() || self.row.is_some()
    }

    /// The row of the text list, when that is what is open.
    pub fn text_row(&self) -> Option<usize> {
        self.row
    }

    pub fn close(&mut self) {
        self.disc = None;
        self.row = None;
        self.board = None;
    }

    /// Whether a finished race shows the disc's screens, so the text table stays away.
    pub fn has_results(&self) -> bool {
        self.front.as_deref().is_some_and(Front::has_results)
    }

    /// Whether the disc's screens of the finished race are up.
    pub fn board(&self) -> bool {
        self.board.is_some()
    }

    /// Puts up the screens of the race `field` has finished, where the disc's read; whether
    /// they came up now.
    pub fn finish(&mut self, field: &Field) -> bool {
        let up = self.board.is_none() && self.has_results();
        if up {
            self.disc = None;
            self.row = None;
            self.board = Some(Board::of(field));
        }
        up
    }

    /// START opens and closes the list; on the result table it ends the race.
    pub fn press(
        &mut self,
        down: CtrlButtons,
        data: &SceCtrlData,
        finished: bool,
        mode: &str,
        note: &mut impl FnMut(&str),
    ) -> Press {
        let mut press = Press::default();
        recorded(data).snapshot(&mut self.input);
        if let Some(board) = &mut self.board {
            let chosen = board.press(&mut self.input);
            press.again = chosen.again;
            press.stopped = chosen.again || chosen.leave;
            press.confirmed = true;
            return press;
        }
        if down.contains(CtrlButtons::START) && !self.paused() {
            if finished {
                press.stopped = true;
            } else if let Some(front) = self.front.as_deref() {
                match front.pause_menu(mode) {
                    Ok(menu) => self.disc = Some(menu),
                    Err(error) => {
                        note(&error);
                        self.row = Some(0);
                    }
                }
            } else {
                self.row = Some(0);
            }
            return press;
        }
        if let Some(menu) = &mut self.disc {
            press.confirmed = down.contains(CtrlButtons::CROSS);
            for event in menu.update(&mut self.input) {
                match event {
                    MenuEvent::Fired(Action::RestartRace) => press.restart = true,
                    MenuEvent::Fired(Action::QuitRace) => press.stopped = true,
                    MenuEvent::Closed => self.disc = None,
                    _ => {}
                }
            }
        } else if let Some(picked) = self.row {
            let rows = screens::PAUSE_ROWS.len();
            if down.contains(CtrlButtons::START) || down.contains(CtrlButtons::CIRCLE) {
                press.stopped = finished && down.contains(CtrlButtons::START);
                self.row = None;
            } else if down.contains(CtrlButtons::UP) {
                self.row = Some((picked + rows - 1) % rows);
            } else if down.contains(CtrlButtons::DOWN) {
                self.row = Some((picked + 1) % rows);
            } else if down.contains(CtrlButtons::CROSS) {
                press.confirmed = true;
                match screens::PAUSE_ROWS[picked] {
                    Pause::Continue => self.row = None,
                    Pause::Restart => press.restart = true,
                    Pause::Quit => press.stopped = true,
                }
            }
        }
        press
    }

    /// The disc's screen, over the race already drawn.
    pub fn draw(&mut self) {
        let Some(front) = self.front.as_deref_mut() else {
            return;
        };
        if let Some(board) = &self.board {
            front.draw_board(board);
        } else if let Some(menu) = &mut self.disc {
            front.draw_pause(menu);
        }
    }
}
