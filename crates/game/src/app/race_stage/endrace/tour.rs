//! HD's `EndRace Results` in a network Tournament: the leg's table and the running standings,
//! three seconds each, as Pulse's Tournament results alternate
//! (`docs/networking/tournament.md`, "What a player sees").

use oag_ui_screens::endrace::{FieldResults, FieldRow, Headline};

use super::{EndRaceRuntime, ResultsModel};

/// Seconds a page stays up: Pulse's own toggle (`EndRaceResults_Update`, `0x088da530`).
const PAGE_SECONDS: f32 = 3.0;

#[derive(Debug)]
pub(super) struct Pages {
    standings: FieldResults,
    elapsed: f32,
    shown: bool,
}

impl Pages {
    pub(super) fn tick(&mut self, seconds: f32) {
        self.elapsed += seconds;
        if self.elapsed > PAGE_SECONDS {
            self.elapsed = 0.0;
            self.shown = !self.shown;
        }
    }
}

/// The table to draw: the leg's `results`, or the standings while their page is up.
pub(super) fn page<'a>(pages: Option<&'a Pages>, results: &'a FieldResults) -> &'a FieldResults {
    pages
        .filter(|pages| pages.shown)
        .map_or(results, |pages| &pages.standings)
}

impl EndRaceRuntime {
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
            speed_lap: None,
        };
        match &mut self.standings {
            Some(pages) => pages.standings = standings,
            None => {
                self.standings = Some(Pages {
                    standings,
                    elapsed: 0.0,
                    shown: false,
                });
            }
        }
    }
}
