//! What a campaign race files, for every build: the desktop and a port call the same code, so
//! one finished race stores the same rows (`docs/architecture/persistence.md`).

use oag_records::{Counted, Key, Observation, Store};
use oag_tables::race_campaign::{Cell, Difficulty, Medal};

use super::value::{self, Facts};
use crate::SimRace;

/// The campaign cell a race was launched from, for a build that keeps no other state on it.
#[derive(Debug, Clone, Copy)]
pub struct CellRun<'a> {
    pub cell: &'a Cell,
    /// The rung the cell was launched on.
    pub difficulty: Difficulty,
    /// The title string the campaign's rows are filed under ([`oag_records::campaign_title`]).
    pub title: &'a str,
    /// The title's [`oag_title::Campaign::counting_modes`].
    pub counting: &'a [&'a str],
    /// The person's standings place on a Tournament's finished last leg
    /// ([`crate::tournament::Progress::final_rank`]), else `None`.
    pub tournament_rank: Option<u8>,
}

/// The tier `cell`'s targets on `difficulty` give a race whose figure [`value::cell_value`]
/// reads under `facts`. `None` with no figure or none met.
#[must_use]
pub fn cell_tier(
    core: &SimRace,
    cell: &Cell,
    difficulty: Difficulty,
    facts: &Facts<'_>,
) -> Option<Medal> {
    let value = value::cell_value(core, &cell.mode, facts)?;
    cell.evaluate_medal_for_difficulty(value, difficulty, facts.counting)
}

/// A campaign cell's row beside a run's record.
#[derive(Debug, Clone, Copy)]
pub struct Row<'a> {
    pub title: &'a str,
    pub cell: &'a str,
}

/// Writes a run: `row`'s medal and rung, where the race was a cell's and keeps one, then its
/// record run, whose medal and difficulty are `observed`'s.
pub fn file_run(
    store: &mut Store,
    key: Key,
    observed: Observation,
    counted: &mut Counted,
    row: Option<Row<'_>>,
) {
    if let Some(row) = row {
        store.record_campaign(
            row.title,
            row.cell,
            observed.campaign_medal,
            observed.campaign_difficulty,
        );
    }
    store.record_run(key, observed, counted);
}

impl SimRace {
    /// [`SimRace::observation`] with what a cell adds: the medal and the rung.
    #[must_use]
    pub fn cell_observation(&self, run: &CellRun<'_>) -> Observation {
        let observed = self.observation();
        let tier = cell_tier(
            self,
            run.cell,
            run.difficulty,
            &Facts {
                counting: run.counting,
                mod_targets: false,
                finished: observed.finished,
                best_lap_ticks: self.player_standing().best_lap_ticks,
                tournament_rank: run.tournament_rank,
            },
        );
        Observation {
            campaign_medal: tier.map(oag_records::to_records_medal),
            campaign_difficulty: Some(oag_records::to_record_difficulty(run.difficulty)),
            ..observed
        }
    }
}

#[cfg(test)]
mod tests;
