//! A network Tournament: what every leg carries to the clients ([`Series`], in
//! [`RaceParams::series`](crate::wire::RaceParams::series)) and what the server keeps between
//! legs ([`Tournament`]).
//!
//! Each leg is an ordinary race launched on its own, so a leg's start check, reseat and time
//! limit are a single race's. The server owns the legs, the running totals and the grid; the
//! points law and the grid order are [`oag_raceplay::tournament::Progress`]'s, the ones the
//! offline campaign runs. The original's network Tournament is unread, so what is **chosen, not
//! measured**: every craft, people included, grids a later leg by total points
//! ([`GridRule::Standings`]); every leg fields the first leg's teams; and a person who has left
//! keeps the points earned, scores nothing more, and our AI flies their craft.
//! (`docs/networking/tournament.md`.)

use oag_bytes::{Le, Reader};
use oag_gameplay::MAX_SHIPS;
use oag_race::tournament::points_for_place;
use oag_raceplay::scoreboard::{Board as ScoreBoard, Row};
use oag_raceplay::tournament::{GridRule, Progress};

use crate::wire::board::Board;
use crate::wire::{Malformed, ReaderExt, put_string};

/// The fewest legs a network Tournament has. Chosen.
pub const MIN_LEGS: usize = 2;
/// The most, so that a room's settings stay a screen of rows. Chosen; the original's offline
/// picker has twelve slots.
pub const MAX_LEGS: usize = 8;

/// The mode a network race's wire name spells: every mode [`oag_race::Mode::from_name`] takes,
/// and Tournament, which only a network room offers ([`oag_title::Title::network_tournament`]).
#[must_use]
pub fn mode(name: &str) -> Option<oag_race::Mode> {
    oag_race::Mode::from_recorded_name(name)
}

/// What one leg of a Tournament carries to every peer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Series {
    /// Every leg's circuit, in order, as `--track` spells it.
    pub legs: Vec<String>,
    /// The leg this race is, from 0.
    pub leg: u8,
    /// The seed every leg draws its field from, so each team keeps its slot and its points.
    pub roster_seed: u64,
    /// Each grid slot's points before this leg.
    pub totals: [u16; MAX_SHIPS],
    /// This leg's grid, front first, by slot; empty on the first leg.
    pub grid: Vec<u8>,
    /// The seats whose person left before this leg, one bit a seat: our AI flies them.
    pub absent: u8,
}

impl Series {
    /// Whether no leg follows this one.
    #[must_use]
    pub fn is_last_leg(&self) -> bool {
        usize::from(self.leg) + 1 >= self.legs.len()
    }

    /// Writes each row's points for this leg and total after it. `vacant` is the seats whose
    /// person is not in this leg.
    pub fn score(&self, board: &mut Board, vacant: u8) {
        let vacant = vacant | self.absent;
        for row in &mut board.rows {
            let slot = usize::from(row.slot);
            let in_race =
                !seat_is(vacant, slot) && (row.name.is_empty() || row.finish_ticks.is_some());
            let leg = u8::try_from(points_for_place(row.place, in_race)).unwrap_or(u8::MAX);
            row.leg_points = leg;
            row.total_points = self.totals.get(slot).copied().unwrap_or(0) + u16::from(leg);
        }
    }

    pub(crate) fn put(&self, out: &mut Vec<u8>) {
        out.push(u8::try_from(self.legs.len().min(MAX_LEGS)).unwrap_or(0));
        for leg in self.legs.iter().take(MAX_LEGS) {
            put_string(out, leg);
        }
        out.push(self.leg);
        out.extend_from_slice(&self.roster_seed.to_le_bytes());
        for total in self.totals {
            out.extend_from_slice(&total.to_le_bytes());
        }
        out.push(u8::try_from(self.grid.len().min(MAX_SHIPS)).unwrap_or(0));
        out.extend_from_slice(&self.grid[..self.grid.len().min(MAX_SHIPS)]);
        out.push(self.absent);
    }

    pub(crate) fn take(r: &mut Reader<'_, Le>) -> Result<Self, Malformed> {
        let count = usize::from(r.u8()?);
        if count > MAX_LEGS {
            return Err(Malformed("more legs than a tournament has"));
        }
        let legs = (0..count)
            .map(|_| r.string())
            .collect::<Result<Vec<_>, _>>()?;
        let leg = r.u8()?;
        if usize::from(leg) >= legs.len() {
            return Err(Malformed("a leg outside its tournament"));
        }
        let roster_seed = r.u64()?;
        let mut totals = [0; MAX_SHIPS];
        for total in &mut totals {
            *total = r.u16()?;
        }
        let grid = usize::from(r.u8()?);
        if grid > MAX_SHIPS {
            return Err(Malformed("a grid longer than the field"));
        }
        Ok(Self {
            legs,
            leg,
            roster_seed,
            totals,
            grid: r.take(grid)?.to_vec(),
            absent: r.u8()?,
        })
    }
}

/// Whether bit `slot` of the seat mask `mask` is set.
#[must_use]
pub fn seat_is(mask: u8, slot: usize) -> bool {
    slot < 8 && mask >> slot & 1 == 1
}

/// The server's side of a Tournament: the leg to race next and the totals so far.
#[derive(Debug, Clone, PartialEq)]
pub struct Tournament {
    progress: Progress,
    series: Series,
}

impl Tournament {
    /// A Tournament over `legs`, drawing every leg's field from `roster_seed`.
    #[must_use]
    pub fn new(legs: Vec<String>, roster_seed: u64) -> Self {
        let progress = Progress::new(legs.clone()).with_rule(GridRule::Standings);
        Self {
            progress,
            series: Series {
                legs,
                roster_seed,
                ..Series::default()
            },
        }
    }

    /// What the next race carries, with `absent` the seats whose person has left.
    #[must_use]
    pub fn series(&self, absent: u8) -> Series {
        Series {
            absent,
            ..self.series.clone()
        }
    }

    /// The circuit the next race runs.
    #[must_use]
    pub fn track(&self) -> &str {
        self.progress.current_track().unwrap_or_default()
    }

    /// The next leg's number from 1, and the count.
    #[must_use]
    pub fn leg_of(&self) -> (u32, u32) {
        (self.progress.leg_number(), self.progress.leg_count())
    }

    /// Each slot's points so far.
    #[must_use]
    pub fn totals(&self) -> [u16; MAX_SHIPS] {
        self.series.totals
    }

    /// The first leg's seed, once the service has drawn it.
    pub fn set_roster_seed(&mut self, seed: u64) {
        self.series.roster_seed = seed;
    }

    /// Folds the board of the leg just raced, already scored by [`Series::score`], and moves to
    /// the next. `false` when the tournament has no leg left.
    pub fn record(&mut self, board: &Board) -> bool {
        let rows = board
            .rows
            .iter()
            .map(|row| {
                // A place that earns points and was given none is a craft out of the race: the
                // points law reads the same off a person who did not finish.
                let out = row.leg_points == 0 && points_for_place(row.place, true) > 0;
                Row {
                    place: row.place,
                    slot: row.slot,
                    laps_completed: u32::from(row.laps),
                    finish_tick: row.finish_ticks.filter(|_| !out).map(u64::from),
                    best_lap_ticks: row.best_lap_ticks,
                    player: out,
                    name: None,
                    zone: None,
                    points: None,
                }
            })
            .collect();
        self.progress.record_leg(&ScoreBoard {
            rows,
            laps_target: None,
            tick: 0,
        });
        self.series.totals = std::array::from_fn(|slot| {
            u16::try_from(self.progress.points(slot)).unwrap_or(u16::MAX)
        });
        if !self.progress.advance() {
            return false;
        }
        self.series.leg += 1;
        self.series.grid = self.progress.grid_order().to_vec();
        true
    }
}

#[cfg(test)]
mod tests;
