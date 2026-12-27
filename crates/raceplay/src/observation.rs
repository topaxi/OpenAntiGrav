//! What a race leaves for the records file, read off the simulation from outside the tick:
//! the desktop and a console port file a run the same way.
//!
//! A campaign's medal and difficulty come from the cell the run was launched from
//! ([`SimRace::cell_observation`]); the place a title gives a wreck
//! ([`SimRace::wrecked_place`]) is the caller's.

use oag_records::{Counted, Key, Observation, Store, ZoneRun};

use crate::SimRace;
use crate::campaign::filing::{self, CellRun, Row};

impl SimRace {
    /// The player's run as it stands: at the finish, or at whatever tick the player leaves it.
    ///
    /// A destroyed craft's race is over but has no finish, no time and no lap to keep
    /// ([`Self::result_forfeited`]). A scored race (an HD Eliminator) is placed on its
    /// points, the board's own order, which the results table, the headline, the voice and the
    /// record all read.
    #[must_use]
    pub fn observation(&self) -> Observation {
        let standing = self.player_standing();
        let forfeited = self.result_forfeited();
        let finished = self.sim.finished() && !forfeited;
        let place = self
            .results()
            .filter(|board| board.scored())
            .and_then(|board| board.row_of(self.player_slot()))
            .map_or_else(|| self.player_place(), |row| row.place);
        Observation {
            finished,
            place: Some(place),
            laps_completed: oag_records::laps_completed(
                standing.lap,
                finished,
                self.sim.world.laps_target(),
            ),
            // The racing clock, so a finish time - and the medal and record it feeds -
            // excludes the start-line countdown.
            tick: oag_race::race_clock_ticks(standing.finish_tick.unwrap_or(self.sim.world.tick)),
            best_lap_ticks: standing.best_lap_ticks.filter(|_| !forfeited),
            campaign_medal: None,
            campaign_difficulty: None,
            zone: self.zone_run(),
        }
    }

    /// Files the run as it stands under `key`, the way a port does at the finish and at a
    /// leave: a finished Zone or Detonator run has its score judged first, the only way a
    /// Detonator's reaches the row. `counted` is this run's share of the lifetime figures;
    /// `cell` is the campaign cell it was launched from.
    pub fn file_record(
        &self,
        store: &mut Store,
        key: Key,
        counted: &mut Counted,
        cell: Option<&CellRun<'_>>,
    ) {
        let observed = match cell {
            Some(run) => self.cell_observation(run),
            None => self.observation(),
        };
        if self.sim.finished() {
            let score = self
                .sim
                .detonator_score()
                .map(|score| u32::try_from(score).unwrap_or(0))
                .or_else(|| observed.zone.map(|zone| zone.score));
            if let Some(score) = score {
                store.judge_score(&key, score, true);
            }
        }
        // A wreck out of the race and a Free Play event keep no medal row.
        let row = cell
            .filter(|run| {
                !self.result_forfeited() && !oag_tables::pure_campaign::is_free_play(&run.cell.name)
            })
            .map(|run| Row {
                title: run.title,
                cell: &run.cell.name,
            });
        filing::file_run(store, key, observed, counted, row);
    }

    /// The player's Zone run so far, `None` in every other mode.
    #[must_use]
    pub fn zone_run(&self) -> Option<ZoneRun> {
        if self.sim.world.mode() != oag_race::Mode::Zone {
            return None;
        }
        let state = &self.sim.world.race[self.player_slot()];
        Some(ZoneRun {
            zones: u32::from(state.zone),
            perfect_zones: self.run_stats().perfect_zones,
            score: u32::try_from(state.score).unwrap_or(0),
        })
    }
}

#[cfg(test)]
mod tests {
    use oag_physics::CraftState;

    use crate::tests::race_with_a_grid;

    /// The values the records file keeps of a finished run, and of one a wreck ended: fails if
    /// the countdown stays on the clock or a forfeited run still files its lap.
    #[test]
    fn a_finished_run_is_observed_on_the_race_clock_and_a_forfeited_one_keeps_no_lap() {
        let mut race = race_with_a_grid();
        let laps = race.core.sim.world.laps_target().expect("a lap race");
        let standing = &mut race.core.sim.world.ships[0].standing;
        standing.lap = laps + 1;
        standing.finish_tick = Some(5_000);
        standing.best_lap_ticks = Some(1_500);
        race.core.sim.world.primary_race_mut().finished = true;

        let observed = race.core.observation();
        assert!(observed.finished);
        assert_eq!(observed.tick, 5_000 - oag_race::COUNTDOWN_TICKS);
        assert_eq!(observed.laps_completed, laps);
        assert_eq!(observed.best_lap_ticks, Some(1_500));
        assert_eq!(observed.zone, None);

        race.core.sim.world.ships[0].standing.finish_tick = None;
        race.core.sim.world.ships[0].physics.craft_state = CraftState::Destroyed;
        let observed = race.core.observation();
        assert!(!observed.finished);
        assert_eq!(observed.best_lap_ticks, None);
    }

    /// A run left early files its best lap and no total; finished, the same run adds the total.
    #[test]
    fn a_filed_run_keeps_the_lap_at_a_leave_and_the_total_at_the_finish() {
        let mut race = race_with_a_grid();
        let laps = race.core.sim.world.laps_target().expect("a lap race");
        let key = oag_records::Key::new("pulse", Some("t.vex"), "single_race", "venom");
        race.core.sim.world.ships[0].standing.best_lap_ticks = Some(1_500);
        let mut store = oag_records::Store::default();
        let mut counted = oag_records::Counted::default();
        race.core
            .file_record(&mut store, key.clone(), &mut counted, None);
        let row = store.get(&key).expect("filed");
        assert_eq!(
            (row.best_lap_ticks, row.best_total_ticks),
            (Some(1_500), None)
        );

        let standing = &mut race.core.sim.world.ships[0].standing;
        standing.lap = laps + 1;
        standing.finish_tick = Some(5_000);
        race.core.sim.world.primary_race_mut().finished = true;
        race.core
            .file_record(&mut store, key.clone(), &mut counted, None);
        let row = store.get(&key).expect("filed");
        assert_eq!(
            row.best_total_ticks,
            Some(5_000 - oag_race::COUNTDOWN_TICKS)
        );
    }
}
