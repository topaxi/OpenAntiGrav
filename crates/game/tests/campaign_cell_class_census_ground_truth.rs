//! Which `class` a campaign cell authors, on every title that ships grids.
//!
//! `oag_raceplay::campaign::launch::plan_cell` races a cell whose class is not one of
//! `SpeedClass`'s four (a Zone cell's literal `Zone`) at its mode's fixed class,
//! else at the RACE page's; `plan_cell_for` adds the title's own longer ladder, which is
//! how Wipeout Pure's `Vector` races as Vector. The census, taken 2026-10-12
//! over Pulse (PSP USA and EU, PS2 EU), Wipeout HD/Fury and Omega, is what says
//! the four-rung titles' behaviour is unchanged: every grid cell's class is one
//! of the four or `Zone`, bar the `NitroBattle` cells of HD and Omega, whose class slot holds the
//! mode's name: Zone Battle fixes its class, so the slot is never read as one.
//!
//! **`#[ignore]`d and never run in CI**: it needs disc images.

use std::collections::BTreeSet;

use oag_assets::Archives;
use oag_tables::handling::SpeedClass;

fn classes(archives: &mut Archives, entry: &str, grid_archive: Option<&str>) -> BTreeSet<String> {
    oag_raceplay::campaign::read_grids(archives, entry, grid_archive)
        .expect("the grids read")
        .into_iter()
        .flat_map(|grid| grid.cells)
        .inspect(|cell| {
            if cell.class == "NitroBattle" {
                assert!(
                    oag_raceplay::campaign::race_mode_for_cell(cell.mode.clone())
                        .and_then(oag_race::Mode::fixed_class)
                        .is_some(),
                    "{}: a NitroBattle-class cell whose mode does not fix its class, so the                      mode name would be read as a class",
                    cell.name
                );
            }
        })
        .inspect(assert_a_zone_cell_races_venom)
        .map(|cell| cell.class)
        .collect()
}

/// Every Zone and Detonator cell plans as Venom whatever class the RACE page holds. A Zone
/// cell authors the literal `Zone`, so this fails if the plan goes back to the page's class.
fn assert_a_zone_cell_races_venom(cell: &oag_tables::race_campaign::Cell) {
    use oag_raceplay::campaign::launch::plan_cell;
    let fixed = oag_raceplay::campaign::race_mode_for_cell(cell.mode.clone())
        .and_then(oag_race::Mode::fixed_class)
        .is_some();
    if !fixed {
        return;
    }
    let plan = plan_cell(cell, "phantom", |_, id| Some(id.to_string()))
        .unwrap_or_else(|e| panic!("{}: {e}", cell.name));
    assert!(
        plan.class.eq_ignore_ascii_case("venom") && !plan.class_is_fallback,
        "{} (class {:?}) planned {:?}",
        cell.name,
        cell.class,
        plan.class
    );
}

fn assert_known(label: &str, found: &BTreeSet<String>) {
    println!("{label}: {found:?}");
    assert!(!found.is_empty(), "{label}: no cells read");
    for class in found {
        assert!(
            SpeedClass::census(class).is_some()
                || class.eq_ignore_ascii_case("Zone")
                || (matches!(label, "hdfury" | "omega") && class == "NitroBattle"),
            "{label}: a cell authors class {class:?}, which is neither a speed class nor Zone - \
             plan_cell_for's ladder must be given for this title"
        );
    }
}

#[test]
#[ignore = "needs disc images"]
fn every_shipped_cell_class_is_a_speed_class_or_zone() {
    let mut read = 0;
    for image in [
        "data/images/pulse-psp-usa.chd",
        "data/images/pulse-psp-eu.chd",
        "data/images/pulse-ps2-eu.chd",
    ] {
        let Some(path) = oag_testdata::image(image) else {
            continue;
        };
        let mut archives = oag_pulse::open(&path.display().to_string()).expect("open as Pulse");
        let title = oag_pulse::TITLE.campaign;
        let found = classes(
            &mut archives,
            title.definition_entry.expect("Pulse names its grids"),
            title.grid_archive,
        );
        assert_known(image, &found);
        read += 1;
    }
    if let Some(path) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") {
        let mut archives = oag_hd::open(&path.display().to_string()).expect("open as HD");
        let title = oag_hd::TITLE.campaign;
        let found = classes(
            &mut archives,
            title.definition_entry.expect("HD names its grids"),
            title.grid_archive,
        );
        assert_known("hdfury", &found);
        read += 1;
    }
    if let Some(path) = oag_testdata::exact("data/extracted/ps4") {
        let mut archives = oag_omega::open(&path.display().to_string()).expect("open as Omega");
        let found = classes(&mut archives, oag_omega::campaign::DEFINITION_ENTRY, None);
        assert_known("omega", &found);
        read += 1;
    }
    println!("{read} title image(s) read");
}
