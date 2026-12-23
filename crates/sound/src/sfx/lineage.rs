//! An add-on campaign's own sounds ([`oag_title::lineage::LineageSounds`]).

use oag_assets::source::Archives;
use oag_gameplay::cue::{Cue, RaceVoice};

use super::banks::Reading;
use super::{Banks, CueTables};

/// The mode facts that pick a lineage race's banks and lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineageMode {
    /// A race against a field.
    Race,
    Zone,
    Eliminator,
    Detonator,
    ZoneBattle,
    /// Time trial and speed lap.
    Trial,
}

impl LineageMode {
    /// The speech bank of a race in this mode, `speech` being the lineage's ordinary one.
    #[must_use]
    pub fn speech_bank(self, sounds: &oag_title::lineage::LineageSounds) -> &'static str {
        match self {
            Self::Zone => sounds.countdown.zone_bank,
            Self::Eliminator => sounds.countdown.eliminator_bank,
            Self::Detonator => sounds.detonator_speech,
            Self::ZoneBattle => sounds.zone_battle_speech,
            Self::Race | Self::Trial => sounds.banks.speech,
        }
    }
}

impl Banks {
    /// Loads the speech, results and ship-bank cues of a lineage race, whose weapon cues
    /// [`Self::load_hashed_cues`] has already taken. A cue the banks do not give is silent,
    /// never the title's own. Never fails.
    pub fn load_lineage_lines(
        &mut self,
        archives: &mut Archives,
        sounds: &oag_title::lineage::LineageSounds,
        mode: LineageMode,
    ) {
        self.lineage_voices = Some(sounds.voices);
        self.speech_queue = Some(sounds.queue_ticks);
        // Every one of these banks names its cues by hash, some of them under a block version
        // that does not say so.
        let reading = Reading {
            hashed: true,
            table_hashed: true,
            ..Reading::plain(sounds.countdown.tick, self.levels)
        };
        let speech = mode.speech_bank(sounds);
        let named = |cue: Cue| (cue, cue.name());
        self.load_named_reading(
            archives,
            speech,
            reading,
            &[
                (Cue::PerfectLap, sounds.perfect_lap),
                (Cue::NewLapRecord, sounds.new_lap_record),
                named(Cue::ShieldActive),
                named(Cue::Engaging),
                named(Cue::Disengaging),
                named(Cue::ContElim),
            ],
        );
        let complete = match mode {
            LineageMode::Race => sounds.complete,
            _ => sounds.session_complete,
        };
        let [gold, silver, bronze] = sounds.medals;
        self.load_named_reading(
            archives,
            sounds.results_bank,
            reading,
            &[
                (
                    Cue::RaceVoice(RaceVoice::TournamentComplete),
                    sounds.tournament_complete,
                ),
                (Cue::MedalGold, gold),
                (Cue::MedalSilver, silver),
                (Cue::MedalBronze, bronze),
                (Cue::RaceVoice(RaceVoice::FinalLap), sounds.final_lap),
                (Cue::RaceVoice(RaceVoice::Complete), complete),
            ],
        );
        let ship = match mode {
            LineageMode::Zone => sounds.banks.ship_zone,
            _ => sounds.banks.ship,
        };
        self.load_named_reading(archives, ship, reading, &[named(Cue::Magstrip)]);
        // The Detonator's threshold lines go to its own speech bank (`FUN_8117e9c2`).
        if mode == LineageMode::Detonator {
            self.load_named_reading(
                archives,
                speech,
                reading,
                &[named(Cue::EmpReady), named(Cue::EmpFull)],
            );
        }
        // The Zone family posts its speed pad out of the ship bank (`0x8127296a`).
        if mode == LineageMode::Zone {
            self.forget(Cue::SpeedupPad);
            let pad = (Cue::SpeedupPad, "ZONE_Pads");
            self.load_named_reading(archives, ship, reading, &[pad]);
        }
    }
}
