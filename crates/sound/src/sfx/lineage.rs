//! An add-on campaign's own lap lines ([`oag_title::lineage::LineageLines`]).

use oag_assets::source::Archives;
use oag_gameplay::cue::{Cue, RaceVoice};

use super::Banks;
use super::banks::Reading;

impl Banks {
    /// Replaces the perfect-lap, new-record and final-lap lines with `lines`, out of the banks of
    /// a `zone` or `eliminator` race. A line the bank does not give is silent, never the title's
    /// own. Never fails.
    pub fn load_lineage_lines(
        &mut self,
        archives: &mut Archives,
        lines: &oag_title::lineage::LineageLines,
        zone: bool,
        eliminator: bool,
    ) {
        let final_lap = Cue::RaceVoice(RaceVoice::FinalLap);
        for cue in [Cue::PerfectLap, Cue::NewLapRecord, final_lap] {
            self.sounds.remove(&cue);
            self.timelines.remove(&cue);
            self.programs.remove(&cue);
        }
        self.report.push(
            "sfx: an add-on campaign race: HD's lap lines replace the RACE_ ones above".to_string(),
        );
        let speech = match (zone, eliminator) {
            (true, _) => lines.zone,
            (_, true) => lines.eliminator,
            _ => lines.speech,
        };
        // Every one of these banks names its cues by hash, two of them under a block version
        // that does not say so.
        let reading = Reading {
            hashed: true,
            table_hashed: true,
            ..Reading::plain(lines.tick, self.levels)
        };
        self.load_named_reading(
            archives,
            speech,
            reading,
            &[
                (Cue::PerfectLap, lines.perfect_lap),
                (Cue::NewLapRecord, lines.new_lap_record),
            ],
        );
        self.load_named_reading(
            archives,
            lines.final_lap_bank,
            reading,
            &[(final_lap, lines.final_lap)],
        );
    }
}
