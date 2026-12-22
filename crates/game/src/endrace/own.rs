//! This machine's own craft on a finished race, which the end screens and the loyalty
//! award read.
//!
//! In a network race the slot is the seat the server gave ([`SimRace::player_slot`]), so
//! everything a screen shows as "yours" comes off that slot, never off the first person's.
//!
//! [`SimRace::player_slot`]: oag_raceplay::SimRace::player_slot

use oag_ui_screens::endrace::LapSplit;

/// One craft's own numbers, copied off the race.
#[derive(Debug, Clone, Copy)]
pub struct OwnRun {
    /// The grid slot read.
    pub slot: usize,
    /// Its laps, splits and kills.
    pub standing: oag_race::Standing,
    /// Its mode state: the zone reached and the perfect laps.
    pub state: oag_race::RaceState,
    /// The results tallies the race keeps for this machine's craft.
    pub stats: oag_raceplay::RunStats,
}

impl OwnRun {
    #[must_use]
    pub fn of(race: &oag_raceplay::Race) -> Self {
        let slot = race.core.player_slot();
        let world = &race.core.sim.world;
        Self {
            slot,
            standing: world.ships[slot].standing,
            state: world.race[slot],
            stats: race.core.run_stats(),
        }
    }

    /// The zone reached.
    #[must_use]
    pub fn zones(&self) -> u32 {
        u32::from(self.state.zone)
    }

    /// Each completed lap's time and the speed pads entered on it.
    #[must_use]
    pub fn laps(&self) -> Vec<LapSplit> {
        (0..oag_race::MAX_RECORDED_LAPS)
            .filter_map(|index| {
                self.standing.lap_splits[index].map(|ticks| LapSplit {
                    lap: (index + 1) as u32,
                    ticks,
                    boosts: Some(self.stats.boosts_by_lap[index]),
                })
            })
            .collect()
    }
}
