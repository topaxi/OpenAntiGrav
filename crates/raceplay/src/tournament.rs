//! Carries a Tournament cell's own leg list and running standings across a
//! leg boundary - a genuinely new shape, not an extension of an existing
//! field: every other mode resets fresh per race because every one of them
//! ends there, and Tournament is the first that does not. The law it carries
//! is `docs/ghidra/functions/psp-pulse-usa/tournament.md`'s.
//!
//! The points law itself is [`oag_race::tournament`]'s; this module is only
//! the game-layer bookkeeping that owns it across the several separate
//! [`crate::Race`] instances one tournament's legs actually are - see
//! `docs/gameplay/race-modes.md#tournament`.

use oag_gameplay::MAX_SHIPS;

use crate::Options;
use crate::scoreboard::Board;

#[cfg(feature = "endrace-pages")]
mod pages;
#[cfg(feature = "endrace-pages")]
pub use pages::tournament_results;

/// Which order a later leg's grid takes, front to back.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GridRule {
    /// The original's: the opposing craft by total points, the person last.
    #[default]
    Original,
    /// Every craft, the person's included, by total points.
    Standings,
    /// Every craft, the person's included, in the finishing order of the leg before.
    PreviousLeg,
}

/// One tournament's own progress: which leg is current, every leg's own
/// track (already resolved to an archive entry name, exactly as
/// `race::Options::track` wants it), and the running points standings.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    /// Archive entry names, one per leg, in the order
    /// `oag_tables::race_campaign::Cell::tournament_tracks` authors them (or
    /// `TournamentSelection_CommitSelection`'s own twelve-slot picker, for a
    /// Custom Race `Tournament C` launch, once one exists to read from).
    legs: Vec<String>,
    /// The 0-based leg currently racing, or just finished.
    current_leg: usize,
    standings: oag_race::tournament::Standings<{ MAX_SHIPS }>,
    rule: GridRule,
    /// The slots, front of the grid first, for the current leg: the opposing craft only under
    /// [`GridRule::Original`], every craft otherwise.
    grid: Vec<u8>,
    /// Each slot's place on the last leg recorded, `u8::MAX` for a slot it did not place.
    last_places: [u8; MAX_SHIPS],
}

impl Progress {
    /// A fresh tournament on its first leg, with nobody having scored yet.
    ///
    /// **Zeroing every craft's total here is chosen, not measured.**
    /// `tournament.md`'s own "what is not determined" section names exactly
    /// this gap: `DAT_08b34320`'s one write site (`FUN_08820d78`) was found
    /// but never decompiled, so whether the original truly zeroes a fresh
    /// tournament's own running total (rather than, say, carrying one over
    /// from an unrelated prior race) is still open. Starting empty is the
    /// only reading that does not require guessing at unread code.
    #[must_use]
    pub fn new(legs: Vec<String>) -> Self {
        Self {
            legs,
            current_leg: 0,
            standings: oag_race::tournament::Standings::new(),
            rule: GridRule::Original,
            grid: (1..MAX_SHIPS as u8).collect(),
            last_places: [u8::MAX; MAX_SHIPS],
        }
    }

    /// The same tournament, gridding its later legs by `rule`.
    ///
    /// Under [`GridRule::Standings`] two equal totals keep the order of the leg before, the
    /// person behind the opposing craft before the first (**chosen, not measured**).
    #[must_use]
    pub fn with_rule(mut self, rule: GridRule) -> Self {
        self.rule = rule;
        self.grid = (1..MAX_SHIPS as u8).collect();
        if rule != GridRule::Original {
            self.grid.push(0);
        }
        self
    }

    /// Whether [`Self::grid_order`] places the person's craft among the others.
    #[must_use]
    pub fn grid_places_people(&self) -> bool {
        self.rule != GridRule::Original
    }

    /// This leg's own 1-based index - `BigTopText`'s own `"%s %d/%d"` leg
    /// counter on every leg but the last (`EndRaceResults_OnEnter`'s
    /// `local_48[5] + 1`, `docs/ghidra/functions/psp-pulse-usa/tournament.md`).
    #[must_use]
    pub fn leg_number(&self) -> u32 {
        (self.current_leg + 1) as u32
    }

    /// The tournament's own leg count - the same counter's own denominator.
    #[must_use]
    pub fn leg_count(&self) -> u32 {
        self.legs.len() as u32
    }

    /// The track this leg races, or `None` on a malformed (empty) leg list -
    /// never observed, but `Session::launch_campaign_cell` checks before
    /// this is ever constructed rather than relying on this alone.
    #[must_use]
    pub fn current_track(&self) -> Option<&str> {
        self.legs.get(self.current_leg).map(String::as_str)
    }

    /// The track the leg after this one races, `None` on the last leg: what
    /// [`Self::advance`] would make current.
    #[must_use]
    pub fn next_track(&self) -> Option<&str> {
        self.legs.get(self.current_leg + 1).map(String::as_str)
    }

    /// Whether the leg currently racing is the last one - the exact guard
    /// `Tournament_AdvanceLeg` reads (`DAT_08b30fa4 < DAT_08b30fa0 - 1`) to
    /// decide whether `EndRace Menu` offers `ER_NEXT_RACE` at all.
    #[must_use]
    pub fn is_last_leg(&self) -> bool {
        self.current_leg + 1 >= self.legs.len()
    }

    /// Writes the current leg into the options of the race before it: its circuit, the field
    /// that race drew (`field`, so every leg races leg 1's opponents on the same slots and the
    /// standings stay with their teams) and the standings' own grid order
    /// (`docs/ghidra/functions/psp-pulse-usa/grid.md`, "A Tournament keeps its field").
    /// `false`, writing nothing, where the leg names no circuit.
    pub fn set_leg(&self, options: &mut Options, field: Option<u64>) -> bool {
        let Some(track) = self.current_track() else {
            return false;
        };
        options.track = Some(track.to_string());
        options.roster_seed = field.or(options.roster_seed);
        options.tournament_grid = self.grid_order().to_vec();
        options.tournament_grid_places_people = self.grid_places_people();
        true
    }

    /// The craft by slot, front of the grid first, for the current leg: slot order on the
    /// first, then by [`GridRule`]. Under [`GridRule::Original`] the person (slot 0) is not
    /// listed and starts last.
    ///
    /// The law is `docs/ghidra/functions/psp-pulse-usa/grid.md`, "A Tournament keeps its
    /// field": descending totals, two equal totals keeping the order of the leg before
    /// (`FUN_0882e228` swaps only on a strictly lower total). Every title takes Pulse's.
    #[must_use]
    pub fn grid_order(&self) -> &[u8] {
        &self.grid
    }

    /// Moves to the next leg and re-grids it off the standings so far. Does nothing and
    /// answers `false` on the last leg - the same guard [`Self::is_last_leg`] reports.
    pub fn advance(&mut self) -> bool {
        if self.is_last_leg() {
            return false;
        }
        self.current_leg += 1;
        let totals = self.standings.totals();
        let places = self.last_places;
        // Stable, over the previous leg's order.
        match self.rule {
            GridRule::PreviousLeg => self.grid.sort_by_key(|&slot| places[usize::from(slot)]),
            GridRule::Original | GridRule::Standings => self
                .grid
                .sort_by(|&a, &b| totals[usize::from(b)].cmp(&totals[usize::from(a)])),
        }
        true
    }

    /// Folds the leg that just finished into the running standings -
    /// **idempotent**, so a caller that lands here twice for the same leg
    /// (the finish transition can re-enter a tick) overwrites rather than
    /// double-counts. See [`oag_race::tournament::Standings::record_leg`].
    ///
    /// A row's own slot past [`MAX_SHIPS`] is silently dropped rather than
    /// panicking - never happens, `Board` is built off `World::ship_count`
    /// which cannot exceed it, but this stays defensive rather than
    /// asserting a fact this module has no way to check.
    pub fn record_leg(&mut self, board: &Board) {
        let mut places = [0u8; MAX_SHIPS];
        let mut in_race = [false; MAX_SHIPS];
        for row in &board.rows {
            let slot = usize::from(row.slot);
            if slot < MAX_SHIPS {
                places[slot] = row.place;
                in_race[slot] = row.in_the_race();
            }
        }
        self.standings
            .record_leg(self.current_leg, &places, &in_race);
        self.last_places = places.map(|place| if place == 0 { u8::MAX } else { place });
    }

    /// `slot`'s own points total so far, across every leg recorded.
    #[must_use]
    pub fn points(&self, slot: usize) -> u32 {
        self.standings.totals().get(slot).copied().unwrap_or(0)
    }

    /// [`Self::rank`] once the leg recorded is the last, what a campaign cell's medal is
    /// judged on; `None` before it.
    #[must_use]
    pub fn final_rank(&self, slot: usize) -> Option<u8> {
        self.is_last_leg().then(|| self.rank(slot))
    }

    /// `slot`'s own standings rank, 1-based - the value
    /// `Race_BuildEndRaceResult`'s Tournament block feeds `Cell_EvaluateMedal`
    /// through `Race_RecordResult`, meaningful only once every leg has run.
    #[must_use]
    pub fn rank(&self, slot: usize) -> u8 {
        self.standings.ranks().get(slot).copied().unwrap_or(u8::MAX)
    }
}

#[cfg(test)]
mod tests;
