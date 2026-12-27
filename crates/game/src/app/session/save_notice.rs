//! The save notice in a running game: the icon or failure line over whatever is on screen, and
//! the question asked about a failed save once nothing is being driven (`docs/ui/save-notice.md`).

use oag_display::space::Space;
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui::save_notice::{self, Notice, Place, SaveNotice, Source, Sources};
use oag_ui_screens::prompt::{Confirm, ConfirmLabels};

use super::Session;
use crate::app::overlay::{Prompt, Purpose};
use crate::app::stage::Stage;
use crate::save_icon;
use crate::save_report::{self, Retry};
use oag_title::save_icon::{Pulse, Spot};
use oag_title::save_words::SaveWords;

/// The notice's state between ticks.
#[derive(Debug, Default)]
pub(crate) struct State {
    model: SaveNotice,
    /// The source the prompt on screen asks about.
    asked: Option<Source>,
}

impl State {
    /// The source to ask about now, if any. `showing` is the source of the save prompt on
    /// screen and `free` whether the menus can take a prompt. A prompt that went away without an
    /// answer leaves its failure, which is asked again once the menus are free.
    fn ask(&mut self, failed: Sources, showing: Option<Source>, free: bool) -> Option<Source> {
        if let Some(asked) = self.asked {
            if showing != Some(asked) {
                self.asked = None;
            }
            return None;
        }
        let source = failed.first().filter(|_| free)?;
        self.asked = Some(source);
        Some(source)
    }
}

impl Session {
    /// One tick: reads what the writers say, and asks about a failure when the menus are up
    /// with nothing else on them.
    pub(crate) fn tick_saves(&mut self) {
        let (pending, failed) = save_report::snapshot();
        self.saves.model.tick(pending, failed);
        let showing = self
            .stack
            .menus()
            .and_then(|stage| stage.prompt.as_ref())
            .and_then(|prompt| match prompt.purpose {
                Purpose::SaveFailed(source) => Some(source),
                _ => None,
            });
        let free = self.stack.menu_tree_on_top()
            && self
                .stack
                .menus()
                .is_some_and(|stage| stage.prompt.is_none());
        let Some(source) = self.saves.ask(failed, showing, free) else {
            return;
        };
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

    /// The notice over the screen, in the overlay's grid and window rectangle: the icon top
    /// right while a save runs; a failure's line at the top of a race, else in the right-hand
    /// corner above any footer text that reaches it. Empty while the prompt says it.
    pub(crate) fn save_screen(&mut self, overlay: Space, rect: (f32, f32, f32, f32)) -> Vec<Draw> {
        let (Some(notice), None) = (self.saves.model.notice(), self.saves.asked) else {
            return Vec::new();
        };
        match notice {
            Notice::Saving { source, ticks } => {
                self.refresh_cursor();
                let spot = self.save_spot();
                let alpha = self.save_pulse().alpha(ticks);
                save_icon::draw(&self.cursor_sheet, source, overlay.size, spot, alpha)
                    .into_iter()
                    .collect()
            }
            Notice::Failed(_) => {
                let (_, strings) = self.save_words();
                let text = save_notice::failed_text(&strings);
                let place = if matches!(self.stack.top(), Stage::Race(_)) {
                    Place::Top
                } else {
                    let footer = self.footer_boxes(overlay, rect);
                    Place::Corner {
                        bottom: save_notice::corner_above(&text, overlay.size, &footer),
                    }
                };
                save_notice::draw(&text, overlay.size, place)
            }
        }
    }

    /// Where the title on screen puts the icon; 2048's corner with no title.
    fn save_spot(&self) -> Spot {
        let racing = matches!(self.stack.top(), Stage::Race(_));
        self.shell.as_ref().map_or(Spot::CORNER, |shell| {
            let icon = shell.title.save_icon;
            if racing { icon.race } else { icon.menu }
        })
    }

    /// How the title on screen's icon pulses; 2048's with no title.
    fn save_pulse(&self) -> Pulse {
        self.shell
            .as_ref()
            .map_or(Pulse::VITA, |shell| shell.title.save_icon.pulse)
    }

    /// The notice on screen in words, for the drive's report: the failure's line, or `icon`.
    pub(crate) fn save_line_text(&self) -> Option<String> {
        match self.saves.model.notice()? {
            Notice::Saving { .. } => Some("icon".to_string()),
            Notice::Failed(_) => {
                let (_, strings) = self.save_words();
                Some(save_notice::failed_text(&strings))
            }
        }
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
        match retry.write_again() {
            None => {}
            Some(Retry::Records) => crate::records::save_in_background(&self.records),
            Some(Retry::Settings) => self.benchmark.save_in_background(&self.settings),
            Some(Retry::Pilot { dir, name, text }) => {
                match super::pilot_editor::write_pilot(&dir, &name, &text) {
                    Ok(()) => self.reload_pilot_roster(None),
                    Err(e) => {
                        log::error!("cannot save {name}: {e:#}");
                        save_report::failed(Retry::Pilot { dir, name, text });
                    }
                }
            }
            Some(Retry::Keep(entry)) => self.keep_replay(*entry),
            Some(Retry::Ghost { .. } | Retry::Replay { .. } | Retry::Music { .. }) => {
                unreachable!("written again above")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prompt_replaced_by_another_is_asked_again() {
        let failed = Sources::NONE.with(Source::Records);
        let mut state = State::default();
        assert_eq!(state.ask(failed, None, true), Some(Source::Records));
        assert_eq!(state.ask(failed, Some(Source::Records), false), None);
        // Another prompt takes its place, and stays for a while.
        assert_eq!(state.ask(failed, None, false), None);
        assert_eq!(state.ask(failed, None, false), None);
        assert_eq!(state.ask(failed, None, true), Some(Source::Records));
    }
}
