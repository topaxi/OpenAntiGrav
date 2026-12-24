//! Leaving a network race that still runs: it cannot be paused or come back to from the menus, so
//! the first press asks and the second leaves.

use oag_ui::frontend::Draw;
use web_time::{Duration, Instant};

use crate::app::stage::Stage;

use super::Session;

/// How long the question stands. **Chosen.**
const ASKED_FOR: Duration = Duration::from_secs(3);

impl Session {
    /// Whether this press only asks. A race this player has finished, or one whose link is gone,
    /// is left at once.
    pub(crate) fn asks_before_leaving(&mut self) -> bool {
        let flying = matches!(self.stack.top(), Stage::Race(stage)
            if !stage.race.core.sim.finished() && stage.endrace.is_none());
        if self.net.is_none() || !flying {
            self.leave_asked = None;
            return false;
        }
        if self.leave_asked.take().is_some_and(open) {
            return false;
        }
        self.leave_asked = Some(Instant::now());
        true
    }

    /// The question over the race, on the overlay grid `grid`; empty when none stands.
    pub(crate) fn leave_screen(&self, grid: (f32, f32)) -> Vec<Draw> {
        if !self.leave_asked.is_some_and(open) || !matches!(self.stack.top(), Stage::Race(_)) {
            return Vec::new();
        }
        let (id, english) = if self.by_touch() {
            ("OAG_NET_LEAVE_AGAIN_TOUCH", "TAP PAUSE AGAIN TO LEAVE")
        } else {
            ("OAG_NET_LEAVE_AGAIN", "PRESS AGAIN TO LEAVE THE RACE")
        };
        let text = self
            .shell
            .as_ref()
            .and_then(|shell| shell.strings.get(id))
            .unwrap_or(english);
        crate::replay_view::notice_draw(grid, text)
    }
}

fn open(asked: Instant) -> bool {
    asked.elapsed() < ASKED_FOR
}
