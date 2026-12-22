//! Ending a run that has no lap total at the player's request
//! (`docs/gameplay/race-modes.md`, "Speed lap").

#[cfg(feature = "view")]
use crate::Race;
use crate::SimRace;

impl SimRace {
    /// Ends the run where it stands, for every craft a person flies: their race is over, their
    /// standing takes the finish (so no later crossing sets a lap, and the driver takes the
    /// craft as it does after a crossing) and the board is taken. Returns whether anything
    /// ended: only a speed lap does ([`oag_race::RaceState::end_session`]).
    pub fn end_session(&mut self) -> bool {
        let world = &mut self.sim.world;
        let tick = world.tick;
        let mut ended = false;
        for slot in 0..oag_gameplay::MAX_PLAYERS {
            if world.person_flown(slot) && world.race[slot].end_session() {
                world.ships[slot].standing.finish_tick = Some(tick);
                ended = true;
            }
        }
        if ended {
            self.capture_results();
        }
        ended
    }
}

#[cfg(feature = "view")]
impl Race {
    /// [`SimRace::end_session`] at the end of the next tick, so the run finishes inside a tick
    /// like any other: the announcer's line is raised and the frame loop that ran the tick
    /// takes the result.
    pub fn ask_end_session(&mut self) {
        self.view.end_session_asked = true;
    }
}
