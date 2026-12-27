//! The number a campaign cell's medal is judged on, read off the race. The judging itself is
//! `Cell::evaluate_medal_for_difficulty`'s, on the rung the cell was launched at.

use oag_tables::race_campaign::Mode;

use super::{DETONATOR_CELL_MODE, ZONE_BATTLE_CELL_MODE};
use crate::SimRace;

/// What [`cell_value`] needs beside the race.
#[derive(Debug, Clone, Copy)]
pub struct Facts<'a> {
    /// The title's [`oag_title::Campaign::counting_modes`].
    pub counting: &'a [&'a str],
    /// Whether the cell is a mod campaign's, with targets of its own.
    pub mod_targets: bool,
    /// Whether the race is over.
    pub finished: bool,
    /// The player's best lap so far, in ticks.
    pub best_lap_ticks: Option<u32>,
    /// The standings place on a Tournament's finished last leg, else `None`.
    pub tournament_rank: Option<u8>,
}

/// What the race has to show for a cell of `mode`, `None` where it has nothing yet or the craft
/// was destroyed out of the race. `Race`, `Head2Head` and `Time Trial` answer only at the finish;
/// `Speed Lap`, `Zone` and Pulse's `Elimination` answer at any tick, since they only grow.
#[must_use]
pub fn cell_value(core: &SimRace, mode: &Mode, facts: &Facts<'_>) -> Option<i64> {
    let finished = facts.finished;
    if core.result_forfeited() {
        return None;
    }
    match mode {
        Mode::Race | Mode::Head2Head if finished => Some(i64::from(core.player_place())),
        Mode::TimeTrial if finished => {
            let tick = core
                .player_standing()
                .finish_tick
                .unwrap_or(core.sim.world.tick);
            Some(ticks_to_centiseconds(oag_race::race_clock_ticks(tick)))
        }
        Mode::Race | Mode::Head2Head | Mode::TimeTrial => None,
        Mode::SpeedLap => facts
            .best_lap_ticks
            .map(|ticks| ticks_to_centiseconds(u64::from(ticks))),
        Mode::Zone => live_value(mode, core),
        // Kills on a title that flips Elimination, the place on the end-of-race board elsewhere
        // (HD, Omega): `elimination_value`.
        Mode::Elimination => elimination_value(
            facts.counting,
            facts.mod_targets,
            finished,
            core.eliminator_count(),
            core.eliminator_place(),
        ),
        Mode::Tournament => facts.tournament_rank.map(i64::from),
        // A Detonator cell's medal is the cannon's score (`detonator_value`).
        Mode::Other(name) if name == DETONATOR_CELL_MODE => {
            detonator_value(finished, core.sim.detonator_score())
        }
        // A Zone Battle cell's medal is the place on the standings, compared as an
        // Elimination cell's (`docs/ghidra/functions/ps3-hdfury-eu/cell-medal-award.md`, 70).
        Mode::Other(name) if name == ZONE_BATTLE_CELL_MODE => {
            finished.then(|| i64::from(core.player_place()))
        }
        Mode::CustomGrid | Mode::AiRace | Mode::Other(_) => None,
    }
}

/// 60 Hz ticks to centiseconds, the unit a campaign cell's own `Gold`/
/// `Silver`/`Bronze Target` is authored in for `Time Trial`/`Speed Lap`.
/// **Chosen, not measured**: nothing traces the original's own
/// tick-to-centisecond rounding rule, only that ticks run at the fixed 60 Hz
/// ADR-0007 mandates.
#[must_use]
pub fn ticks_to_centiseconds(ticks: u64) -> i64 {
    i64::try_from(ticks.saturating_mul(5) / 3).unwrap_or(i64::MAX)
}

/// The value `Cell_EvaluateMedal` is asked about for a Zone or Speed Lap race
/// right now: the zone reached, or the best lap so far in centiseconds. `None`
/// for any other mode, and for a Speed Lap with no lap yet.
#[must_use]
pub fn live_value(mode: &Mode, core: &SimRace) -> Option<i64> {
    match mode {
        Mode::Zone => Some(i64::from(core.sim.world.primary_race().zone)),
        Mode::SpeedLap => core
            .player_standing()
            .best_lap_ticks
            .map(|ticks| ticks_to_centiseconds(u64::from(ticks))),
        _ => None,
    }
}

/// The value an `Elimination` campaign cell's medal is evaluated on.
///
/// A title that flips Elimination (`counting` names it; Pulse) or a mod campaign's own targets
/// (`mod_targets`) read the player's count so far, which only grows: kills, or points on a
/// race under FURY's rules. Every other title (HD,
/// Omega) reads the player's place on the end-of-race board, and only once the target ended the
/// race (`finished`): the original records nothing for a quit Eliminator
/// (`docs/ghidra/functions/ps3-hdfury-eu/cell-medal-award.md`, "End of race").
#[must_use]
pub fn elimination_value(
    counting: &[&str],
    mod_targets: bool,
    finished: bool,
    count: u32,
    place: u8,
) -> Option<i64> {
    if mod_targets || counting.contains(&Mode::Elimination.as_str()) {
        Some(i64::from(count))
    } else {
        finished.then(|| i64::from(place))
    }
}

/// The value a `Detonator` campaign cell's medal is evaluated on: the Detonator score, once the
/// race is finished.
///
/// A counting mode (`>=` against the cell's targets): the original's HUD compares the cell's
/// `DetonatorGoldMedal`/`Silver`/`Bronze` against the score `rm+0x2df0`
/// (`docs/ghidra/functions/ps3-hdfury-eu/detonator-cannon.md`, "The score"). The end-of-race
/// builder records only for a finished craft unless the mode is 6, 10 or 13, which Detonator (14)
/// is not (`cell-medal-award.md`, "End of race"), so an unfinished race has no value, and a
/// craft destroyed in the race counts as finished here: the original's out-of-race ending calls
/// the builder with `force = 1`. `Profile_RecordCampaignResult`'s mode-14 case hands the compare
/// this score (`docs/ghidra/functions/ps3-hdfury-eu/detonator-endrace.md`, "What the record and
/// the medal use as their value", 82).
#[must_use]
pub fn detonator_value(finished: bool, score: Option<i32>) -> Option<i64> {
    if finished { score.map(i64::from) } else { None }
}

#[cfg(test)]
mod tests;
