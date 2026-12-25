//! What a headless capture reads off a finished race for the scoreboard.

use super::*;

/// What the finished race records, for the scoreboard's personal-best lines.
///
/// Not [`oag_raceplay::SimRace::observation`]: a capture reads slot 0 and applies no forfeit
/// or scored-board rule. No campaign cell is selected for a headless capture.
#[must_use]
pub fn observation(race: &Race) -> oag_records::Observation {
    let standing = &race.core.sim.world.ships[0].standing;
    oag_records::Observation {
        finished: race.core.sim.finished(),
        place: Some(race.core.player_place()),
        laps_completed: oag_records::laps_completed(
            standing.lap,
            race.core.sim.finished(),
            race.core.sim.world.laps_target(),
        ),
        tick: oag_race::race_clock_ticks(standing.finish_tick.unwrap_or(race.core.sim.world.tick)),
        best_lap_ticks: standing.best_lap_ticks,
        campaign_medal: None,
        campaign_difficulty: None,
        zone: race.core.zone_run(),
    }
}
