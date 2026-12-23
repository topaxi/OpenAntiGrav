//! A race recorded for the REPLAYS page: armed when the session hands the race over, written to
//! `<data dir>/oag/replays/auto/` when the stage is dropped (ADR-0087, decision 1).
//!
//! **Armed only by the session's hand-over**, never by [`super::RaceStage`]'s own build: a race a
//! test, a trace, a capture or a server builds records nothing unless it asks, so every golden
//! and trace runs the code it ran before.
//!
//! **Written when the stage is dropped**, which every way out of a race goes through: the finish,
//! quitting to the menus, restarting, leaving the game. The recording stops at the finish line
//! (the ticks after it run through `Race::tick_finished`, which records none), so a race left on
//! its results table writes the same file as one left a second after the line. A stage dropped
//! off the frame thread writes there.

use std::path::PathBuf;

use log::debug;
use oag_replay::header::Finish;

use super::RaceStage;

/// A race shorter than this many ticks (five seconds) is not worth a file: a restart pressed on
/// the grid. Chosen, not measured.
pub(crate) const MIN_TICKS: u64 = 300;

/// The file a race's recording was written to, and where its player left watching it.
#[derive(Debug, Clone)]
pub(crate) struct Recorded {
    pub(crate) path: PathBuf,
    /// The recording itself, so watching it again reads no file.
    pub(crate) replay: std::sync::Arc<oag_replay::Replay>,
    /// The tick the end menu's row plays on from: `None` before a watch, and after one left at
    /// its first or last tick.
    pub(crate) left_at: Option<u64>,
}

impl RaceStage {
    /// Records this race for the REPLAYS page, from its first tick. Called once the session has
    /// finished writing to the race (seats, windows, AI), so the tick-zero hash the recording
    /// opens with is the one a rebuild from the header must reproduce.
    ///
    /// A race that already records for a ghost starts afresh: the same header, seats now right.
    pub(crate) fn arm_auto_replay(&mut self) {
        self.race.start_recording(self.replay_header.clone());
        self.auto_replay = self.race.recording();
        self.recording_clock = Default::default();
        debug!(
            "replays: recording this race for the REPLAYS page: {}",
            self.auto_replay
        );
    }

    /// Notes how far the recording has got, for its start and end time. Once a frame.
    pub(crate) fn observe_recording(&mut self) {
        if self.auto_replay
            && let Some(ticks) = self.race.recorded_ticks()
        {
            self.recording_clock.observe(
                crate::replays::clock::now_ms(),
                ticks,
                self.replay_header.tick_rate,
            );
        }
    }

    /// Adds who flies the opponents to the header a recording of this race is filed under: the
    /// original driver's request, a campaign cell's skill scale
    /// ([`oag_raceplay::Launch::campaign_skill`]) and the rung it raced at
    /// ([`oag_raceplay::Launch::skill_level`]), all written to the race before it is armed.
    pub(crate) fn note_ai(
        &mut self,
        original: Option<oag_raceplay::OriginalAi>,
        skill_level: Option<u8>,
    ) {
        self.replay_header
            .options
            .extend(oag_raceplay::Launch::ai_table(
                original,
                self.run.campaign_ai_skill_scale,
                skill_level,
            ));
    }

    /// The file this race leaves behind, if it is armed and long enough to be worth one.
    fn finished_recording(&mut self) -> Option<oag_replay::Replay> {
        if !self.auto_replay {
            return None;
        }
        // Ticks run since the last frame's look, when the stage is left the same frame.
        self.observe_recording();
        let mut replay = self.race.recorded()?;
        let ticks = replay.ticks();
        if ticks < MIN_TICKS {
            debug!("replays: not kept, the race ran {ticks} ticks");
            return None;
        }
        replay.header.ticks = ticks;
        self.recording_clock.stamp(&mut replay.header);
        replay.header.finish = self
            .race
            .core
            .results()
            // A recording cut short of the race claims no finish.
            .filter(|_| !self.race.recording_cut())
            .and_then(|board| race_board_player(board, self.race.core.player_slot()))
            .map(|(place, finish_ticks)| Finish {
                place,
                ticks: finish_ticks,
            });
        Some(replay)
    }

    /// Writes this race's recording into the ring on a thread, once. Returns where it goes, which
    /// the stage also keeps ([`Self::recorded`]) with the recording itself.
    pub(crate) fn write_auto_replay(&mut self) -> Option<PathBuf> {
        let replay = std::sync::Arc::new(self.finished_recording()?);
        self.auto_replay = false;
        let root = crate::replays::dir()?;
        let unix = crate::replays::clock::now_ms() / 1_000;
        let path = crate::replays::keep_in_background(
            root,
            &self.result_key.title,
            unix,
            std::sync::Arc::clone(&replay),
        );
        self.recorded = Some(Recorded {
            path: path.clone(),
            replay,
            left_at: None,
        });
        Some(path)
    }
}

/// The place and finishing time of the craft in `slot` on a results board.
fn race_board_player(board: &oag_raceplay::scoreboard::Board, slot: usize) -> Option<(u8, u32)> {
    let row = board.row_of(slot)?;
    let ticks = u32::try_from(row.finish_tick?).ok()?;
    Some((row.place, ticks))
}

#[cfg(test)]
mod tests {
    use oag_raceplay::scoreboard::{Board, Row};

    /// A joiner's replay is filed under their own place, not the best-placed person's.
    #[test]
    fn a_replay_is_filed_under_this_machines_row() {
        let row = |place, slot| Row {
            place,
            slot,
            laps_completed: 3,
            finish_tick: Some(u64::from(place) * 1000),
            best_lap_ticks: None,
            player: true,
            name: None,
            zone: None,
            points: None,
        };
        let board = Board {
            rows: vec![row(1, 0), row(2, 1)],
            laps_target: Some(3),
            tick: 2000,
        };
        assert_eq!(super::race_board_player(&board, 1), Some((2, 2000)));
    }
}
