//! The walk a console port's player takes: menu, loading, race, pause, results, and back.
//!
//! Steps and presses only: drawing, buttons, loading and the results pages are the port's.
//! The rules at the end of a race are the desktop's: the results are up as soon as it is
//! over, START there advances them like the accept button, and a finished race has no pause
//! (`crates/game/src/app/race_stage/endrace.rs`). A launcher choosing the game would be a
//! step before [`Step::Menu`], which leaving the menu would go back to. A port files its records
//! at the finish and at a leave (`SimRace::file_record`).

/// Where the player is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Step {
    #[default]
    Menu,
    Loading,
    Race,
    Paused,
    Results,
}

/// A row of the pause list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pause {
    Continue,
    Restart,
    Quit,
}

pub const PAUSE_ROWS: [Pause; 3] = [Pause::Continue, Pause::Restart, Pause::Quit];

/// A press on an edge, never a button held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    /// START; on the menu, the pick was taken.
    Start,
    Confirm,
    Back,
    Up,
    Down,
    /// The port's own button that starts the race again.
    Restart,
}

/// What a press asks of the port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// Load the menu's pick.
    Load,
    /// Start the race of the same pick again.
    Restart,
    Pause,
    Resume,
    /// Drop the race and show the menu.
    Leave,
}

#[derive(Debug, Clone)]
pub struct Flow {
    step: Step,
    /// The row of the pause list in the port's own text list.
    row: usize,
    /// The steps entered since [`Flow::take_log`].
    log: Vec<Step>,
}

impl Default for Flow {
    fn default() -> Self {
        Self::at(Step::Menu)
    }
}

impl Flow {
    /// A walk that starts at `step`: a run that loads its race without a menu starts in it.
    #[must_use]
    pub fn at(step: Step) -> Self {
        Self {
            step,
            row: 0,
            log: vec![step],
        }
    }

    #[must_use]
    pub fn step(&self) -> Step {
        self.step
    }

    #[must_use]
    pub fn row(&self) -> usize {
        self.row
    }

    #[must_use]
    pub fn paused(&self) -> bool {
        self.step == Step::Paused
    }

    /// The steps entered since the last call, in order.
    pub fn take_log(&mut self) -> Vec<Step> {
        core::mem::take(&mut self.log)
    }

    /// A press. In [`Step::Results`] only where the port has no results pages of its own up:
    /// those take their presses themselves and answer with [`Flow::again`] or
    /// [`Flow::leave`].
    pub fn press(&mut self, press: Press) -> Option<Command> {
        match (self.step, press) {
            (Step::Menu, Press::Start) => Some(self.to(Step::Loading, Command::Load)),
            (Step::Race, Press::Start) => {
                self.row = 0;
                Some(self.to(Step::Paused, Command::Pause))
            }
            (Step::Race | Step::Paused | Step::Results, Press::Restart) => {
                Some(self.to(Step::Loading, Command::Restart))
            }
            (Step::Paused, Press::Start | Press::Back) => {
                Some(self.to(Step::Race, Command::Resume))
            }
            (Step::Paused, Press::Up) => {
                self.row = (self.row + PAUSE_ROWS.len() - 1) % PAUSE_ROWS.len();
                None
            }
            (Step::Paused, Press::Down) => {
                self.row = (self.row + 1) % PAUSE_ROWS.len();
                None
            }
            (Step::Paused, Press::Confirm) => self.choose(PAUSE_ROWS[self.row]),
            (Step::Results, Press::Start | Press::Confirm) => Some(self.leave()),
            _ => None,
        }
    }

    /// A row of the pause page taken, where the port's page reads the presses itself.
    pub fn choose(&mut self, pause: Pause) -> Option<Command> {
        if self.step != Step::Paused {
            return None;
        }
        Some(match pause {
            Pause::Continue => self.to(Step::Race, Command::Resume),
            Pause::Restart => self.to(Step::Loading, Command::Restart),
            Pause::Quit => self.leave(),
        })
    }

    /// The race the port was asked for is running.
    pub fn loaded(&mut self) {
        if self.step == Step::Loading {
            self.enter(Step::Race);
        }
    }

    /// The race the port was asked for did not load.
    pub fn failed(&mut self) {
        if self.step == Step::Loading {
            self.enter(Step::Menu);
        }
    }

    /// The race is over: its results are up from this tick.
    pub fn finished(&mut self) {
        if matches!(self.step, Step::Race | Step::Paused) {
            self.enter(Step::Results);
        }
    }

    /// RACE AGAIN on the finished race.
    pub fn again(&mut self) -> Command {
        self.to(Step::Loading, Command::Restart)
    }

    pub fn leave(&mut self) -> Command {
        self.to(Step::Menu, Command::Leave)
    }

    fn to(&mut self, step: Step, command: Command) -> Command {
        self.enter(step);
        command
    }

    fn enter(&mut self, step: Step) {
        if self.step != step {
            self.step = step;
            self.log.push(step);
        }
    }
}

#[cfg(test)]
mod tests;
