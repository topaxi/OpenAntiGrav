//! The boot notice: the head of `crate::notice::Queue` over the loading screen, which holds
//! the hand-off to the boot movies until the player has answered (`docs/architecture/menus.md`,
//! "Boot notices").
//!
//! The dialog is `oag_ui_screens::prompt::Confirm` with OK on the left (the answer it opens on,
//! and what Back means) and OK, DON'T SHOW AGAIN on the right, drawn in the loading screen's own
//! grid with the title's menu skin and the title's font. The details (zip file names) are lines
//! under the message; the ones that do not fit are one "AND N MORE" line.

use oag_display::space::Space;
use oag_gameplay::input::{Button, Input};
use oag_ui::font::Atlas;
use oag_ui::frontend::{Align, Draw};
use oag_ui::language::StringTable;
use oag_ui::menu::Skin;
use oag_ui::pointer::Pointer;
use oag_ui_screens::prompt::{Confirm, ConfirmLabels, Outcome};

use super::Session;
use crate::app::stage::Stage;
use crate::notice::{Notice, Queue, words};
use crate::settings::Settings;

/// One line's height in the loading screen's 480x272 grid.
const LINE: f32 = 15.0;
/// The text scale for a face of `crate::loading::AUTHORED_LINE_HEIGHT`.
const TEXT_SCALE: f32 = 0.85;
/// What the dialog stands on: the loading screen behind it does not show through.
const BACKING: [f32; 4] = [0.02, 0.03, 0.05, 1.0];

/// The id of the "AND N MORE" line (`%d` is the count).
const MORE: &str = "OAG_NOTICE_MORE";

/// The words every notice's answers use, already in the player's language.
#[derive(Debug, Clone)]
struct Answers {
    ok: String,
    remember: String,
    more: String,
}

/// The notices still to show, and the dialog for the one on screen.
#[derive(Debug)]
pub(crate) struct BootNotice {
    queue: Queue,
    confirm: Option<Confirm>,
    skin: Skin,
    /// The type size in the loading screen's grid: the face normalised the way the loading
    /// screen's own text is (`crate::loading::AUTHORED_LINE_HEIGHT`).
    line: f32,
    scale: f32,
    answers: Answers,
    /// The settings write of the last "don't show again", off the frame thread.
    save: Option<oag_thread::Task<()>>,
}

impl BootNotice {
    /// The notices of `queue`, or `None` when there is nothing to say.
    pub(crate) fn new(
        queue: Queue,
        skin: Skin,
        face_line_height: f32,
        strings: &StringTable,
    ) -> Option<Self> {
        if queue.is_empty() {
            return None;
        }
        let word = |id: &str| strings.get(id).unwrap_or_default().to_string();
        let answers = Answers {
            ok: word(words::OK),
            remember: word(words::OK_DONT_SHOW_AGAIN),
            more: word(MORE),
        };
        let mut notice = Self {
            queue,
            confirm: None,
            skin,
            line: LINE,
            scale: if face_line_height > 0.0 {
                TEXT_SCALE * crate::loading::AUTHORED_LINE_HEIGHT / face_line_height
            } else {
                TEXT_SCALE
            },
            answers,
            save: None,
        };
        notice.open_head();
        Some(notice)
    }

    /// Whether a notice is on screen.
    pub(crate) fn is_open(&self) -> bool {
        self.confirm.is_some()
    }

    /// The title and text on screen, for the state log.
    pub(crate) fn head(&self) -> Option<&Notice> {
        self.queue.head()
    }

    fn open_head(&mut self) {
        self.confirm = self.queue.head().map(|notice| {
            Confirm::new(ConfirmLabels {
                title: notice.title.clone(),
                message: notice.message.clone(),
                yes: self.answers.remember.clone(),
                no: self.answers.ok.clone(),
            })
            .with_metrics(self.line, self.scale)
        });
    }

    /// One tick of the player's input: `input` is the pad and keyboard, `pointer` the mouse or
    /// finger in the loading screen's grid, `back` the button that leaves. An answer takes the
    /// notice off the queue and, for "don't show again", writes `settings` on a thread of its
    /// own.
    pub(crate) fn tick(
        &mut self,
        input: &mut Input,
        pointer: &Pointer,
        back: Button,
        settings: &mut Settings,
    ) {
        let Some(confirm) = self.confirm.as_mut() else {
            return;
        };
        confirm.set_roles(oag_ui::roles::Roles {
            back,
            help: Button::Triangle,
        });
        let mut outcome = confirm.update(input);
        if outcome == Outcome::Pending {
            outcome = confirm.pointer(pointer, &self.skin);
        }
        let remember = match outcome {
            Outcome::Pending => return,
            Outcome::Accepted => true,
            Outcome::Cancelled => false,
        };
        if self.queue.answer(remember, &mut settings.notices) {
            let written = settings.clone();
            self.save = Some(oag_thread::Task::spawn("notice-save", move || {
                if let Err(why) = crate::settings::save(&written) {
                    log::warn!("could not keep the notice answer: {why:#}");
                }
            }));
        }
        self.open_head();
    }

    /// The dialog over the loading screen: scrim, panel, message, the file names that fit and
    /// the answers. Empty when no notice is open.
    pub(crate) fn draws(&self, atlas: &Atlas) -> Vec<Draw> {
        let (Some(confirm), Some(notice)) = (self.confirm.as_ref(), self.queue.head()) else {
            return Vec::new();
        };
        let mut out = vec![Draw::Fill {
            rect: [-4000.0, -4000.0, 8000.0, 8000.0],
            color: BACKING,
        }];
        out.extend(confirm.draw(&self.skin));
        let body = confirm.body(&self.skin);
        let message_lines =
            oag_ui::font::wrap(atlas, &notice.message, body.scale, body.width).len();
        let first = body.y + body.line * (message_lines as f32 + 0.5);
        let room = ((body.answers_y - first) / body.line).floor().max(0.0) as usize;
        let lines = detail_lines(&notice.details, room, &self.answers.more);
        for (index, text) in lines.into_iter().enumerate() {
            out.push(Draw::Text {
                x: body.x,
                y: first + body.line * index as f32,
                scale: body.scale,
                color: self.skin.normal(),
                border: None,
                align: Align::Left,
                text,
                wrap_width: None,
            });
        }
        out
    }
}

impl Session {
    /// Queues the notices of the boot the loading screen is for, when the run has a player to
    /// answer them. Called as the loading stage goes up, so it knows the title, the packs the
    /// scan skipped and the language.
    pub(crate) fn arm_boot_notice(&mut self) {
        let Stage::Loading(stage) = self.stack.top() else {
            return;
        };
        let (true, Some(shell)) = (self.boot_notice_answerable, stage.shell.as_ref()) else {
            return;
        };
        let queue = Queue::for_boot(
            shell.title,
            &shell.encrypted_dlc,
            &self.settings.notices,
            &shell.strings,
        );
        let skin = Skin::new(shell.menu_skin, Space::PSP, shell.font.line_height);
        self.boot_notice = BootNotice::new(queue, skin, shell.font.line_height, &shell.strings);
    }

    /// Whether a notice holds the loading screen.
    pub(crate) fn boot_notice_open(&self) -> bool {
        self.boot_notice.as_ref().is_some_and(BootNotice::is_open)
    }

    /// One tick of the player's answer to the notice over the loading screen. The loading
    /// stage's own tick waits while one is open ([`Self::boot_notice_open`]).
    pub(crate) fn tick_boot_notice(&mut self, pointer: Pointer, rect: (f32, f32, f32, f32)) {
        if !matches!(self.stack.top(), Stage::Loading(_)) {
            return;
        }
        let back = crate::prompts::chooser_back(self.settings.controls.menu_back_value());
        let pointer = super::pointer::in_grid(pointer, Space::PSP, rect, 1.0);
        let Some(notice) = self.boot_notice.as_mut() else {
            return;
        };
        notice.tick(
            self.controls.buttons_mut(),
            &pointer,
            back,
            &mut self.settings,
        );
    }
}

/// `details` as at most `room` lines: all of them when they fit, otherwise the first ones and
/// a last line saying how many more there are (`more` holds a `%d`).
fn detail_lines(details: &[String], room: usize, more: &str) -> Vec<String> {
    if details.len() <= room {
        return details.to_vec();
    }
    if room < 2 {
        return Vec::new();
    }
    let shown = room - 1;
    let mut lines = details[..shown].to_vec();
    lines.push(more.replace("%d", &(details.len() - shown).to_string()));
    lines
}

#[cfg(test)]
mod tests;
