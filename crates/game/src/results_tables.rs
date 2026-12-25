//! The rows `EndRace Results` draws for the whole field, off the race's own
//! [`Board`]: one function per table that names every craft.
//!
//! In the library rather than beside the screens' runtime (the binary crate) so a
//! `--menu-page` still and a test build the very rows a finished race does.
//!
//! A race several people flew (a split screen) is told apart by
//! [`Board::persons`]: with one person a row is only *highlighted*, with several it
//! is also *named* by the seat they flew, which is **chosen, not measured**
//! (`docs/ui/split-end-race.md`).

use oag_raceplay::scoreboard::Board;
use oag_records::ScoreRecord;
use oag_ui_screens::endrace::{
    DetonatorResults, FieldRow, FieldScore, FieldZone, Headline, LapSplit, PeopleResults,
    PersonName, PersonRow, Results,
};

/// A Detonator run's rows off the race's own state, `None` where the race has no Detonator field.
///
/// The stage is the **scoreboard row's laps completed**, not the HUD's stage and not the
/// observation's: a destroyed run keeps `lap - 1` (its row has no finish tick) where a finish pads
/// to the target, so stage 5 reads `4 / 14` and a finish `14 / 14`
/// (`docs/ghidra/functions/ps3-hdfury-eu/detonator-endrace.md`, "The stage row is laps
/// completed"). With no board the craft's own lap counter stands in.
/// The record notice is the caller's to fill ([`oag_records::Store::judge_score`]).
#[must_use]
pub fn detonator_results(
    sim: &oag_raceplay::RaceSim,
    board: Option<&Board>,
) -> Option<DetonatorResults> {
    let laps = board.and_then(Board::player).map_or_else(
        || sim.world.ships[0].standing.lap.saturating_sub(1),
        |row| row.laps_completed,
    );
    Some(DetonatorResults {
        stage: laps,
        mines_percent: sim.detonator_percentage()?,
        bombs: sim.detonator_destroyed_bombs()?,
        chains: sim.detonator_chains()?,
        score: sim.detonator_score()?,
        record: ScoreRecord::default(),
    })
}

/// Wipeout HD/Fury's whole field, ordered by place - the same feed
/// `crate::scoreboard::Overlay` draws when no `EndRace_Definition.xml` is read at
/// all. `board` is `None` only before `SimRace::capture_results` has run, which the
/// caller's own guard rules out, so this draws an empty field rather than failing.
/// `roster` is the grid's team ids in slot order, as the string table keys them
/// ([`team_keys`]): each row's team column, which the draw resolves to the display name.
#[must_use]
pub fn field_rows(board: Option<&Board>, roster: &[String]) -> Vec<FieldRow> {
    board
        .map(|board| {
            board
                .rows
                .iter()
                .map(|row| FieldRow {
                    place: row.place,
                    time_ticks: row.finish_tick,
                    player: row.player,
                    seat: (row.player && board.persons() > 1).then_some(row.slot + 1),
                    name: row.name.clone(),
                    team: roster.get(usize::from(row.slot)).cloned(),
                    score: row.points.map(|score| FieldScore {
                        points: score.points,
                        kills: score.kills,
                        deaths: score.deaths,
                    }),
                    zone: None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A network Tournament's running standings on HD's points table, best total first: the
/// server's totals once its board has come, and before that each slot's total before this leg
/// plus what its place on `board` scores, a craft still racing adding nothing yet. Equal totals
/// keep slot order.
pub fn standings_rows(
    board: &Board,
    roster: &[String],
    before: &[u16],
    server: Option<&oag_net::wire::board::Board>,
) -> Vec<FieldRow> {
    let mut rows: Vec<(u8, u32, FieldRow)> = field_rows(Some(board), roster)
        .into_iter()
        .zip(&board.rows)
        .map(|(mut row, entry)| {
            let served = server.and_then(|server| {
                let row = server.rows.iter().find(|row| row.slot == entry.slot)?;
                Some(u32::from(row.total_points))
            });
            let total = served.unwrap_or_else(|| {
                let scored = !entry.player || entry.finish_tick.is_some();
                let leg = if scored {
                    oag_race::tournament::points_for_place(entry.place, true)
                } else {
                    0
                };
                u32::from(before.get(usize::from(entry.slot)).copied().unwrap_or(0)) + leg
            });
            row.time_ticks = None;
            // A person reads as the leg's own table has them, never as a team two may fly.
            if row.seat.is_some() || row.name.is_some() {
                row.team = None;
            }
            row.score = Some(FieldScore {
                points: total,
                kills: 0,
                deaths: 0,
            });
            (entry.slot, total, row)
        })
        .collect();
    rows.sort_by_key(|&(slot, total, _)| (std::cmp::Reverse(total), slot));
    rows.into_iter()
        .enumerate()
        .map(|(index, (_, _, mut row))| {
            row.place = index as u8 + 1;
            row
        })
        .collect()
}

/// Gives each row of a Zone Battle its zone and perfect zones off the rules' racers, in the
/// board's order (the order [`field_rows`] built `rows` in). Off the mode, nothing changes.
pub fn fill_zones(rows: &mut [FieldRow], board: Option<&Board>, sim: &oag_raceplay::RaceSim) {
    let (Some(board), Some(field)) = (board, sim.zone_battle()) else {
        return;
    };
    for (shown, entry) in rows.iter_mut().zip(&board.rows) {
        let racer = &field.rules.racers[usize::from(entry.slot)];
        shown.zone = Some(FieldZone {
            tenths: (racer.zone.max(0.0) * 10.0).round() as u32,
            perfect: racer.perfect_zones,
        });
    }
}

/// Carries each craft's zones over a rebuilt table: a Zone Battle's are final at its finish,
/// and the board a rebuild reads holds none. A craft is its team, seat and highlight.
pub fn keep_zones(rows: &mut [FieldRow], old: &[FieldRow]) {
    for row in rows {
        row.zone = old
            .iter()
            .find(|was| (&was.team, was.seat, was.player) == (&row.team, row.seat, row.player))
            .and_then(|was| was.zone);
    }
}

/// A grid's team ids (`SimRace::slot_teams`) as `title`'s string table keys them.
#[must_use]
pub fn team_keys(title: &oag_title::Title, roster: &[String]) -> Vec<String> {
    roster.iter().map(|id| title.team_key(id)).collect()
}

/// Pulse's multiplayer table for a race several people flew: the whole field in
/// place order, each person named by their seat and every other craft by its team
/// (`roster`, the grid's team ids in slot order, resolved to the display name when
/// drawn). `None` without a board.
#[must_use]
pub fn people_rows(board: Option<&Board>, roster: &[String]) -> Option<PeopleResults> {
    let board = board?;
    Some(PeopleResults {
        rows: board
            .rows
            .iter()
            .map(|row| PersonRow {
                place: row.place,
                name: if row.player {
                    row.name
                        .clone()
                        .map_or(PersonName::Player(row.slot + 1), PersonName::Named)
                } else {
                    PersonName::Team(roster.get(usize::from(row.slot)).cloned())
                },
                time_ticks: row.finish_tick,
                person: row.player,
            })
            .collect(),
    })
}

/// One person of a two-person race, as `EndRace Results Split` and `Rewards Split` read
/// them: their craft's own laps and the numbers the loyalty law takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitPerson {
    /// The grid slot they flew.
    pub slot: usize,
    /// Their place in the field, `None` where the race has no place to show.
    pub place: Option<u8>,
    /// Their craft's own splits ([`oag_race::Standing::lap_splits`]).
    pub laps: Vec<LapSplit>,
    /// Their finishing tick, or the race's last where they had not finished.
    pub total_ticks: u64,
    pub laps_completed: u32,
    pub kills: u32,
    pub zone: u16,
}

impl SplitPerson {
    /// The lap table's model, headed by `headline`.
    #[must_use]
    pub fn results(&self, headline: Headline) -> Results {
        Results {
            headline,
            laps: self.laps.clone(),
            total_ticks: self.total_ticks,
        }
    }
}

/// Each person of `board`, seat order (slot order), for a race exactly two flew.
/// `boosts` is the speedup-pad tally the race keeps for the first person's craft alone
/// ([`oag_raceplay::RunStats`]); the second person's column is left blank.
#[must_use]
pub fn split_people(
    board: &Board,
    world: &oag_gameplay::World,
    boosts: &[u32; oag_race::MAX_RECORDED_LAPS],
) -> Vec<SplitPerson> {
    let mut seats: Vec<_> = board.rows.iter().filter(|row| row.player).collect();
    seats.sort_by_key(|row| row.slot);
    seats
        .into_iter()
        .map(|row| {
            let slot = usize::from(row.slot);
            let standing = &world.ships[slot].standing;
            SplitPerson {
                slot,
                place: board.shows_place().then_some(row.place),
                laps: (0..oag_race::MAX_RECORDED_LAPS)
                    .filter_map(|index| {
                        standing.lap_splits[index].map(|ticks| LapSplit {
                            lap: (index + 1) as u32,
                            ticks,
                            boosts: (slot == 0).then_some(boosts[index]),
                        })
                    })
                    .collect(),
                total_ticks: row.finish_tick.unwrap_or(board.tick),
                laps_completed: row.laps_completed,
                kills: standing.kills,
                zone: world.race[slot].zone,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_raceplay::scoreboard::{Craft, Row, build};

    /// Eight craft; slots 0 and 1 are people and finish 5th and 7th, slot 7 is
    /// still racing when the last person crosses.
    pub(crate) fn two_people() -> Board {
        let crafts: Vec<Craft> = (0..8u8)
            .map(|slot| Craft {
                slot,
                person: slot < 2,
                place: match slot {
                    0 => 5,
                    1 => 7,
                    2 => 1,
                    3 => 2,
                    4 => 3,
                    5 => 4,
                    6 => 6,
                    _ => 8,
                },
                lap: if slot == 7 { 3 } else { 4 },
                finish_tick: (slot != 7).then(|| 7000 + u64::from(slot) * 90),
                best_lap_ticks: Some(2300 + u32::from(slot)),
                points: None,
            })
            .collect();
        build(&crafts, Some(3), 7630)
    }

    #[test]
    fn every_person_is_named_by_their_seat_and_highlighted() {
        let board = two_people();
        let table = people_rows(Some(&board), &[]).expect("a board");
        let people: Vec<_> = table.rows.iter().filter(|row| row.person).collect();
        assert_eq!(people.len(), 2);
        assert_eq!(people[0].name, PersonName::Player(1));
        assert_eq!(people[0].place, 5);
        assert_eq!(people[1].name, PersonName::Player(2));
        assert_eq!(people[1].place, 7);
        assert!(
            table
                .rows
                .windows(2)
                .all(|pair| pair[0].place < pair[1].place)
        );
        let racing = table.rows.last().expect("eight rows");
        assert_eq!(racing.time_ticks, None, "slot 7 had not finished");
    }

    #[test]
    fn a_network_race_names_every_person_by_the_name_they_raced_under() {
        let mut board = two_people();
        let people: Vec<usize> = (0..board.rows.len())
            .filter(|&i| board.rows[i].player)
            .collect();
        board.rows[people[0]].name = Some("Ada".into());
        let table = people_rows(Some(&board), &[]).expect("a board");
        let named: Vec<_> = table.rows.iter().filter(|row| row.person).collect();
        assert_eq!(named[0].name, PersonName::Named("Ada".into()));
        assert!(
            matches!(named[1].name, PersonName::Player(_)),
            "a person the race has no name for keeps the seat"
        );
        let rows = field_rows(Some(&board), &[]);
        assert_eq!(
            rows.iter()
                .filter_map(|row| row.name.as_deref())
                .collect::<Vec<_>>(),
            ["Ada"]
        );
    }

    #[test]
    fn hd_rows_name_a_person_only_when_there_are_several() {
        let rows = field_rows(Some(&two_people()), &[]);
        let seats: Vec<_> = rows.iter().filter_map(|row| row.seat).collect();
        assert_eq!(seats, vec![1, 2]);
        // One person: the row is highlighted and carries no seat.
        let crafts = [
            Craft {
                slot: 0,
                person: true,
                place: 1,
                lap: 4,
                finish_tick: Some(7000),
                best_lap_ticks: None,
                points: None,
            },
            Craft {
                slot: 1,
                person: false,
                place: 2,
                lap: 4,
                finish_tick: Some(7100),
                best_lap_ticks: None,
                points: None,
            },
        ];
        let alone = build(&crafts, Some(3), 7000);
        assert!(
            field_rows(Some(&alone), &[])
                .iter()
                .all(|row| row.seat.is_none())
        );
        assert!(field_rows(Some(&alone), &[])[0].player);
    }

    /// `field_rows` reads place/finish tick/player straight off the
    /// field's own `Board`, in the board's own order - no reordering, no
    /// renumbering, the same "the places are used exactly as assigned"
    /// rule `SimRace::capture_results`'s own doc states for the board itself.
    /// A craft still racing when the board was taken (`finish_tick: None`)
    /// keeps that absence rather than a guessed time.
    #[test]
    fn field_rows_reads_place_finish_tick_and_player_off_the_board_unchanged() {
        let board = Board {
            rows: vec![
                Row {
                    place: 1,
                    slot: 2,
                    laps_completed: 3,
                    finish_tick: Some(1234),
                    best_lap_ticks: Some(400),
                    zone: None,
                    points: None,
                    player: false,
                    name: None,
                },
                Row {
                    place: 2,
                    slot: 0,
                    laps_completed: 2,
                    finish_tick: None,
                    best_lap_ticks: Some(410),
                    zone: None,
                    points: None,
                    player: true,
                    name: None,
                },
            ],
            laps_target: Some(3),
            tick: 1234,
        };
        let roster = [
            "Feisar_c1".to_string(),
            "auricom".to_string(),
            "qirex".to_string(),
        ];
        let rows = field_rows(Some(&board), &team_keys(oag_hd::TITLE, &roster));
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0].team.as_deref(),
            Some("Qirex"),
            "slot 2's team, as the title spells it"
        );
        assert_eq!(
            rows[1].team.as_deref(),
            Some("Feisar"),
            "a variant directory is its base team"
        );
        assert_eq!(oag_hd::TITLE.team_key("nobody"), "nobody");
        assert_eq!(
            oag_hd::TITLE.team_key("Feisar_c1@livery4"),
            "Feisar",
            "a grid row that carries its livery still names its team"
        );
        assert_eq!(rows[0].place, 1);
        assert_eq!(rows[0].time_ticks, Some(1234));
        assert!(!rows[0].player);
        assert_eq!(rows[1].place, 2);
        assert_eq!(rows[1].time_ticks, None);
        assert!(rows[1].player);
    }

    #[test]
    fn field_rows_is_empty_rather_than_panicking_with_no_board() {
        assert!(field_rows(None, &[]).is_empty());
    }

    /// A rebuilt board keeps the zones the table already showed, craft for craft.
    #[test]
    fn a_rebuilt_table_keeps_each_crafts_zones() {
        let roster: Vec<String> = (0..8).map(|slot| format!("team{slot}")).collect();
        let mut old = field_rows(Some(&two_people()), &roster);
        for (index, row) in old.iter_mut().enumerate() {
            row.zone = Some(FieldZone {
                tenths: 100 + index as u32,
                perfect: 3,
            });
        }
        let mut rebuilt = field_rows(Some(&two_people()), &roster);
        keep_zones(&mut rebuilt, &old);
        assert_eq!(rebuilt, old);
    }

    #[test]
    fn standings_are_totals_best_first_and_the_servers_once_it_has_said() {
        let roster: Vec<String> = (0..8).map(|slot| format!("team{slot}")).collect();
        let board = two_people();
        let before = [0, 20, 7, 0, 0, 0, 0, 0];
        let local = standings_rows(&board, &roster, &before, None);
        assert!(local.iter().all(|row| row.time_ticks.is_none()));
        let points: Vec<u32> = local
            .iter()
            .filter_map(|row| row.score)
            .map(|s| s.points)
            .collect();
        assert!(points.windows(2).all(|w| w[0] >= w[1]), "{points:?}");
        assert_eq!(local[0].place, 1);
        let server = oag_net::wire::board::Board {
            rows: board
                .rows
                .iter()
                .map(|row| oag_net::wire::board::BoardRow {
                    place: row.place,
                    slot: row.slot,
                    name: String::new(),
                    laps: 0,
                    finish_ticks: None,
                    best_lap_ticks: None,
                    eliminations: 0,
                    leg_points: 0,
                    total_points: 100 + u16::from(row.slot),
                })
                .collect(),
        };
        let served = standings_rows(&board, &roster, &before, Some(&server));
        let top = board.rows.iter().map(|row| row.slot).max().expect("rows");
        assert_eq!(
            served[0].score.map(|s| s.points),
            Some(100 + u32::from(top))
        );
    }

    /// Source-level: the session builds the table's zones and the board's rebuild keeps them,
    /// both on the far side of a window no unit test drives.
    #[test]
    fn a_zone_battles_table_is_filled_and_kept() {
        assert!(include_str!("app/session/endrace.rs").contains("fill_zones("));
        assert!(include_str!("app/race_stage/endrace.rs").contains("keep_zones("));
    }
}
