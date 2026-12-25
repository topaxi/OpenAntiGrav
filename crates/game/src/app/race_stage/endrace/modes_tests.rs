//! The Zone and Eliminator tables' builders: what a finished race hands the screens.

use super::{loyalty_lap_terms, tournament_results};
use oag_raceplay::scoreboard::{Board, Row};
use oag_raceplay::tournament::Progress;
use oag_ui_screens::endrace::build::{elimination_results, zone_results};

fn ship(kills: u32, deaths: u32) -> oag_gameplay::Ship {
    let mut ship = oag_gameplay::Ship::default();
    ship.standing.kills = kills;
    ship.standing.deaths = deaths;
    ship
}

/// Every ship in the field becomes a row, slot 0 is the player's, and each slot's team
/// is the roster's id at that index - kills and deaths straight off the standing.
#[test]
fn the_eliminator_table_reads_kills_and_deaths_off_every_ship() {
    let ships = [ship(1, 2), ship(4, 0), ship(4, 1)];
    let teams = [
        "Assegai".to_string(),
        "Feisar".to_string(),
        "Qirex".to_string(),
    ];
    let table = elimination_results(&ships, Some(&teams), 0);
    let rows: Vec<_> = table
        .rows()
        .iter()
        .map(|row| (row.team_name.as_deref(), row.kills, row.deaths, row.player))
        .collect();
    assert_eq!(
        rows,
        [
            (Some("Feisar"), 4, 0, false),
            (Some("Qirex"), 4, 1, false),
            (Some("Assegai"), 1, 2, true),
        ]
    );
    assert_eq!(table.place(), Some(3));
}

/// A launch that named no team draws no team cells - the roster is not guessed.
#[test]
fn a_launch_with_no_team_leaves_the_team_cells_absent() {
    let table = elimination_results(&[ship(0, 0), ship(1, 0)], None, 0);
    assert!(table.rows().iter().all(|row| row.team_name.is_none()));
    assert_eq!(table.place(), Some(2));
}

/// The four numbers the world keeps come through as they are, and the two the view
/// tallies come from it: `Laps cleared` and `Perfect laps` are the race state's own.
#[test]
fn the_zone_table_fills_every_row_from_the_run() {
    let state = oag_race::RaceState {
        zone: 9,
        score: 12_345,
        laps_cleared: 3,
        perfect_laps: 2,
        ..oag_race::RaceState::default()
    };
    let table = zone_results(&state, 0, 0);
    assert_eq!(table.zones_cleared, 9);
    assert_eq!(table.score, 12_345);
    assert_eq!(table.perfect_zones, Some(0));
    assert_eq!(table.top_speed_kmh, Some(0));
    assert_eq!(table.laps_cleared, Some(3));
    assert_eq!(table.perfect_laps, Some(2));
}

/// A Zone run pays loyalty on its own tallies (`Race_ComputeLoyaltyAward`'s `+0x1140`,
/// `+0x1144`, `+0x1138`); another mode on the laps it flew and no perfect-lap term.
#[test]
fn zone_loyalty_pays_its_cleared_and_perfect_laps() {
    let zone = oag_race::RaceState {
        mode: oag_race::Mode::Zone,
        laps_cleared: 4,
        perfect_laps: 3,
        ..oag_race::RaceState::default()
    };
    assert_eq!(loyalty_lap_terms(&zone, 9, 7), (4, 3, 7));
    let trial = oag_race::RaceState {
        mode: oag_race::Mode::TimeTrial,
        ..oag_race::RaceState::default()
    };
    assert_eq!(loyalty_lap_terms(&trial, 3, 7), (3, 0, 0));
}

/// A mid-Tournament menu opens on `ER_NEXT_RACE`, so a plain confirm
/// continues the tournament instead of leaving it.
#[test]
fn mid_tournament_menu_opens_on_next_race() {
    use oag_ui_screens::endrace::MenuOption;
    use oag_ui_screens::endrace::build::menu_options;

    assert_eq!(
        menu_options(true, true, false),
        [
            MenuOption::NextRace,
            MenuOption::ReturnToGrid,
            MenuOption::ViewResultsAgain
        ]
    );
    assert_eq!(
        menu_options(true, false, false)[0],
        MenuOption::ReturnToGrid
    );
    // WATCH REPLAY follows VIEW RESULTS AGAIN, only when asked for.
    assert_eq!(
        menu_options(false, false, true),
        [
            MenuOption::ReturnToMenu,
            MenuOption::RaceAgain,
            MenuOption::ViewResultsAgain,
            MenuOption::WatchReplay
        ]
    );
    assert!(!menu_options(false, false, false).contains(&MenuOption::WatchReplay));
}

/// A recorded single player race with nothing against the row.
const PLAIN: super::WatchReplayOffer = super::WatchReplayOffer {
    recorded: true,
    original_menu: false,
    networked: false,
};

/// WATCH REPLAY is offered on a recorded race on Pulse's list and HD's blocks, and nowhere it
/// could not be drawn, would break the original's screen, or would end what goes on after the race.
#[test]
fn watch_replay_is_offered_on_pulse_and_hd_recorded_races() {
    use super::WatchReplayOffer;
    use oag_title::EndRaceDialect::{Field, Pulse, Touch};

    for dialect in [Some(Pulse), Some(Field)] {
        assert!(PLAIN.on(dialect));
        let not_recorded = WatchReplayOffer {
            recorded: false,
            ..PLAIN
        };
        let compare_shot = WatchReplayOffer {
            original_menu: true,
            ..PLAIN
        };
        let networked = WatchReplayOffer {
            networked: true,
            ..PLAIN
        };
        assert!(!not_recorded.on(dialect));
        assert!(!compare_shot.on(dialect));
        assert!(!networked.on(dialect));
    }
    assert!(!PLAIN.on(Some(Touch)));
    assert!(!PLAIN.on(None));
}

/// HD's lineage resolves to a dialect that offers the row, Omega included: it draws HD's
/// end-of-race menu.
#[test]
fn the_title_packages_that_offer_watch_replay() {
    let offers = |title| PLAIN.on(crate::endrace::dialect(title));
    assert!(offers(oag_pulse::TITLE) && offers(oag_hd::TITLE) && offers(oag_omega::TITLE));
    assert!(!offers(oag_2048::TITLE) && !offers(oag_pure::TITLE));
}

/// A board as a leg that ends on the person's finish leaves it: the person (slot 0) has
/// crossed, the opponents are running in `order`.
fn leg_board(order: [u8; 3]) -> Board {
    let row = |slot: u8, place: u8| Row {
        place,
        slot,
        laps_completed: 1,
        finish_tick: (slot == 0).then_some(1000),
        best_lap_ticks: None,
        player: slot == 0,
        name: None,
        zone: None,
        points: None,
    };
    Board {
        rows: vec![
            row(0, 1),
            row(order[0], 2),
            row(order[1], 3),
            row(order[2], 4),
        ],
        laps_target: Some(1),
        tick: 1000,
    }
}

/// Regression: a person winning every leg of a Tournament saw 8 for themselves
/// and 0 for everyone else on every end-race table. Two legs through the same calls
/// `Session::frame` and `Session::build_endrace` make (`Progress::record_leg`, then
/// `tournament_results` for the page's rows): each leg's own points for every slot, and the
/// totals carried across legs.
#[test]
fn a_two_leg_tournament_scores_every_slot_and_carries_the_totals() {
    let mut progress = Progress::new(vec!["01_Track".to_string(), "02_Track".to_string()]);
    let teams: Vec<String> = ["Assegai", "Feisar", "Qirex", "Goteki"]
        .map(str::to_string)
        .to_vec();
    let points = |rows: &[oag_ui_screens::endrace::TournamentRow]| -> Vec<u32> {
        rows.iter().map(|row| row.points).collect()
    };

    let first = leg_board([1, 2, 3]);
    progress.record_leg(&first);
    let page =
        tournament_results(Some(&first), &progress, Some(&teams), false, 0).expect("a board");
    assert_eq!(
        points(&page.leg),
        [8, 6, 5, 4],
        "leg 1 by running place, opponents included"
    );
    assert_eq!(points(&page.standings), [8, 6, 5, 4]);

    assert!(progress.advance());
    // Leg 2: slot 3 has overtaken, the person wins again.
    let second = leg_board([3, 1, 2]);
    progress.record_leg(&second);
    let page =
        tournament_results(Some(&second), &progress, Some(&teams), true, 0).expect("a board");
    assert_eq!(points(&page.leg), [8, 6, 5, 4]);
    assert_eq!(
        points(&page.standings),
        [16, 11, 10, 9],
        "slot 0 8+8, slot 1 6+5, slot 3 4+6, slot 2 5+4, ranked by total"
    );
    assert!(page.standings[0].player);
}

/// The HD results model carries a Detonator run's rows: the session builds them off the race
/// and the scoreboard (`crate::results_tables::detonator_results`), and the screen draws them in
/// place of the field grid. Dropping the call leaves the headline over the time-trial grid.
#[test]
fn the_session_fills_the_detonator_rows_for_an_hd_detonator_race() {
    let source = include_str!("../../session/endrace.rs");
    assert!(
        source.contains("results_tables::detonator_results("),
        "build_endrace must build FieldResults::detonator"
    );
}

/// The record notice is judged where the race is saved, before it is folded into the store, and
/// the results model takes it; without either the screen shows no record of the run.
#[test]
fn the_session_judges_the_detonator_score_before_saving_and_the_results_take_it() {
    let save = include_str!("../../session/frame.rs");
    assert!(
        include_str!("../../race_stage.rs").contains("observation.zone.map(|zone| zone.score)"),
        "a Zone run is judged too"
    );
    let judged = save
        .find("judge_score(")
        .expect("the finish arm judges the score");
    let saved = save
        .find(".record_run(key, observation,")
        .expect("the finish arm saves the race");
    assert!(judged < saved);
    let build = include_str!("../../session/endrace.rs");
    assert!(build.contains("results.record = record"));
    assert!(build.contains("distance: own.distance,\n                    record,"));
}

/// The live EndRace renderer is its own: its `default` text must take HD's ratio and it must hold
/// the `Title` and button faces, or the screen a player sees draws small and without the cross
/// while the `--menu-page` still looks right.
#[test]
fn the_session_builds_the_end_screens_with_hds_faces() {
    let source = include_str!("../../session/endrace/prefetch.rs");
    let body = &source[..source.find("#[cfg(test)]").expect("its tests")];
    assert!(body.contains("FaceScales::default_ratio("));
    assert!(body.contains("shell.menu_skin.default_face_is_row_face"));
    assert!(body.contains("prep.install_faces("));
}
