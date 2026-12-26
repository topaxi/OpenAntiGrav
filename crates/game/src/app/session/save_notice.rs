//! The save notice in a running game: the line over whatever is on screen, and the question
//! asked about a failed save once nothing is being driven (`docs/ui/save-notice.md`).

use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui::save_notice::{self, SaveNotice, Source};
use oag_ui_screens::prompt::{Confirm, ConfirmLabels};

use super::Session;
use crate::app::overlay::{Prompt, Purpose};
use crate::save_report::{self, Retry};
use oag_title::save_words::SaveWords;

/// The notice's state between ticks.
#[derive(Debug, Default)]
pub(crate) struct State {
    model: SaveNotice,
    /// The source the prompt on screen asks about.
    asked: Option<Source>,
}

impl Session {
    /// One tick: reads what the writers say, and asks about a failure when the menus are up
    /// with nothing else on them.
    pub(crate) fn tick_saves(&mut self) {
        let (pending, failed) = save_report::snapshot();
        self.saves.model.tick(pending, failed);
        if let Some(source) = self.saves.asked {
            // Closed by another route than an answer: the failure stays and is asked again.
            if !self.stack.menus().is_some_and(|stage| {
                stage
                    .prompt
                    .as_ref()
                    .is_some_and(|prompt| prompt.purpose == Purpose::SaveFailed(source))
            }) {
                self.saves.asked = None;
            }
            return;
        }
        let Some(source) = failed.first() else {
            return;
        };
        if !self.stack.menu_tree_on_top()
            || !self
                .stack
                .menus()
                .is_some_and(|stage| stage.prompt.is_none())
        {
            return;
        }
        let (disc, strings) = self.save_words();
        let (yes, no) = save_notice::answers(&strings);
        let labels = ConfirmLabels {
            title: String::new(),
            message: save_notice::question(source, &disc, &strings),
            yes,
            no,
        };
        if let Some(stage) = self.stack.menus_mut() {
            stage.prompt = Some(Prompt::asking(
                Purpose::SaveFailed(source),
                Confirm::opened_on_yes(labels),
            ));
            self.saves.asked = Some(source);
        }
    }

    /// The disc's words for the title on screen and the table they are read from.
    fn save_words(&self) -> (SaveWords, StringTable) {
        match &self.shell {
            Some(shell) => (*shell.title.save_words, shell.strings.clone()),
            None => (
                SaveWords::NONE,
                oag_ui::strings::project_table(self.settings.language.as_deref()),
            ),
        }
    }

    /// The line over the screen, in the overlay's `grid`. Empty while the prompt says it.
    pub(crate) fn save_screen(&self, grid: (f32, f32)) -> Vec<Draw> {
        let (Some(line), None) = (self.saves.model.line(), self.saves.asked) else {
            return Vec::new();
        };
        let (disc, strings) = self.save_words();
        save_notice::draw(line, &save_notice::text(line, &disc, &strings), grid)
    }

    /// The words of the line on screen, for the drive's report.
    pub(crate) fn save_line_text(&self) -> Option<String> {
        let line = self.saves.model.line()?;
        let (disc, strings) = self.save_words();
        Some(save_notice::text(line, &disc, &strings))
    }

    /// The prompt about `source` was answered.
    pub(crate) fn save_answered(&mut self, source: Source, again: bool) {
        self.saves.asked = None;
        let Some(retry) = save_report::take(source) else {
            return;
        };
        if !again {
            return;
        }
        match retry {
            Retry::Records => crate::records::save_in_background(&self.records),
            Retry::Settings => self.benchmark.save_in_background(&self.settings),
            Retry::Ghost { path, key, replay } => {
                crate::ghosts::save_in_background_to(path, key, *replay);
            }
            Retry::Replay {
                root,
                target,
                replay,
            } => crate::replays::write_auto_in_background(root, target, replay),
            Retry::Music { path, title, state } => {
                crate::music_state::write_in_background(path, title, state);
            }
            Retry::Pilot { dir, name, text } => {
                match super::pilot_editor::write_pilot(&dir, &name, &text) {
                    Ok(()) => self.reload_pilot_roster(None),
                    Err(e) => {
                        log::error!("cannot save {name}: {e:#}");
                        save_report::failed(Retry::Pilot { dir, name, text });
                    }
                }
            }
            Retry::Keep(entry) => self.keep_replay(*entry),
        }
    }
}
