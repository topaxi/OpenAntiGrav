//! A race's pause list: the disc's pause screen over the race where the menu's pages are held,
//! as the desktop draws it, else the port's text list.

use n3ds_drive::Input;
use n3ds_drive::field::Field;
use oag_raceplay::flow::{self, Command, Flow, Press as Key, Step};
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
    /// CROSS was taken by a list, so it is not thrust.
    pub confirmed: bool,
    /// RACE AGAIN, on the finished race's menu.
    pub again: bool,
}

pub(crate) struct Pausing<'a> {
    /// Where the player is: the steps are shared with the other port.
    pub flow: &'a mut Flow,
    front: Option<&'a mut Front>,
    disc: Option<Menu>,
    /// The finished race's screens, once it has finished.
    board: Option<Board>,
    input: Input,
}

impl<'a> Pausing<'a> {
    pub fn text(flow: &'a mut Flow) -> Self {
        Self {
            flow,
            front: None,
            disc: None,
            board: None,
            input: Input::default(),
        }
    }

    pub fn disc(flow: &'a mut Flow, front: &'a mut Front) -> Self {
        Self {
            front: Some(front),
            ..Self::text(flow)
        }
    }

    pub fn paused(&self) -> bool {
        self.flow.paused()
    }

    /// The row of the text list, when that is what is open.
    pub fn text_row(&self) -> Option<usize> {
        (self.paused() && self.disc.is_none()).then(|| self.flow.row())
    }

    pub fn close(&mut self) {
        self.disc = None;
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
            self.board = Some(Board::of(field));
        }
        up
    }

    /// START opens and closes the pause list; the finished race's screens take their own.
    pub fn press(
        &mut self,
        down: CtrlButtons,
        data: &SceCtrlData,
        mode: &str,
        note: &mut impl FnMut(&str),
    ) -> Press {
        let mut press = Press::default();
        recorded(data).snapshot(&mut self.input);
        let start = down.contains(CtrlButtons::START);
        if let Some(board) = &mut self.board {
            let chosen = board.press(&mut self.input, start);
            press.confirmed = true;
            let command = if chosen.again {
                Some(self.flow.again())
            } else {
                chosen.leave.then(|| self.flow.leave())
            };
            return self.run(command, press);
        }
        let command = if self.flow.step() == Step::Results {
            if start {
                self.flow.press(Key::Start)
            } else {
                down.contains(CtrlButtons::CROSS)
                    .then(|| self.flow.press(Key::Confirm))
                    .flatten()
            }
        } else if start {
            let command = self.flow.press(Key::Start);
            if command == Some(Command::Pause)
                && let Some(front) = self.front.as_deref()
            {
                match front.pause_menu(mode) {
                    Ok(menu) => self.disc = Some(menu),
                    Err(error) => note(&error),
                }
            }
            command
        } else if let Some(menu) = &mut self.disc {
            press.confirmed = down.contains(CtrlButtons::CROSS);
            let mut command = None;
            for event in menu.update(&mut self.input) {
                command = match event {
                    MenuEvent::Fired(Action::RestartRace) => self.flow.choose(flow::Pause::Restart),
                    MenuEvent::Fired(Action::QuitRace) => self.flow.choose(flow::Pause::Quit),
                    MenuEvent::Closed => self.flow.press(Key::Back),
                    _ => continue,
                };
            }
            command
        } else if self.flow.paused() {
            press.confirmed = down.contains(CtrlButtons::CROSS);
            [
                (CtrlButtons::UP, Key::Up),
                (CtrlButtons::DOWN, Key::Down),
                (CtrlButtons::CIRCLE, Key::Back),
                (CtrlButtons::CROSS, Key::Confirm),
            ]
            .into_iter()
            .find(|&(button, _)| down.contains(button))
            .and_then(|(_, key)| self.flow.press(key))
        } else {
            None
        };
        self.run(command, press)
    }

    /// SELECT: the race starts again.
    pub fn restart(&mut self) -> bool {
        self.flow.press(Key::Restart) == Some(Command::Restart)
    }

    fn run(&mut self, command: Option<Command>, mut press: Press) -> Press {
        match command {
            Some(Command::Restart) if self.board.is_some() => {
                press.again = true;
                press.stopped = true;
            }
            Some(Command::Restart) => press.restart = true,
            Some(Command::Leave) => press.stopped = true,
            _ => {}
        }
        if !self.flow.paused() {
            self.disc = None;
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
