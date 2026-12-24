use super::*;
use oag_ui::screen::Screen;

fn lap(lap: u32, ticks: u32) -> LapSplit {
    LapSplit {
        lap,
        ticks,
        boosts: Some(lap + 2),
    }
}

fn grid(table: &LapTable) -> LapGrid<'_> {
    LapGrid {
        origin: (375.0, 368.0),
        table,
    }
}

fn speed_lap(laps: &[LapSplit]) -> LapTable {
    LapTable::SpeedLap(laps.to_vec())
}

#[test]
fn a_row_is_the_lap_its_time_and_its_pads_at_the_fillers_places() {
    let laps = speed_lap(&[lap(1, 2100), lap(2, 2090)]);
    let grid = grid(&laps);
    assert_eq!(
        grid.cell(0, 1),
        Some(("2".to_string(), 375.0 + 40.0, 368.0 + 94.0 + 41.0))
    );
    assert_eq!(
        grid.cell(2, 0),
        Some(("3".to_string(), 375.0 + 516.0, 368.0 + 94.0))
    );
    assert_eq!(grid.cell(0, 2), None);
}

#[test]
fn the_fastest_lap_is_marked_and_a_run_with_none_marks_nothing() {
    let laps = speed_lap(&[lap(1, 2100), lap(2, 2090), lap(3, 2095)]);
    let none = speed_lap(&[]);
    assert_eq!(grid(&laps).highlight_y(), Some(368.0 + 92.0 + 41.0));
    assert_eq!(grid(&none).highlight_y(), None);
    assert_eq!(grid(&none).cell(0, 0), None);
}

#[test]
fn a_screen_without_the_grid_has_no_table() {
    assert!(LapGrid::of(&speed_lap(&[]), &Screen::default()).is_none());
}

#[test]
fn a_time_trial_lists_its_laps_over_a_total_row() {
    let strings = StringTable::default();
    let table = LapTable::TimeTrial {
        laps: vec![lap(1, 2100), lap(2, 2090)],
        total_ticks: Some(4190),
    };
    let grid = grid(&table);
    assert_eq!(
        grid.cell(1, 1),
        Some((format_ticks(2090), 375.0 + 240.0, 368.0 + 96.0 + 51.0))
    );
    let y = 368.0 + 360.0;
    let total = |name: &str| grid.total_cell(name, &strings);
    assert_eq!(
        total("Grid0.h"),
        Some(("IG_HUD_TOTAL".into(), 375.0 + 40.0, y))
    );
    assert_eq!(
        total("Grid1.h"),
        Some((format_ticks(4190), 375.0 + 240.0, y))
    );
    assert_eq!(total("Grid2.h"), Some(("7".into(), 375.0 + 516.0, y)));
    assert_eq!(grid.highlight_y(), None);
    assert!(grid.hides(Some("GridTopBar")) && !grid.hides(Some("GridBottomBlock")));
}
