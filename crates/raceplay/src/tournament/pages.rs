//! A Tournament leg's results page, filled from the leg's board and the standings.

use oag_ui_screens::endrace::{TournamentResults, TournamentRow};

use super::Progress;
use crate::scoreboard::Board;

/// Pulse's own Tournament standings, off this project's `oag_race::tournament`
/// law: [`Board`](Board) for this leg's own finish
/// order and leg points (`oag_race::tournament::points_for_place`, the same
/// law already folded into the running totals a moment earlier -
/// the caller records the leg
/// before it asks for the page), and
/// `Progress` for the cumulative totals and rank.
/// `slot_teams` is this leg's own grid roster, in slot order -
/// a caller reads it off the race
/// (`SimRace::slot_teams`), since which team flew which slot is not carried on
/// `Board`/`Progress` themselves. `None` team entries draw the
/// name absent rather than a placeholder - see
/// [`oag_ui_screens::endrace::TournamentRow::team_name`]'s own doc.
#[must_use]
pub fn tournament_results(
    board: Option<&Board>,
    progress: &Progress,
    slot_teams: Option<&[String]>,
    last_leg: bool,
    own: usize,
) -> Option<TournamentResults> {
    let board = board?;
    let team_name = |slot: u8| slot_teams.and_then(|teams| teams.get(usize::from(slot)).cloned());
    let leg: Vec<TournamentRow> = board
        .rows
        .iter()
        .map(|row| TournamentRow {
            team_name: team_name(row.slot),
            points: oag_race::tournament::points_for_place(row.place, row.in_the_race()),
            player: row.player,
        })
        .collect();

    let mut slots: Vec<u8> = board.rows.iter().map(|row| row.slot).collect();
    slots.sort_by_key(|&slot| progress.rank(usize::from(slot)));
    let standings: Vec<TournamentRow> = slots
        .into_iter()
        .map(|slot| TournamentRow {
            team_name: team_name(slot),
            points: progress.points(usize::from(slot)),
            player: usize::from(slot) == own,
        })
        .collect();

    Some(TournamentResults::new(
        last_leg,
        progress.leg_number(),
        progress.leg_count(),
        leg,
        standings,
    ))
}
