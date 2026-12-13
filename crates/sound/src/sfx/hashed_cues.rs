//! A title's race cues read out of one `SBlk` version 5 bank under names of their own:
//! [`oag_title::HashedCues`], one row per cue of this port (2048's `Weapons_NGP.bnk`).
//!
//! A cue the table lists is loaded here and nowhere else ([`super::Banks::load`] leaves it
//! out); one it does not list stays silent. Nothing falls back to another bank.

use oag_assets::source::Archives;
use oag_title::HashedCue;

use super::{Banks, Cue, CueTables};

impl Banks {
    /// Loads every cue `table` plays, by the name it gives, and reports every cue it does not
    /// play and every row that names no cue of this port. Never fails.
    pub fn load_hashed_cues(
        &mut self,
        archives: &mut Archives,
        table: &oag_title::HashedCues,
        tick: oag_title::SequenceTick,
    ) {
        let mut named: Vec<(Cue, &str)> = Vec::new();
        for cue in Self::hashed_candidates() {
            match table.get(cue.name()) {
                Some(HashedCue::Plays(name)) => named.push((cue, name)),
                Some(HashedCue::Unplayed { why }) => self
                    .report
                    .push(format!("sfx: {} not played: {why}", cue.name())),
                None => {}
            }
        }
        for (row, _) in table.cues {
            if !Self::hashed_candidates().any(|cue| cue.name() == *row) {
                self.report.push(format!(
                    "sfx: {row} is a row of {} but no cue of this port",
                    table.bank
                ));
            }
        }
        // Only the Missile's cues are walked as lists; the others' lists are unchecked.
        let (walked, flat): (Vec<_>, Vec<_>) = named
            .into_iter()
            .partition(|(cue, _)| matches!(cue, Cue::Missile | Cue::MissileTravel | Cue::LockOn));
        self.load_named_as(archives, table.bank, table.list_tick, true, &walked);
        self.load_named_as(archives, table.bank, tick, true, &flat);
        // Held travel loops whose list keys several voices at once.
        if table.list_tick.vita_handlers() && self.timelines.contains_key(&Cue::MissileTravel) {
            self.layered_holds.insert(Cue::MissileTravel);
        }
    }

    /// Whether `table` lists `cue`, one way or the other.
    pub(super) fn hashed_covers(table: Option<&oag_title::HashedCues>, cue: Cue) -> bool {
        table.is_some_and(|table| table.get(cue.name()).is_some())
    }

    /// The cues a table may name: [`Cue::ALL`] and the two a title loads only where it names them.
    fn hashed_candidates() -> impl Iterator<Item = Cue> {
        Cue::ALL
            .into_iter()
            .chain([Cue::PadRefused, Cue::CannonHeavy])
    }
}
