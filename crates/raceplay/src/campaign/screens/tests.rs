use super::*;
use oag_tables::race_campaign::{Cell, Mode};

/// A saved rung beats the title's default; with none saved, Pulse opens
/// on Medium and HD on Easy; a rung saved for one title never reaches
/// another.
#[test]
fn the_cell_screen_opens_on_the_saved_rung_else_the_title_default() {
    use oag_records::{Difficulty as Stored, Store};
    use oag_tables::race_campaign::Difficulty;
    let open = |records: &Store, title: &str, hd: bool| {
        with_opening_difficulty(CellSelection::new(Vec::new()), records, title, hd).difficulty()
    };
    let mut records = Store::default();
    assert_eq!(open(&records, "pulse", false), Difficulty::Medium);
    assert_eq!(open(&records, "hd", true), Difficulty::Easy);
    records.set_campaign_difficulty("pulse", Stored::Hard);
    records.set_campaign_difficulty("hd", Stored::Medium);
    assert_eq!(open(&records, "pulse", false), Difficulty::Hard);
    assert_eq!(open(&records, "hd", true), Difficulty::Medium);
    assert_eq!(open(&records, "pure", false), Difficulty::Medium);
}

fn cell(name: &str) -> Cell {
    Cell {
        name: name.to_string(),
        track: Some("track".to_string()),
        mode: Mode::Race,
        class: "Venom".to_string(),
        weapons: true,
        damage: true,
        locked: Some(false),
        status: None,
        ai_count: Some(7),
        skill: None,
        skill_easy: None,
        skill_hard: None,
        laps: Some(3),
        ship: None,
        ship_choice: Some(true),
        gold: 1,
        silver: 2,
        bronze: 3,
        tournament_tracks: Vec::new(),
        difficulty_targets: None,
        nitro_elimination_targets: None,
    }
}

fn selected(model: &CellSelection) -> &str {
    model.selected().map_or("", |cell| cell.name.as_str())
}

fn locked_cell(name: &str) -> Cell {
    Cell {
        locked: None,
        ..cell(name)
    }
}

/// The measured cross-grid case: the slot a cursor was left on in one
/// grid is where it lands in another, not on the new grid's default and
/// not on the cell that other grid was last left on.
#[test]
fn the_cursor_is_one_slot_shared_by_every_grid() {
    let grid0 = vec![cell("grid0_3_1"), cell("grid0_3_2")];
    let grid1 = vec![cell("grid1_3_1"), cell("grid1_3_2")];
    let mut cursor = CellCursor::default();

    let mut first = CellSelection::new(grid0.clone());
    first.select_by_name("grid0_3_2");
    cursor.remember(&first);

    let mut other = CellSelection::new(grid1.clone());
    assert_eq!(selected(&other), "grid1_3_1");
    cursor.restore(&mut other);
    assert_eq!(selected(&other), "grid1_3_2");

    other.select_by_name("grid1_3_1");
    cursor.remember(&other);
    let mut back = CellSelection::new(grid0);
    cursor.restore(&mut back);
    assert_eq!(selected(&back), "grid0_3_1");
}

/// The kept grid is found by name, so a campaign that dropped or moved it
/// (a mod changed) answers the default, never a stale index.
#[test]
fn the_kept_grid_is_found_by_name_and_a_missing_one_is_the_default() {
    let grids = ["grid0", "grid1", "grid2"];
    let names = |count: usize| grids.into_iter().take(count);
    let mut cursor = CellCursor::default();
    assert_eq!(cursor.grid_in(names(3), &(0..3)), None, "nothing kept");
    cursor.set_grid("grid2");
    assert_eq!(cursor.grid_in(names(3), &(0..3)), Some(2));
    assert_eq!(
        cursor.grid_in(names(3), &(0..2)),
        None,
        "outside the open range"
    );
    assert_eq!(cursor.grid_in(names(2), &(0..2)), None, "the grid is gone");
    let kept = CellCursor::kept(cursor.into_kept());
    assert_eq!(
        kept.grid_in(names(3), &(0..3)),
        Some(2),
        "through the store's form"
    );
}

/// A slot whose cell is locked, or that the grid does not have, falls to
/// the first-visit default (`grid0_2_2` into `grid1`, measured).
#[test]
fn a_locked_or_absent_slot_keeps_the_default() {
    let mut cursor = CellCursor::default();
    let mut first = CellSelection::new(vec![cell("grid0_3_1"), cell("grid0_2_2")]);
    first.select_by_name("grid0_2_2");
    cursor.remember(&first);

    let mut locked = CellSelection::new(vec![cell("grid1_3_1"), locked_cell("grid1_2_2")]);
    cursor.restore(&mut locked);
    assert_eq!(selected(&locked), "grid1_3_1");

    let mut absent = CellSelection::new(vec![cell("grid1_3_1"), cell("grid1_3_2")]);
    cursor.restore(&mut absent);
    assert_eq!(selected(&absent), "grid1_3_1");
}

/// A cell whose `Locked` byte is still set but whose glyph a medalled hex
/// neighbour hides keeps the cursor (`grid0_2_2` beside the gold
/// `grid0_3_2`, measured); one with no medal near it does not (`grid0_2_1`).
#[test]
fn a_cell_a_neighbouring_medal_unlocked_keeps_the_cursor() {
    let cells = vec![
        cell("grid0_3_1"),
        cell("grid0_3_2"),
        locked_cell("grid0_2_2"),
        locked_cell("grid0_2_1"),
    ];
    let with_gold = |cells: Vec<Cell>| {
        CellSelection::with_medals(cells, &|name| {
            (name == "grid0_3_2").then_some(oag_tables::race_campaign::Medal::Gold)
        })
    };
    let mut cursor = CellCursor::default();

    let mut left = with_gold(cells.clone());
    left.select_by_name("grid0_2_2");
    cursor.remember(&left);
    let mut again = with_gold(cells.clone());
    cursor.restore(&mut again);
    assert_eq!(selected(&again), "grid0_2_2");

    left.select_by_name("grid0_2_1");
    cursor.remember(&left);
    let mut again = with_gold(cells);
    cursor.restore(&mut again);
    assert_eq!(selected(&again), "grid0_3_1");
}

/// Nothing remembered yet is the first-visit default, untouched.
#[test]
fn a_fresh_cursor_changes_nothing() {
    let mut model = CellSelection::new(vec![locked_cell("grid0_2_1"), cell("grid0_3_1")]);
    CellCursor::default().restore(&mut model);
    assert_eq!(selected(&model), "grid0_3_1");
}

/// A Zone cell's record line is the circuit's best zone, whatever class the cell names.
#[test]
fn a_zone_cells_record_is_the_best_zone_of_its_circuit() {
    let (records, _) = oag_records::parse(
        "[[records]]\ntitle = \"wipeout pulse\"\ntrack = \"a\"\nmode = \"zone\"\n\
         class = \"venom\"\nbest_zone = 26\n",
    )
    .expect("parses");
    let cell = Cell {
        mode: Mode::Zone,
        track: Some("a".into()),
        class: "Zone".into(),
        ..cell("z")
    };
    assert_eq!(
        saved_record_centiseconds(&[cell], &records, "Wipeout Pulse", "z"),
        Some(26)
    );
}
