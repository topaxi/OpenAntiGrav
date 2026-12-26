//! The table a finished race leaves behind: who came where, on which lap, at
//! what time, as plain data.
//!
//! The overlay that draws it over the frozen scene is `oag_game::scoreboard`;
//! this half is what a race builds once it ends and what a tournament adds up,
//! so it lives with [`crate::Race`]. See that module for why a row names a grid
//! slot and nothing else.

/// What an Eliminator craft ended on: the points the race is won on and the two counts the
/// results headline reads.
///
/// `points` is the truncated score (`oag_race::Standing::score`), the integer the HUD's rows and
/// the original's results table both print.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Points {
    /// Truncated points, [`oag_race::ScoreLaw`]'s.
    pub points: u32,
    /// Kills, `Standing::kills`.
    pub kills: u32,
    /// Destructions, `Standing::deaths`.
    pub deaths: u32,
}

impl Points {
    /// A craft's points off its standing (`Standing::whole_score`).
    #[must_use]
    pub fn of(standing: &oag_race::Standing) -> Self {
        Self {
            points: standing.whole_score(),
            kills: standing.kills,
            deaths: standing.deaths,
        }
    }
}

/// One craft, as the caller knows it before the board is ordered.
///
/// Taken rather than a `&World` so that [`build`] is a pure function of the
/// numbers and can be tested without a disc, a track or a physics step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Craft {
    /// Grid slot, zero-based.
    pub slot: u8,
    /// Whether a person flies this craft ([`oag_gameplay::World::person_flown`]):
    /// its row is a player's row. One in a one-person race, slot 0's.
    pub person: bool,
    /// Race position, 1-based, as `oag_race::places` ordered it.
    pub place: u8,
    /// The lap this craft was on, 1-based, exactly as `oag_race::Standing`
    /// means it.
    pub lap: u32,
    /// The tick it crossed the line for the last time, or `None` if it had not.
    pub finish_tick: Option<u64>,
    /// Its own quickest lap, in ticks, or `None` if it never completed one.
    pub best_lap_ticks: Option<u32>,
    /// Its Eliminator points, `Some` for every craft of a scored race and for none other.
    pub points: Option<Points>,
}

/// One line of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Race position, 1-based.
    pub place: u8,
    /// Grid slot, zero-based.
    pub slot: u8,
    /// Laps completed, which is one less than the lap being driven - and capped
    /// at the target for a craft that has finished, whose lap counter is one
    /// past it.
    pub laps_completed: u32,
    /// The tick it finished on, on the racing clock ([`oag_race::race_clock_ticks`]
    /// already applied, so it is the race time), or `None` for a craft still racing
    /// when the race ended.
    pub finish_tick: Option<u64>,
    /// Its own quickest lap, in ticks, or `None` if it never completed one.
    ///
    /// The craft's own clock (`oag_race::Standing::best_lap_ticks`) rather than
    /// the player's, which is what makes this a column rather than a footer.
    pub best_lap_ticks: Option<u32>,
    /// Whether this is a player's row: a person flew this craft. Every
    /// person-flown slot has one, so a two-person race marks two.
    pub player: bool,
    /// The name the person raced under (the lobby's, or seat 1's stored player name), `None`
    /// where the race knows none.
    pub name: Option<String>,
    /// A Zone Battle's zones for this craft, `None` off that mode.
    pub zone: Option<RowZone>,
    /// Its Eliminator points, `Some` on every row of a scored race's board.
    pub points: Option<Points>,
}

impl Row {
    /// Whether this craft finished the race.
    #[must_use]
    pub fn finished(&self) -> bool {
        self.finish_tick.is_some()
    }

    /// Whether this craft is still in the race when the board is taken, which
    /// is what a Tournament leg's points ask
    /// (`oag_race::tournament::points_for_place`).
    ///
    /// A leg ends on a person's finish, so an opponent that has not crossed yet
    /// is still in it and scores its running place. The one craft that ends a
    /// leg without finishing is a person's, wrecked: the original's destroyed
    /// guard (`Tournament_PointsForCraft`) zeroes it. An opponent wrecked at
    /// that exact tick is not zeroed (this engine respawns it, and the row
    /// carries no state): chosen, not measured.
    #[must_use]
    pub fn in_the_race(&self) -> bool {
        !self.player || self.finished()
    }
}

/// What a Zone Battle's table shows for a craft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowZone {
    /// The zone reached, in tenths.
    pub tenths: u32,
    /// The perfect zones.
    pub perfect: u32,
}

/// A finished race's results, ordered by place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Board {
    /// Every craft that was on the grid, first place first.
    pub rows: Vec<Row>,
    /// Laps the race ran to, or `None` for a mode that never ends on its own.
    pub laps_target: Option<u32>,
    /// The tick the race ended on - the player's own last crossing.
    pub tick: u64,
}

impl Board {
    /// The player's row, which is the one a caller usually wants: with several
    /// people in the race, the best-placed one's (rows are in place order).
    #[must_use]
    pub fn player(&self) -> Option<&Row> {
        self.rows.iter().find(|row| row.player)
    }

    /// The row of the craft in `slot`: how this machine's own is found where several people
    /// raced.
    #[must_use]
    pub fn row_of(&self, slot: usize) -> Option<&Row> {
        self.rows.iter().find(|row| usize::from(row.slot) == slot)
    }

    /// How many rows are a person's: one in a one-person race, one per seat in a
    /// split screen. More than one is what makes a row's owner worth naming.
    #[must_use]
    pub fn persons(&self) -> usize {
        self.rows.iter().filter(|row| row.player).count()
    }

    /// Whether this board ranks on points (a scored Eliminator) rather than on race position.
    #[must_use]
    pub fn scored(&self) -> bool {
        !self.rows.is_empty() && self.rows.iter().all(|row| row.points.is_some())
    }

    /// Whether there is a *place* to show at all.
    ///
    /// **The HUD's own rule, deliberately the same one.** A place is a position
    /// among opponents, and a time trial, a speed lap and a Zone run all grid
    /// the player alone: `oag_hud::Readout` omits its position widget on a
    /// field of one because `1 / 1` is arithmetic rather than a standing, and a
    /// results table that printed `POS 1` under it would contradict the screen
    /// the player was looking at a tick earlier.
    #[must_use]
    pub fn shows_place(&self) -> bool {
        self.rows.len() > 1
    }
}

/// Orders the field into a board.
///
/// The ordering is **not** redone here: `crafts` carries the place
/// `oag_race::places` already assigned, and this sorts on it, so the table and
/// the HUD's position readout cannot disagree. Two craft cannot share a place -
/// that function breaks every tie, down to the slot index - so the sort is
/// total.
///
/// **A scored race is ordered on its points instead**, by the end-of-race builder's own sort
/// (`oag_race::score::final_places`, `0x0005ac00`,
/// `docs/ghidra/functions/ps3-hdfury-eu/cell-medal-award.md`, confidence 72): highest first, on
/// equal points fewer kills first, then a person above an opponent. `place` is then the row's
/// 1-based index, the number `EndRaceResults`' headline reads (`0x00229bf0`,
/// `docs/ghidra/functions/ps3-hdfury-eu/eliminator-score.md`, "The results table") and the one a
/// campaign cell's medal is read from; it is not `oag_race::places`, which an Eliminator's
/// finish does not decide, and not the HUD's rows (`oag_race::score::ranked`, later slot on top).
#[must_use]
pub fn build(crafts: &[Craft], laps_target: Option<u32>, tick: u64) -> Board {
    let mut rows: Vec<Row> = crafts
        .iter()
        .map(|craft| Row {
            place: craft.place,
            slot: craft.slot,
            // A finished craft is on `target + 1` by the time its finish tick is
            // written, so completed laps would read one too many without the cap.
            laps_completed: match (craft.finish_tick, laps_target) {
                (Some(_), Some(target)) => target,
                _ => craft.lap.saturating_sub(1),
            },
            finish_tick: craft.finish_tick,
            best_lap_ticks: craft.best_lap_ticks,
            player: craft.person,
            name: None,
            zone: None,
            points: craft.points,
        })
        .collect();
    if rows.iter().all(|row| row.points.is_some()) && !rows.is_empty() {
        let field: Vec<oag_race::score::Finisher> = rows
            .iter()
            .map(|row| {
                let points = row.points.unwrap_or(Points {
                    points: 0,
                    kills: 0,
                    deaths: 0,
                });
                oag_race::score::Finisher {
                    points: points.points,
                    kills: points.kills,
                    person: row.player,
                }
            })
            .collect();
        for (row, place) in rows.iter_mut().zip(oag_race::score::final_places(&field)) {
            row.place = place;
        }
        rows.sort_by_key(|row| (row.place, row.slot));
    } else {
        rows.sort_by_key(|row| (row.place, row.slot));
    }
    Board {
        rows,
        laps_target,
        tick,
    }
}

#[cfg(test)]
mod tests;
