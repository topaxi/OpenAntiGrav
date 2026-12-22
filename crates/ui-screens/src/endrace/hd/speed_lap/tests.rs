use super::*;
use oag_ui::screen::Screen;

fn lap(lap: u32, ticks: u32) -> LapSplit {
    LapSplit {
        lap,
        ticks,
        boosts: Some(lap + 2),
    }
}

fn grid(laps: &[LapSplit]) -> SpeedLapGrid<'_> {
    SpeedLapGrid {
        origin: (375.0, 368.0),
        laps,
    }
}

#[test]
fn a_row_is_the_lap_its_time_and_its_pads_at_the_fillers_places() {
    let laps = [lap(1, 2100), lap(2, 2090)];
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
    let laps = [lap(1, 2100), lap(2, 2090), lap(3, 2095)];
    assert_eq!(grid(&laps).highlight_y(), Some(368.0 + 92.0 + 41.0));
    assert_eq!(grid(&[]).highlight_y(), None);
    assert_eq!(grid(&[]).cell(0, 0), None);
}

#[test]
fn a_screen_without_the_grid_has_no_table() {
    assert!(SpeedLapGrid::of(&[], &Screen::default()).is_none());
}
