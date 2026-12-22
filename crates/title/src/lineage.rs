//! The announcer's lap lines an add-on campaign plays in place of the title's own
//! (`docs/ghidra/functions/vita-2048-eu-v104/race-voices.md`, "HD-lineage races").

use crate::SequenceTick;

/// Where an HD-lineage race reads its perfect-lap, new-record and final-lap lines. The perfect
/// and record lines come from the bank the race's mode opened, the final lap from a bank that is
/// loaded for every race. Every bank resolves its cue names by hash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineageLines {
    /// The speech bank of every mode but the two below.
    pub speech: &'static str,
    /// The speech bank of a Zone race.
    pub zone: &'static str,
    /// The speech bank of an Eliminator.
    pub eliminator: &'static str,
    /// The bank holding the final-lap line.
    pub final_lap_bank: &'static str,
    /// Cue name of the perfect-lap line.
    pub perfect_lap: &'static str,
    /// Cue name of the new-lap-record line.
    pub new_lap_record: &'static str,
    /// Cue name of the final-lap line.
    pub final_lap: &'static str,
    /// The rate the banks' sequences tick at.
    pub tick: SequenceTick,
}
