//! Session-level Tournament bookkeeping: folding a finished leg into its run's running
//! standings (`RunContext::tournament`), and continuing to the next one. The points law and the
//! leg list themselves are `oag_raceplay::tournament::Progress`'s; this module only drives it
//! against the rest of the session. A tournament ends with its run (ADR-0099).

use log::warn;

use crate::app::race_stage::RaceStage;
use crate::app::run_context::RunContext;
use crate::app::stage::Stage;
use oag_raceplay::tournament::Progress;

use super::Session;
use super::race_again::DrawnFor;

/// Folds the leg that just finished into its run's running standings, and - only once every
/// leg has run - carries the resulting standings rank into `stage.tournament_final_rank` for
/// `RaceStage::campaign_medal` to read.
///
/// A no-op outside a Tournament cell (the run has no `tournament`) and before the leg has a
/// board to read. Idempotent by construction: `Progress::record_leg` overwrites rather than
/// accumulates, so a caller that lands here twice for the same leg scores it once either way.
pub(crate) fn record_finished_leg(stage: &mut RaceStage) {
    let Some(board) = stage.race.core.results() else {
        return;
    };
    let Some(progress) = stage.run.tournament.as_mut() else {
        return;
    };
    progress.record_leg(board);
    // Slot 0 is always the player - see `oag_gameplay::World::race`'s own
    // "per slot, not per human" doc.
    stage.tournament_final_rank = progress.is_last_leg().then(|| progress.rank(0));
}

impl Session {
    /// Whether `EndRace Menu` should offer `ER_NEXT_RACE` in place of
    /// `RACE AGAIN` - a tournament with a leg still to race.
    #[must_use]
    pub(crate) fn tournament_has_next_leg(&self) -> bool {
        self.current_run()
            .and_then(|run| run.tournament.as_ref())
            .is_some_and(|progress| !progress.is_last_leg())
    }

    /// Starts reading the next leg's circuit while the finished leg's end screens are up, so
    /// NEXT RACE finds its bytes held (`oag_raceplay::Prefetch`, the one Track Select starts).
    /// The options are the run's own with the next leg's circuit: what `ER_NEXT_RACE` launches
    /// (`set_next_leg`) differs only by what a launch refreshes, which decides whether the
    /// prefetch is still for that race and never what a taken entry holds. Dropped when the
    /// player leaves the race, and by the load that takes it.
    pub(crate) fn start_next_leg_read_ahead(&mut self) {
        self.read_ahead = None;
        if super::load::read_ahead_is_off() {
            return;
        }
        let Stage::Race(stage) = self.stack.top() else {
            return;
        };
        let (Some(track), Some(mut options)) = (
            stage
                .run
                .tournament
                .as_ref()
                .and_then(Progress::next_track),
            stage.run.options.clone(),
        ) else {
            return;
        };
        options.track = Some(track.to_string());
        self.read_ahead = oag_raceplay::Prefetch::start(&options);
    }

    /// `ER_NEXT_RACE`: advances the finished leg's run to its next leg and
    /// relaunches - `Tournament_AdvanceLeg`'s own effect, reproduced through
    /// this project's existing relaunch machinery rather than a parallel
    /// path of its own.
    pub(crate) fn advance_tournament_leg(&mut self) {
        // The finished leg's run again, with its cell, rung and skill scale (ADR-0099).
        self.rerun_race_on_screen();
        let Some(run) = self.run.as_mut() else {
            return;
        };
        if !set_next_leg(run) {
            return;
        }
        self.finish_launch();
    }
}

/// Advances the finished leg's run to the next leg: its circuit, the field the finished leg
/// drew, so every leg races leg 1's opponents on the same slots and the standings stay with
/// their teams, and the standings' own grid order
/// (`docs/ghidra/functions/psp-pulse-usa/grid.md`, "A Tournament keeps its field").
/// `false`, with the reason logged, for a run with no leg to relaunch.
fn set_next_leg(run: &mut RunContext) -> bool {
    let field = run.drawn.as_ref().map(DrawnFor::roster_seed);
    let Some(progress) = run.tournament.as_mut() else {
        warn!("ER_NEXT_RACE pressed with no tournament in progress - ignoring");
        return false;
    };
    if !progress.advance() {
        warn!("ER_NEXT_RACE pressed on a tournament's own last leg - ignoring");
        return false;
    }
    let Some(track) = progress.current_track().map(str::to_string) else {
        warn!("the next leg names no track - cannot continue the tournament");
        return false;
    };
    let Some(options) = run.options.as_mut() else {
        return false;
    };
    options.track = Some(track);
    options.roster_seed = field.or(options.roster_seed);
    options.tournament_grid = progress.grid_order().to_vec();
    options.tournament_grid_places_people = progress.grid_places_people();
    true
}

#[cfg(test)]
mod tests {
    use oag_raceplay::scoreboard::{Board, Row};
    use oag_raceplay::tournament::{GridRule, Progress};

    use super::*;

    #[test]
    fn the_next_leg_races_the_field_the_finished_leg_drew_on_its_standings_grid() {
        let mut progress = Progress::new(vec!["first".to_string(), "next".to_string()]);
        // Slot 2 won the leg and slot 1 was second; the person was last.
        progress.record_leg(&Board {
            rows: [(0, 8), (1, 2), (2, 1)]
                .into_iter()
                .map(|(slot, place)| Row {
                    place,
                    slot,
                    laps_completed: 1,
                    finish_tick: Some(1000),
                    best_lap_ticks: None,
                    player: slot == 0,
                    name: None,
                    points: None,
                })
                .collect(),
            laps_target: Some(1),
            tick: 1000,
        });
        let mut run = RunContext {
            options: Some(oag_raceplay::Options::default()),
            drawn: Some(DrawnFor::of_field(0x1234)),
            tournament: Some(progress),
            ..RunContext::default()
        };
        assert!(set_next_leg(&mut run));
        let options = run.options.expect("the run keeps its options");
        assert_eq!(options.track.as_deref(), Some("next"));
        assert_eq!(options.roster_seed, Some(0x1234));
        assert_eq!(options.tournament_grid, [2, 1, 3, 4, 5, 6, 7]);
        assert!(!options.tournament_grid_places_people);
    }

    fn leg(places: [u8; 8]) -> Board {
        Board {
            rows: (0..8_u8)
                .map(|slot| Row {
                    place: places[usize::from(slot)],
                    slot,
                    laps_completed: 1,
                    finish_tick: Some(1000),
                    best_lap_ticks: None,
                    player: slot == 0,
                    name: None,
                    points: None,
                })
                .collect(),
            laps_target: Some(1),
            tick: 1000,
        }
    }

    /// The grids legs 2 and 3 are launched with under each rule a tournament holds, over the
    /// same two boards: the person leads leg 2.
    #[test]
    fn each_rule_grids_legs_two_and_three_as_it_says() {
        for (rule, second, third, placed) in [
            (
                GridRule::Original,
                vec![1, 3, 2, 5, 4, 6, 7],
                vec![1, 2, 5, 3, 6, 4, 7],
                false,
            ),
            (
                GridRule::Standings,
                vec![1, 3, 2, 5, 4, 6, 0, 7],
                vec![1, 2, 5, 0, 3, 6, 4, 7],
                true,
            ),
            (
                GridRule::PreviousLeg,
                vec![1, 3, 2, 5, 4, 6, 0, 7],
                vec![0, 2, 5, 1, 7, 6, 3, 4],
                true,
            ),
        ] {
            let mut run = RunContext {
                options: Some(oag_raceplay::Options::default()),
                tournament: Some(
                    Progress::new(vec!["a".into(), "b".into(), "c".into()]).with_rule(rule),
                ),
                ..RunContext::default()
            };
            for (places, expected) in [
                ([7, 1, 3, 2, 5, 4, 6, 8], &second),
                ([1, 4, 2, 7, 8, 3, 6, 5], &third),
            ] {
                let progress = run.tournament.as_mut().expect("in progress");
                progress.record_leg(&leg(places));
                assert!(set_next_leg(&mut run));
                let options = run.options.as_ref().expect("options");
                assert_eq!(&options.tournament_grid, expected, "{rule:?}");
                assert_eq!(options.tournament_grid_places_people, placed, "{rule:?}");
            }
        }
    }
}
