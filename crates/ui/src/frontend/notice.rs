//! The boot chain's save notice: what is selected on it, how it is answered, and dropping it
//! once the player asked not to see it again (`docs/ui/save-notice.md`, "Boot notice").

use oag_core::buttons::Input;
use oag_title::SaveNotice;

use super::Frontend;
use crate::pointer::Pointer;
use crate::storage_warning::{Answer, Choice};

/// The notice this boot carries, and where its selection is.
#[derive(Debug, Clone, Copy)]
pub(super) struct Notice {
    pub(super) what: SaveNotice,
    pub(super) choice: Choice,
}

impl Frontend {
    /// Declares the title's save notice, so the chain's screen can be answered. On a
    /// PlayStation 2 pressing with a place of its own, the step moves there.
    pub fn set_save_notice(&mut self, mut notice: SaveNotice, ps2: bool) {
        if let Some(place) = notice.ps2.filter(|_| ps2) {
            notice.layout.body[1] = place.body_top;
            self.place_ahead_of(notice.screen, place.ahead_of);
        }
        self.save_notice = Some(Notice {
            what: notice,
            choice: Choice::default(),
        });
    }

    /// Moves the chain step `screen` directly ahead of `ahead_of`, and stands on it where the
    /// chain opened there.
    fn place_ahead_of(&mut self, screen: &str, ahead_of: &str) {
        let Some(from) = self.steps.iter().position(|step| step.state == screen) else {
            return;
        };
        let step = self.steps.remove(from);
        let Some(to) = self.steps.iter().position(|step| step.state == ahead_of) else {
            self.steps.insert(from, step);
            return;
        };
        let state = step.state;
        self.steps.insert(to, step);
        if to == 0 {
            // Applied at once: the chain has not run a frame, and a skip has to see it.
            self.machine.transition_to(state);
        }
    }

    /// Takes the notice out of the chain, for a player who asked not to see it again and for
    /// a run nobody answers. A boot standing on it goes on.
    pub fn skip_save_notice(&mut self) {
        let Some(screen) = self.save_notice.map(|notice| notice.what.screen) else {
            return;
        };
        if self.machine.is(screen) {
            self.advance("the save notice is not asked");
        }
        self.save_notice = None;
        self.steps.retain(|step| step.state != screen);
    }

    /// The answer the player gave since it was last taken.
    pub fn take_save_answer(&mut self) -> Option<Answer> {
        self.save_answer.take()
    }

    /// The notice on screen, if the chain is standing on it.
    pub(super) fn open_notice(&self) -> Option<&Notice> {
        self.save_notice
            .as_ref()
            .filter(|notice| self.machine.is(notice.what.screen))
    }

    /// The notice on screen.
    #[must_use]
    pub fn on_save_notice(&self) -> bool {
        self.open_notice().is_some()
    }

    fn answer_notice(&mut self, answer: Answer) {
        self.save_answer = Some(answer);
        self.navs.push(crate::menu::nav::Nav::Accept);
        self.advance("the save notice was answered");
        self.skip_save_notice();
    }

    pub(super) fn update_save_notice(&mut self, input: &mut Input) {
        let Some(notice) = self.save_notice.as_mut() else {
            return;
        };
        let before = notice.choice.selected();
        let answer = notice.choice.update(input);
        if notice.choice.selected() != before {
            self.navs.push(crate::menu::nav::Nav::Moved(None));
        }
        if let Some(answer) = answer {
            self.answer_notice(answer);
        }
    }

    pub(super) fn pointer_save_notice(&mut self, pointer: &Pointer) {
        let size = self.space.size;
        let Some(notice) = self.save_notice.as_mut() else {
            return;
        };
        let before = notice.choice.selected();
        let answer = notice.choice.pointer(pointer, &notice.what.layout, size);
        if notice.choice.selected() != before {
            self.navs.push(crate::menu::nav::Nav::Moved(None));
        }
        if let Some(answer) = answer {
            self.answer_notice(answer);
        }
    }
}
