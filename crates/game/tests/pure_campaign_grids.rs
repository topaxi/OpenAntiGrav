//! The shipped PURE campaign (`assets/mods/official/pure-campaign`): its grids never put one
//! circuit next to itself, and every grid carries a Head to Head and a Speed Lap.

use std::collections::BTreeSet;
use std::path::Path;

use oag_mod::campaign::{CampaignDef, EventDef, GridDef};
use oag_ui_screens::campaign::neighbour_offsets;

fn shipped() -> Option<CampaignDef> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/mods/official/pure-campaign/campaigns/pure.toml");
    let Ok(text) = std::fs::read_to_string(&path) else {
        eprintln!("skipped: {} is not checked out", path.display());
        return None;
    };
    Some(CampaignDef::parse(&text).expect("pure.toml compiles"))
}

fn slot(event: &EventDef) -> (i64, i64) {
    (i64::from(event.slot[0]), i64::from(event.slot[1]))
}

/// The hexes around `at` by the title's own table (`CellSelection_PopulateGrid`'s offsets).
fn around(at: (i64, i64)) -> Vec<(i64, i64)> {
    neighbour_offsets(u32::try_from(at.0).unwrap())
        .iter()
        .map(|&(dx, dy)| (at.0 + dx, at.1 + dy))
        .collect()
}

/// Pairs of neighbouring single-circuit events that share their circuit. A tournament names
/// every circuit of its grid and Zone has a circuit of its own, so neither takes part.
fn same_circuit_neighbours(grid: &GridDef) -> Vec<(String, String)> {
    let single = |e: &&EventDef| e.track.is_some() && e.mode != "zone";
    let mut clashes = Vec::new();
    for a in grid.events.iter().filter(single) {
        for b in grid.events.iter().filter(single) {
            if a.track == b.track && a.name < b.name && around(slot(a)).contains(&slot(b)) {
                clashes.push((a.name.clone(), b.name.clone()));
            }
        }
    }
    clashes
}

/// Slots reached from the open cell by stepping to an occupied neighbour.
fn reachable(grid: &GridDef) -> BTreeSet<(i64, i64)> {
    let all: BTreeSet<_> = grid.events.iter().map(slot).collect();
    let mut seen = BTreeSet::new();
    let mut todo: Vec<_> = grid
        .events
        .iter()
        .filter(|e| e.unlock.as_ref().is_some_and(|u| u.open))
        .map(slot)
        .collect();
    while let Some(at) = todo.pop() {
        if seen.insert(at) {
            todo.extend(around(at).into_iter().filter(|n| all.contains(n)));
        }
    }
    seen
}

#[test]
fn no_two_neighbouring_pure_campaign_cells_share_a_circuit() {
    let Some(def) = shipped() else { return };
    assert_eq!(def.grids.len(), 12);
    for grid in &def.grids {
        let clashes = same_circuit_neighbours(grid);
        assert!(
            clashes.is_empty(),
            "{}: neighbours on one circuit: {clashes:?}",
            grid.id
        );
    }
}

#[test]
fn every_pure_campaign_grid_has_a_head_to_head_and_a_speed_lap() {
    let Some(def) = shipped() else { return };
    for grid in &def.grids {
        for mode in ["head2head", "speed_lap"] {
            assert!(
                grid.events.iter().any(|e| e.mode == mode),
                "{} has no {mode}",
                grid.id
            );
        }
    }
}

#[test]
fn every_pure_campaign_grid_opens_at_one_cell_and_reaches_every_other() {
    let Some(def) = shipped() else { return };
    for grid in &def.grids {
        let open = grid
            .events
            .iter()
            .filter(|e| e.unlock.as_ref().is_some_and(|u| u.open))
            .count();
        assert_eq!(open, 1, "{}: open start cells", grid.id);
        assert_eq!(
            reachable(grid).len(),
            grid.events.len(),
            "{}: a cell is out of the open cell's reach",
            grid.id
        );
        let slots: BTreeSet<_> = grid.events.iter().map(slot).collect();
        assert_eq!(
            slots.len(),
            grid.events.len(),
            "{}: one event a slot",
            grid.id
        );
    }
}
