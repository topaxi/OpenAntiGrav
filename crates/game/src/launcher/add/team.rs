//! "Which team is this skin for?": the question for a skin that names no team
//! (`docs/ui/launcher.md`, "Player skins").

use std::collections::HashMap;
use std::path::PathBuf;

use oag_gameplay::input::{Button, Input};
use oag_ui_screens::shell::launcher::button::HEIGHT;
use oag_ui_screens::shell::launcher::page::LEFT;

use super::{Action, Launcher, Mode, Step};

/// A game that takes player skins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkinGame {
    /// The title's name, as the game list shows it.
    pub name: &'static str,
    /// Its folder under the skins folder.
    pub folder: &'static str,
    /// Each team's folder and the name Ship Select shows.
    pub teams: Vec<(String, String)>,
}

/// A picture or zip the player has to name a team for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unteamed {
    /// The file.
    pub file: PathBuf,
    /// What the question is headed with.
    pub name: String,
    /// The games it can be a skin for.
    pub games: Vec<SkinGame>,
}

/// The team picked for one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// The game's folder under the skins folder.
    pub folder: &'static str,
    /// The team's folder under that.
    pub team: String,
    /// The team as Ship Select shows it.
    pub label: String,
}

/// The answers, by file.
pub type Choices = HashMap<PathBuf, Choice>;

/// What the answers are for.
#[derive(Debug, Clone)]
pub(super) enum Then {
    /// Judging these files again, before the player is asked to copy or move.
    Check(Vec<PathBuf>),
    /// The copy worker, which waits on a picked document; the copy screen's name for it.
    Answer(String),
}

/// The questions being walked, one picture at a time.
#[derive(Debug, Clone)]
pub(super) struct Questions {
    pictures: Vec<Unteamed>,
    /// One per picture answered so far, in order.
    chosen: Vec<Choice>,
    /// The game picked for the picture now asked about, when more than one could take it.
    game: Option<usize>,
    then: Then,
}

/// The team buttons a row holds: twelve teams stacked would run off the screen.
const COLUMNS: usize = 3;
/// How far apart the columns are, and how wide a button in one.
const PITCH: f32 = 146.0;
const WIDTH: f32 = 140.0;
/// The layout's height, which a long list at a phone's size passes in [`COLUMNS`].
const PAGE: f32 = 272.0;

/// The team buttons in rows from `top`, what closes the list under them.
pub(super) fn grid(actions: Vec<Action>, top: f32, scale: f32) -> Vec<(Action, [f32; 4])> {
    let teams = actions.len().saturating_sub(1);
    let step = (HEIGHT + 4.0) * scale;
    let too_tall = top + teams.div_ceil(COLUMNS) as f32 * step + HEIGHT * scale > PAGE;
    let columns = if too_tall { COLUMNS + 1 } else { COLUMNS };
    let pitch = PITCH * COLUMNS as f32 / columns as f32;
    let width = WIDTH - (PITCH - pitch);
    // The rows close up when even that many columns would run off the bottom.
    let rows = teams.div_ceil(columns) as f32;
    let room = (PAGE - 4.0 - HEIGHT * scale - top) / rows.max(1.0);
    let step = step.min(room.max(HEIGHT * scale));
    actions
        .into_iter()
        .enumerate()
        .map(|(i, action)| {
            let (column, row) = if i < teams {
                (i % columns, i / columns)
            } else {
                (0, teams.div_ceil(columns))
            };
            let y = top + row as f32 * step;
            let x = LEFT + column as f32 * pitch;
            (action, [x, y, width, HEIGHT * scale])
        })
        .collect()
}

/// Where `focus` goes among the buttons of [`grid`], the last one below the grid.
pub(super) fn step(focus: usize, buttons: &[(Action, [f32; 4])], input: &mut Input) -> usize {
    let count = buttons.len();
    let last = count - 1;
    let columns = buttons[..last]
        .iter()
        .filter(|(_, rect)| rect[1] == buttons[0].1[1])
        .count()
        .max(1);
    let mut at = focus.min(last);
    if input.take(Button::Right) {
        at = (at + 1) % count;
    }
    if input.take(Button::Left) {
        at = (at + count - 1) % count;
    }
    if input.take(Button::Down) {
        at = match at {
            at if at == last => 0,
            at => (at + columns).min(last),
        };
    }
    if input.take(Button::Up) {
        at = match at {
            at if at < columns => last,
            at if at == last => (last - 1) / columns * columns,
            at => at - columns,
        };
    }
    at
}

impl Questions {
    fn asked(&self) -> &Unteamed {
        &self.pictures[self.chosen.len()]
    }

    /// The game whose teams are listed, `None` while the game is being asked.
    fn game(&self) -> Option<&SkinGame> {
        let games = &self.asked().games;
        match self.game {
            Some(at) => games.get(at),
            None => (games.len() == 1).then(|| &games[0]),
        }
    }

    pub(super) fn name(&self) -> &str {
        &self.asked().name
    }

    /// Whether the buttons are the team grid.
    pub(super) fn lists_teams(&self) -> bool {
        self.game().is_some()
    }

    pub(super) fn actions(&self) -> Vec<Action> {
        let count = self
            .game()
            .map_or_else(|| self.asked().games.len(), |game| game.teams.len());
        (0..count)
            .map(Action::Pick)
            .chain([Action::Cancel])
            .collect()
    }

    /// The words on the button of choice `at`.
    pub(super) fn label(&self, at: usize) -> String {
        self.game().map_or_else(
            || self.asked().games[at].name.to_string(),
            |game| game.teams[at].1.clone(),
        )
    }
}

impl Launcher {
    /// Puts the questions for `pictures` up.
    pub(super) fn ask_teams(&mut self, pictures: Vec<Unteamed>, then: Then) {
        self.add.focus = 0;
        self.add.step = Step::Team(Box::new(Questions {
            pictures,
            chosen: Vec::new(),
            game: None,
            then,
        }));
    }

    /// The copy worker asks for teams. Not asked when the copy is no longer running.
    pub fn set_team_question(&mut self, pictures: Vec<Unteamed>) {
        if let Step::Working {
            game,
            cancelled: false,
            ..
        } = &self.add.step
        {
            let game = game.clone();
            self.ask_teams(pictures, Then::Answer(game));
        }
    }

    /// The answers for [`Self::set_team_question`], once: empty when the player backed out before
    /// naming any.
    pub fn take_team_answer(&mut self) -> Option<Vec<Choice>> {
        self.add.teams_answer.take()
    }

    pub(super) fn pick(&mut self, at: usize) {
        let Step::Team(questions) = &mut self.add.step else {
            return;
        };
        self.add.focus = 0;
        let Some(game) = questions.game() else {
            // A game with no team to ask about is the whole answer.
            let picked = &questions.asked().games[at];
            if picked.teams.len() > 1 {
                questions.game = Some(at);
                return;
            }
            let folder = picked.folder;
            let (team, label) = picked.teams.first().cloned().unwrap_or_default();
            self.choose(folder, team, label);
            return;
        };
        let (team, label) = game.teams[at].clone();
        let folder = game.folder;
        self.choose(folder, team, label);
    }

    /// Takes the answer for the picture asked about, and moves on to the next.
    fn choose(&mut self, folder: &'static str, team: String, label: String) {
        let Step::Team(questions) = &mut self.add.step else {
            return;
        };
        questions.chosen.push(Choice {
            folder,
            team,
            label,
        });
        questions.game = None;
        if questions.chosen.len() == questions.pictures.len() {
            self.close_teams();
        }
    }

    /// Ends the questions with what has been answered: the files not answered for are left out.
    pub(super) fn close_teams(&mut self) {
        let Step::Team(questions) = std::mem::replace(&mut self.add.step, Step::Idle) else {
            return;
        };
        let Questions {
            pictures,
            chosen,
            then,
            ..
        } = *questions;
        match then {
            Then::Check(mut files) => {
                let dropped = &pictures[chosen.len()..];
                files.retain(|file| !dropped.iter().any(|p| p.file == *file));
                files.retain(|file| {
                    !dropped
                        .iter()
                        .any(|p| super::skin::is_info_of(file, std::slice::from_ref(&p.file)))
                });
                let answers: Choices = pictures.into_iter().map(|p| p.file).zip(chosen).collect();
                if !files.is_empty() {
                    self.add.want_check = Some((files, answers));
                }
            }
            Then::Answer(game) => {
                self.add.teams_answer = Some(chosen);
                self.add.step = Step::Working {
                    game,
                    mode: Mode::Copy,
                    percent: 100,
                    cancelled: false,
                };
            }
        }
    }
}

#[cfg(test)]
mod tests;
