//! A Pulse Tournament's later legs: the same craft on a new grid, against the original's own
//! grids read live (`docs/ghidra/functions/psp-pulse-usa/grid.md`, "A Tournament keeps its
//! field"). A slot here is the original's leg 1 racer plus one, slot 0 the person.

use super::*;
use crate::scoreboard::{Board, Row};
use crate::tournament::{GridRule, Progress};

/// A finished leg's board: `places[slot]`, 1 the winner.
fn board(places: [u8; 8]) -> Board {
    Board {
        rows: (0..8_u8)
            .map(|slot| Row {
                place: places[usize::from(slot)],
                slot,
                laps_completed: 1,
                finish_tick: Some(1000),
                best_lap_ticks: None,
                player: slot == 0,
                name: None,
                zone: None,
                points: None,
            })
            .collect(),
        laps_target: Some(1),
        tick: 1000,
    }
}

/// The craft of a grid race loaded with `order`, from the front of the grid to the back.
fn grid_of(order: &[u8], people: u8) -> Vec<usize> {
    grid_with(order, people, false)
}

/// The craft of `progress`'s current leg, front to back.
fn grid_of_leg(progress: &Progress) -> Vec<usize> {
    grid_with(progress.grid_order(), 1, progress.grid_places_people())
}

fn grid_with(order: &[u8], people: u8, places_people: bool) -> Vec<usize> {
    let mut setup = setup(hulled_handling());
    setup.mode = Mode::Tournament;
    setup.people = people;
    setup.tournament_grid = order.to_vec();
    setup.tournament_grid_places_people = places_people;
    setup.start_position = Some(oag_vex::track::StartPosition {
        position: [0.0, 0.0, 0.0],
        left: [0.0, 0.0, -1.0],
        up: [0.0, 1.0, 0.0],
        forward: [1.0, 0.0, 0.0],
    });
    let race = Race::start(
        setup,
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    );
    let ships = &race.core.sim.world.ships;
    let mut front_to_back: Vec<usize> = (0..usize::from(race.core.sim.world.ship_count)).collect();
    front_to_back.sort_by(|&a, &b| {
        let x = |ship: usize| ships[ship].physics.body.position.x;
        x(b).total_cmp(&x(a))
    });
    front_to_back
}

/// The three legs of the first live run, player Assegai. Slots 1 to 7 are Feisar, EG-X,
/// Piranha, Qirex, Goteki 45, Triakis and AG Systems. The places are the ones that give the
/// points the original's screen showed after each leg. The live legs 2 and 3 grids are the
/// opponents front to back with the person on the last row.
#[test]
fn three_legs_grid_as_the_original_did() {
    let mut progress = Progress::new(vec!["a".into(), "b".into(), "c".into()]);
    assert_eq!(
        grid_of(progress.grid_order(), 1),
        [1, 2, 3, 4, 5, 6, 7, 0],
        "leg 1"
    );

    progress.record_leg(&board([7, 1, 3, 2, 5, 4, 6, 8]));
    assert!(progress.advance());
    assert_eq!(
        grid_of(progress.grid_order(), 1),
        [1, 3, 2, 5, 4, 6, 7, 0],
        "leg 2"
    );

    progress.record_leg(&board([8, 4, 2, 7, 1, 3, 6, 5]));
    assert!(progress.advance());
    // EG-X (slot 2) and Qirex (slot 4) are level on 11: the one ahead on leg 2 stays ahead.
    assert_eq!(progress.points(2), progress.points(4));
    assert_eq!(
        grid_of(progress.grid_order(), 1),
        [1, 2, 4, 5, 3, 6, 7, 0],
        "leg 3"
    );
    // The points stayed with the craft they were scored by.
    assert_eq!(
        (1..8).map(|slot| progress.points(slot)).collect::<Vec<_>>(),
        [12, 11, 7, 11, 9, 4, 3]
    );
}

/// The second live run's leg 2 grid, predicted before the leg loaded: leg 1's finishing order,
/// the player Feisar. Slots 1 to 7 are Triakis, EG-X, Assegai, Qirex, Goteki 45, Piranha and
/// AG Systems.
#[test]
fn the_second_run_grids_leg_two_in_finishing_order() {
    let mut progress = Progress::new(vec!["a".into(), "b".into()]);
    progress.record_leg(&board([8, 1, 2, 4, 5, 3, 7, 6]));
    assert!(progress.advance());
    assert_eq!(grid_of(progress.grid_order(), 1), [1, 2, 5, 3, 4, 7, 6, 0]);
}

/// The person starts last whatever they scored.
#[test]
fn a_winning_person_still_starts_last() {
    let mut progress = Progress::new(vec!["a".into(), "b".into()]);
    progress.record_leg(&board([1, 8, 7, 6, 5, 4, 3, 2]));
    assert!(progress.advance());
    assert_eq!(grid_of(progress.grid_order(), 1), [7, 6, 5, 4, 3, 2, 1, 0]);
}

/// Two people keep the last two rows (chosen, not measured); the opponents re-grid ahead of
/// them, and a list naming a person's craft is skipped over.
#[test]
fn people_keep_the_back_rows_of_a_re_gridded_field() {
    assert_eq!(grid_of(&[7, 1, 6, 2, 5, 3, 4], 2), [7, 6, 2, 5, 3, 4, 1, 0]);
}

/// Re-gridding moves craft between the eight places and makes none.
#[test]
fn a_re_gridded_field_takes_the_same_eight_places() {
    let ranks = crate::spawn::grid_ranks(8, 1, &[3, 3, 0, 9, 1], false);
    let mut sorted = ranks.to_vec();
    sorted.sort_unstable();
    assert_eq!(sorted, [0, 1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(ranks[3], 7, "the first named takes the front row");
    assert_eq!(ranks[1], 6);
}

/// The three legs of a mod's rule over two finished boards: leg 1 as [`three_legs_grid_as_the_original_did`]
/// and a leg 2 the person (slot 0) wins.
fn legs_under(rule: GridRule) -> [Vec<usize>; 2] {
    let mut progress = Progress::new(vec!["a".into(), "b".into(), "c".into()]).with_rule(rule);
    progress.record_leg(&board([7, 1, 3, 2, 5, 4, 6, 8]));
    assert!(progress.advance());
    let second = grid_of_leg(&progress);
    progress.record_leg(&board([1, 4, 2, 7, 8, 3, 6, 5]));
    assert!(progress.advance());
    [second, grid_of_leg(&progress)]
}

/// Every craft, the person's included, takes the row its total points give.
#[test]
fn the_standings_rule_grids_every_craft_by_total_points() {
    // Totals after leg 1 by slot: 1 8 5 6 3 4 2 0; after leg 2: 9 12 11 7 3 9 4 3. Level craft
    // keep the order of the leg before (5 ahead of 0, 4 ahead of 7).
    assert_eq!(
        legs_under(GridRule::Standings),
        [vec![1, 3, 2, 5, 4, 6, 0, 7], vec![1, 2, 5, 0, 3, 6, 4, 7]]
    );
}

/// Every craft takes the row it finished the leg before in, whatever its points.
#[test]
fn the_previous_leg_rule_grids_every_craft_by_its_finish() {
    assert_eq!(
        legs_under(GridRule::PreviousLeg),
        [vec![1, 3, 2, 5, 4, 6, 0, 7], vec![0, 2, 5, 1, 7, 6, 3, 4]]
    );
}

/// With two people a mod's rule moves them with the rest.
#[test]
fn a_rule_that_places_people_moves_them_too() {
    assert_eq!(
        grid_with(&[7, 1, 6, 0, 2, 5, 3, 4], 2, true),
        [7, 1, 6, 0, 2, 5, 3, 4]
    );
}
