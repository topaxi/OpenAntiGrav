//! What a race leaves for the records file, read off the simulation from outside the tick:
//! the desktop and a console port file a run the same way.
//!
//! A campaign's medal and difficulty are the caller's to add, as is the place a title gives a
//! wreck ([`SimRace::wrecked_place`]): each needs the campaign event the run was launched on.

use oag_records::{Observation, ZoneRun};

use crate::SimRace;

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
}
