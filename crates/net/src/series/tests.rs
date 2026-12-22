use super::*;
use crate::wire::board::BoardRow;

fn board(places: [u8; 8], names: &[(usize, &str)]) -> Board {
    let mut rows: Vec<BoardRow> = (0..8_u8)
        .map(|slot| BoardRow {
            place: places[usize::from(slot)],
            slot,
            name: names
                .iter()
                .find(|(s, _)| *s == usize::from(slot))
                .map_or_else(String::new, |(_, n)| (*n).to_string()),
            laps: 1,
            finish_ticks: Some(1000),
            best_lap_ticks: None,
            eliminations: 0,
            leg_points: 0,
            total_points: 0,
        })
        .collect();
    rows.sort_by_key(|row| row.place);
    Board { rows }
}

#[test]
fn a_leg_adds_its_points_and_grids_the_next_by_total_with_people_among_them() {
    let mut tournament = Tournament::new(vec!["a".into(), "b".into()], 7);
    let first = tournament.series(0);
    assert_eq!((first.leg, first.totals, first.grid.len()), (0, [0; 8], 0));
    assert!(!first.is_last_leg());
    let names = [(0, "ada"), (1, "bob")];
    let mut leg = board([2, 1, 3, 4, 5, 6, 7, 8], &names);
    first.score(&mut leg, 0);
    let ada = leg.rows.iter().find(|row| row.slot == 0).unwrap();
    assert_eq!((ada.leg_points, ada.total_points), (6, 6));
    assert!(tournament.record(&leg));
    let second = tournament.series(0);
    assert_eq!(tournament.track(), "b");
    assert!(second.is_last_leg());
    assert_eq!(second.totals, [6, 8, 5, 4, 3, 2, 1, 0]);
    assert_eq!(second.grid, [1, 0, 2, 3, 4, 5, 6, 7]);
    let mut last = board([1, 2, 3, 4, 5, 6, 7, 8], &names);
    second.score(&mut last, 0);
    assert_eq!(
        last.rows
            .iter()
            .find(|row| row.slot == 1)
            .unwrap()
            .total_points,
        14
    );
    assert!(!tournament.record(&last));
    assert_eq!(tournament.totals()[0], 14);
}

#[test]
fn a_person_who_left_keeps_their_points_and_scores_no_more() {
    let mut tournament = Tournament::new(vec!["a".into(), "b".into(), "c".into()], 7);
    let names = [(0, "ada"), (1, "bob")];
    let mut leg = board([2, 1, 3, 4, 5, 6, 7, 8], &names);
    tournament.series(0).score(&mut leg, 0);
    assert!(tournament.record(&leg));
    let absent = 0b10;
    let series = tournament.series(absent);
    // Bob's craft finishes first, flown by the AI: it scores nothing.
    let mut leg = board([2, 1, 3, 4, 5, 6, 7, 8], &[(0, "ada")]);
    series.score(&mut leg, 0);
    let bob = leg.rows.iter().find(|row| row.slot == 1).unwrap();
    assert_eq!((bob.leg_points, bob.total_points), (0, 8));
    assert!(tournament.record(&leg));
    assert_eq!(tournament.totals()[1], 8);
}

#[test]
fn a_series_survives_the_wire_and_refuses_a_leg_outside_itself() {
    let mut series = Tournament::new(vec!["a".into(), "b".into()], 9).series(0b1);
    series.leg = 1;
    series.totals[3] = 300;
    series.grid = vec![3, 0, 1];
    let mut bytes = Vec::new();
    series.put(&mut bytes);
    assert_eq!(Series::take(&mut Reader::new(&bytes)).unwrap(), series);
    series.leg = 2;
    let mut bytes = Vec::new();
    series.put(&mut bytes);
    assert!(Series::take(&mut Reader::new(&bytes)).is_err());
}

#[test]
fn a_seat_the_host_gave_up_on_scores_nothing_though_its_craft_finishes_first() {
    let series = Tournament::new(vec!["a".into(), "b".into()], 7).series(0);
    let mut leg = board([2, 1, 3, 4, 5, 6, 7, 8], &[(0, "ada")]);
    series.score(&mut leg, 0b10);
    let gone = leg.rows.iter().find(|row| row.slot == 1).unwrap();
    assert_eq!((gone.leg_points, gone.total_points), (0, 0));
}
