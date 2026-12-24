//! HD's `EndRace Results` in a network Tournament: the leg's table and the running standings,
//! three seconds each, as Pulse's Tournament results alternate
//! (`docs/networking/tournament.md`, "What a player sees").

use std::borrow::Cow;

use oag_ui_screens::endrace::{FieldResults, FieldRow, Headline, Layout};

use super::{EndRaceRuntime, ResultsModel, Which};
use crate::scoreboard::FINAL_HOLD_TICKS;

/// Seconds a page stays up: Pulse's own toggle (`EndRaceResults_Update`, `0x088da530`).
const PAGE_SECONDS: f32 = 3.0;

#[derive(Debug)]
pub(super) struct Pages {
    standings: FieldResults,
    elapsed: f32,
    shown: bool,
    /// Ticks the standings page has been up.
    seen: u32,
}

impl Pages {
    pub(super) fn tick(&mut self, seconds: f32) {
        self.elapsed += seconds;
        if self.elapsed > PAGE_SECONDS {
            self.elapsed = 0.0;
            self.shown = !self.shown;
        }
        self.seen = self.seen.saturating_add(u32::from(self.shown));
    }
}

/// The results screen as drawn: without its `CONFIRM` prompt while `confirm_held`.
pub(super) fn layout(results: &Layout, confirm_held: bool) -> Cow<'_, Layout> {
    if !confirm_held {
        return Cow::Borrowed(results);
    }
    let mut bare = results.clone();
    bare.screen.texts.retain(|text| {
        !matches!(
            text.name.as_deref(),
            Some("ControlTextConfirm" | "ControlTextConfirmButton")
        )
    });
    Cow::Owned(bare)
}

/// The table to draw: the leg's `results`, or the standings while their page is up.
pub(super) fn page<'a>(pages: Option<&'a Pages>, results: &'a FieldResults) -> &'a FieldResults {
    pages
        .filter(|pages| pages.shown)
        .map_or(results, |pages| &pages.standings)
}

impl EndRaceRuntime {
    /// Whether this is the screen a Tournament's last results hold: only the results screen
    /// is left by one confirm.
    fn holds_confirm(&self) -> bool {
        matches!(self.results, ResultsModel::Hd(_)) && self.flow.which() == Which::Results
    }

    /// Whether a confirm does nothing on a Tournament's last results: the standings are still
    /// to come, or are up and have not been long enough to be left.
    pub(crate) fn confirm_is_dead(&self) -> bool {
        self.holds_confirm()
            && self
                .standings
                .as_ref()
                .is_none_or(|pages| pages.shown && pages.seen < FINAL_HOLD_TICKS)
    }

    /// A confirm on a Tournament's last results: `true` while it does not leave them. On the
    /// race's own page it turns to the standings, whose hold counts from here.
    pub(crate) fn swallow_final_confirm(&mut self) -> bool {
        if !self.holds_confirm() {
            return false;
        }
        let Some(pages) = &mut self.standings else {
            return true;
        };
        if pages.seen >= FINAL_HOLD_TICKS {
            return false;
        }
        if !pages.shown {
            pages.shown = true;
            pages.elapsed = 0.0;
            // This tick is the first of the standings.
            pages.seen = 1;
        }
        true
    }

    /// Whether the standings page is up, `None` while there are no standings or the results
    /// screen has been left.
    pub(crate) fn standings_shown(&self) -> Option<bool> {
        self.standings
            .as_ref()
            .filter(|_| self.flow.which() == Which::Results)
            .map(|pages| pages.shown)
    }

    /// Gives the standings page its `rows`, or retakes them: the server's totals land after
    /// the screen has opened. Nothing on a title with no HD results table.
    pub(crate) fn set_standings(&mut self, rows: Vec<FieldRow>) {
        let ResultsModel::Hd(results) = &self.results else {
            return;
        };
        let standings = FieldResults {
            headline: Headline::Standings,
            rows,
            loyalty: results.loyalty,
            detonator: None,
            zone_run: None,
            lap_table: None,
        };
        match &mut self.standings {
            Some(pages) => pages.standings = standings,
            None => {
                self.standings = Some(Pages {
                    standings,
                    elapsed: 0.0,
                    shown: false,
                    seen: 0,
                });
            }
        }
    }
}
