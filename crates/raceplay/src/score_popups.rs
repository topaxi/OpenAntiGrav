//! The floating `+N`: raising it from a tick's score adds, and placing it on a HUD.
//!
//! Detonator adds come from the cannon's events and Eliminator awards from
//! [`ScoreAward`]; both fill the same sixteen [`oag_hud::ScoreFeedback`] slots, one set per
//! craft's screen (`docs/ghidra/functions/ps3-hdfury-eu/eliminator-score.md`, "The popup").
//! Display only, out of the hash.

use super::*;
use oag_hud::{Anchor, ScorePopup};

impl RaceView {
    /// Raises this tick's score adds, then runs the HUD's own update once, so a popup is drawn
    /// already faded once. Called once per drawn tick, after every phase that can award.
    pub(crate) fn update_score_popups(&mut self, core: &SimRace) {
        let Some(style) = self.score_popup_style else {
            return;
        };
        let cannon = &mut self.score_feedback[core.player_slot()];
        for event in &core.sim.detonator_events {
            if let Some(points) = event.points {
                let points = points as f32;
                cannon.raise(points, Anchor::Point(event.at), style);
            }
        }
        for award in &core.sim.score_awards {
            self.score_feedback[usize::from(award.attacker)].raise(
                award.points,
                Anchor::Craft(award.victim),
                style,
            );
        }
        for feedback in &mut self.score_feedback {
            feedback.advance(core.sim.dt);
        }
    }
}

impl Race {
    /// The floating scores `slot`'s HUD draws this frame, by widget.
    #[must_use]
    pub(crate) fn score_popups(&self, slot: usize) -> [Option<ScorePopup>; oag_hud::SCORE_POPUPS] {
        let mut shown = [None; oag_hud::SCORE_POPUPS];
        let slots = self.view.score_feedback[slot].slots();
        if slots.iter().all(Option::is_none) {
            return shown;
        }
        let primary = slot == self.core.player_slot();
        let drawing = self.view.extra_viewpoint();
        if primary {
            self.view.reset_viewpoint();
        } else {
            self.view.set_viewpoint(&self.core, slot);
        }
        // The size of the screen this view draws into, as `Race::drawn_sight` takes it.
        let screen = if primary {
            self.view.sight.screen()
        } else {
            self.view.huds[slot].sight.screen()
        };
        for (out, popup) in shown.iter_mut().zip(slots) {
            *out = popup.and_then(|popup| {
                let at = match popup.at {
                    Anchor::Point(at) => at,
                    Anchor::Craft(craft) => {
                        self.view
                            .body_between(&self.core, usize::from(craft))
                            .position
                    }
                };
                let [x, y] = self
                    .view
                    .project_score_popup(&self.core, at, popup.rise, screen)?;
                Some(ScorePopup {
                    points: popup.points,
                    style: popup.style,
                    x,
                    y,
                    alpha: popup.alpha,
                })
            });
        }
        match drawing {
            Some(extra) => self.view.set_viewpoint(&self.core, extra),
            None => self.view.reset_viewpoint(),
        }
        shown
    }
}
