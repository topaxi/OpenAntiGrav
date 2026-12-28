//! The save notice in a running game: the icon or failure line over whatever is on screen, and
//! the question asked about a failed save once nothing is being driven (`docs/ui/save-notice.md`).

use oag_display::space::Space;
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui::save_notice::{self, Asking, Notice, SaveNotice, Source};
use oag_ui_screens::prompt::{Confirm, ConfirmLabels};
use oag_ui_screens::save_picture;

use super::Session;
use crate::app::overlay::{Prompt, Purpose};
use crate::app::stage::Stage;
use crate::save_report::{self, Retry};
use oag_title::save_icon::SaveIcon;
use oag_title::save_words::SaveWords;

/// The notice's state between ticks.
#[derive(Debug, Default)]
pub(crate) struct State {
    model: SaveNotice,
    asking: Asking,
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
        let Some(source) = self.saves.asking.ask(failed, showing, free) else {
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
        let (Some(notice), None) = (self.saves.model.notice(), self.saves.asking.asked()) else {
            return Vec::new();
        };
        match notice {
            Notice::Saving { source, ticks } => {
                self.refresh_cursor();
                let racing = matches!(self.stack.top(), Stage::Race(_));
                let icon = self.save_icon();
                let (spot, alpha) = save_notice::icon_look(icon, racing, ticks);
                save_picture::draw(
                    &self.cursor_sheet,
                    source,
                    racing,
                    overlay.size,
                    spot,
                    alpha,
                )
                .into_iter()
                .collect()
            }
            Notice::Failed(_) => {
                let (_, strings) = self.save_words();
                let text = save_notice::failed_text(&strings);
                let racing = matches!(self.stack.top(), Stage::Race(_));
                let footer = if racing {
                    Vec::new()
                } else {
                    self.footer_boxes(overlay, rect)
                };
                let place = save_notice::failed_place(racing, &text, overlay.size, &footer);
                save_notice::draw(&text, overlay.size, place)
            }
        }
    }

    /// The icon of the pressing on screen.
    fn save_icon(&self) -> Option<SaveIcon> {
        self.shell
            .as_ref()
            .map(|shell| shell.title.save_icon.on(shell.platform))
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
        self.saves.asking.answered();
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
