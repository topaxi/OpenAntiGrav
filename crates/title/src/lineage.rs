//! What an add-on campaign's races play in place of the title's own sounds
//! (`docs/ghidra/functions/vita-2048-eu-v104/hd-lineage-sounds.md`).

use crate::lap_hud::RaceVoices;
use crate::{CountdownVoice, SoundBanks, ZoneAnnouncer};

/// The sounds of an HD-lineage race. Every bank resolves its cue names by hash.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineageSounds {
    /// The banks and cue tables of every mode, in place of [`crate::Race::sounds`].
    pub banks: &'static SoundBanks,
    /// The weapons bank of a Detonator race, in place of the table's.
    pub detonator_weapons: &'static str,
    /// The weapons bank of a Zone Battle race, in place of the table's.
    pub zone_battle_weapons: &'static str,
    /// The start voice and the speech banks of the Zone, Eliminator and other modes.
    pub countdown: &'static CountdownVoice,
    /// The speech bank of a Detonator race.
    pub detonator_speech: &'static str,
    /// The speech bank of a Zone Battle race.
    pub zone_battle_speech: &'static str,
    /// The Zone milestone ladder.
    pub ladder: &'static ZoneAnnouncer,
    /// The bank of the final-lap and race-complete lines, loaded for every race.
    pub results_bank: &'static str,
    /// Cue name of the perfect-lap line.
    pub perfect_lap: &'static str,
    /// Cue name of the new-lap-record line.
    pub new_lap_record: &'static str,
    /// Cue name of the final-lap line.
    pub final_lap: &'static str,
    /// Cue name of the line that ends a race against a field.
    pub complete: &'static str,
    /// Cue name of the line that ends every other mode's race.
    pub session_complete: &'static str,
    /// The speech manager the lineage's lines are posted through: the ticks a waiting line of
    /// priority 0 and of priority 1 lives for, as [`crate::StreamedSpeech::queue_ticks`].
    pub queue_ticks: [u16; 2],
    /// Cue name of the line that also ends a tournament's last round.
    pub tournament_complete: &'static str,
    /// The medal lines of the results, gold, silver and bronze.
    pub medals: [&'static str; 3],
    /// The speed-class lines of the Zone bank, by the zone number that posts each.
    pub class_lines: &'static [(u16, &'static str)],
    /// The speed-class step in place of the title's own: its tone, and no line of its own.
    pub class_tone: &'static crate::ZoneClassAnnouncer,
    /// Which event classes post which lap and race line, in place of the title's own.
    pub voices: RaceVoices,
}

/// Every value is a `const` of a title package: no float in it is a NaN.
impl Eq for LineageSounds {}
