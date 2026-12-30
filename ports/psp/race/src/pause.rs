//! A race's pause list: the disc's pause screen over the race where the menu's pages are held,
//! as the desktop draws it, else the port's text list.

use n3ds_drive::field::{Choice, Field};
use n3ds_drive::pause::{Pause, ViewPick};
use n3ds_drive::{Input, TICK_SECONDS};
use oag_core::repeat::MenuNav;
use oag_display::display::CameraView;
use oag_raceplay::flow::{self, Command, Flow, Press as Key, Step};
use oag_raceplay::front::options::{Display, Options, Volumes};
use psp::sys::{CtrlButtons, SceCtrlData};

use crate::front::{Finished, Front};
use crate::gu;
use crate::recorded;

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
    /// An audio row was changed on the pause pages: the sound is mixed again.
    pub mix: Option<Volumes>,
    /// The DISPLAY rows, where a row of the pause pages changed.
    pub display: Option<Display>,
    /// The pause page was taken down and the race goes on: the rows it leaves.
    pub closed: Option<Options>,
}

pub(crate) struct Pausing<'a> {
    /// Where the player is: the steps are shared with the other port.
    pub flow: &'a mut Flow,
    front: Option<&'a mut Front>,
    disc: Option<Pause>,
    view: ViewPick,
    /// The finished race's screens, once it has finished.
    board: Option<Finished>,
    /// The race tick the finished race stands at.
    tick: u64,
    /// NEXT RACE was taken.
    next: bool,
    /// The race of a tournament's next leg, where the finished race was one with another.
    leg: Option<Choice>,
    /// The system timer at the finished race's last picture.
    shown_at: u64,
    input: Input,
    nav: MenuNav,
}

impl<'a> Pausing<'a> {
    pub fn text(flow: &'a mut Flow) -> Self {
        Self {
            flow,
            front: None,
            disc: None,
            view: ViewPick::new(CameraView::default()),
            board: None,
            tick: 0,
            next: false,
            leg: None,
            shown_at: 0,
            input: Input::default(),
            nav: MenuNav::default(),
        }
    }

    /// The menu, where the race was started from one.
    pub fn menu(&mut self) -> Option<&mut Front> {
        self.front.as_deref_mut()
    }

    /// The view the race that is about to run starts on.
    pub fn race_view(&mut self, started_on: CameraView) {
        self.view = ViewPick::new(started_on);
    }

    /// The view the person chose with SELECT, where there is a menu to hold it.
    pub fn keep_camera_view(&mut self, view: CameraView) {
        if let Some(view) = self.view.taken(view)
            && let Some(front) = &mut self.front
        {
            front.keep_camera_view(view);
        }
    }

    /// What the menu holds of the OPTIONS rows, a change on the pause pages included.
    pub fn options(&self) -> Option<oag_raceplay::front::options::Options> {
        self.front.as_ref().map(|front| front.options())
    }

    /// The menu's view, for a race that starts again.
    pub fn camera_view(&self) -> Option<CameraView> {
        self.front
            .as_ref()
            .map(|front| front.options().graphics.camera_view)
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
        self.leg = None;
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

    /// Whether NEXT RACE was taken, once.
    pub fn take_next(&mut self) -> bool {
        core::mem::take(&mut self.next)
    }

    /// The tournament's next leg, for NEXT RACE.
    pub fn take_leg(&mut self) -> Option<Choice> {
        self.leg.take()
    }

    /// The circuit NEXT RACE runs after `current`.
    pub fn next_circuit(&self, current: &str, mode: oag_race::Mode) -> Option<String> {
        self.front.as_deref()?.next_circuit(current, mode)
    }

    /// Puts up the screens of the race `field` has finished, where the disc's read; whether
    /// they came up now. Called every picture of the finished race.
    #[inline(never)]
    pub fn finish(&mut self, field: &Field, note: &mut dyn FnMut(&str)) -> bool {
        self.tick = field.race.core.sim.world.tick;
        let Some(front) = self.front.as_deref_mut() else {
            return false;
        };
        let now = crate::play::clock();
        let passed = now.wrapping_sub(core::mem::replace(&mut self.shown_at, now));
        match &mut self.board {
            Some(Finished::Pure(pages)) => front.refresh(pages, field),
            Some(Finished::Table(board)) => board.advance(passed as f32 / 1e6),
            None => {}
        }
        if self.board.is_some() || !front.has_results() {
            return false;
        }
        self.board = front.finished(field);
        self.leg = field.next_leg();
        if matches!(self.board, Some(Finished::Pure(_))) {
            note(&format!("results pages up, free {} B", crate::free().1));
        }
        self.disc = None;
        self.board.is_some()
    }

    /// The d-pad the last [`Self::press`] left on the results table, for the race's spectator
    /// camera ([`n3ds_drive::results::Board::spectate`]).
    pub fn spectate(&mut self, field: &mut Field) {
        if let Some(Finished::Table(board)) = &self.board {
            board.spectate(&mut field.race, &mut self.input);
        }
    }

    /// START opens and closes the pause list; the finished race's screens take their own.
    pub fn press(
        &mut self,
        down: CtrlButtons,
        data: &SceCtrlData,
        mode: &str,
        view: CameraView,
        note: &mut impl FnMut(&str),
    ) -> Press {
        let mut press = Press::default();
        let triangle_leaves = self.front.as_deref().is_some_and(Front::triangle_leaves);
        let menu = recorded(data).for_menu(triangle_leaves);
        self.nav.feed(TICK_SECONDS, menu.held, &mut self.input);
        let start = down.contains(CtrlButtons::START);
        if let Some(board) = &mut self.board {
            let chosen = match board {
                Finished::Table(board) => board.press(&mut self.input, start),
                Finished::Pure(pages) => pages.press(&mut self.input, start, self.tick),
            };
            press.confirmed = true;
            if chosen.next {
                // The race loop ends as on a leave; the caller loads the next circuit.
                self.flow.again();
                self.next = true;
                press.stopped = true;
                return press;
            }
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
        } else if start && self.disc.is_none() {
            let command = self.flow.press(Key::Start);
            if command == Some(Command::Pause)
                && let Some(front) = self.front.as_deref_mut()
            {
                match front.pause_menu(mode, &mut self.view, view) {
                    Ok(menu) => self.disc = Some(menu),
                    Err(error) => note(&error),
                }
            }
            command
        } else if let (Some(pause), Some(front)) = (&mut self.disc, &mut self.front) {
            press.confirmed = down.contains(CtrlButtons::CROSS);
            let asked = front.pause_update(pause, &mut self.input, start);
            press.mix = asked.changed.then(|| front.options().audio);
            press.display = asked.changed.then(|| front.options().display);
            if asked.restart {
                self.flow.choose(flow::Pause::Restart)
            } else if asked.quit {
                self.flow.choose(flow::Pause::Quit)
            } else if asked.resume {
                self.flow.press(Key::Back)
            } else {
                None
            }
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

    /// The script's `again=` word: the race starts again, as RESTART RACE does.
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
        if !self.flow.paused()
            && let Some(mut pause) = self.disc.take()
            && let Some(front) = &mut self.front
        {
            front.pause_close(&mut pause);
            press.closed = Some(front.options());
        }
        press
    }

    /// The medal or cup of a finished race's page, over the screen [`Self::draw`] drew.
    pub fn draw_cup(&mut self, screen: &mut gu::Gpu) {
        if let Some(front) = self.front.as_deref_mut() {
            front.draw_cup(screen, self.board.as_ref(), self.tick);
        }
    }

    /// The disc's screen, over the race already drawn.
    pub fn draw(&mut self) {
        let Some(front) = self.front.as_deref_mut() else {
            return;
        };
        if let Some(board) = &self.board {
            front.draw_board(board);
        } else if let Some(pause) = &mut self.disc {
            front.draw_pause(pause);
        }
    }
}
