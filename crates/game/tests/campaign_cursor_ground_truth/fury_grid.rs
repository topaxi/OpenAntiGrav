//! HD's and Omega's `Fury` grids gate Confirm on their own `<Unlock Grid>` rows, whatever the
//! `HD` grid sharing their tile has earned (`docs/ghidra/functions/ps3-hdfury-eu/race-campaign.md`,
//! "Fury's grid gate"). `Grid Selection` lists one campaign's grids, so the tile under the cursor
//! is not the grid's index in the whole list: these tests seed records on one campaign only and
//! confirm on the other.

use std::path::PathBuf;

use oag_records::{Medal, Store};
use oag_tables::race_campaign::Grid;

use super::{OPEN_DIRECT, Profile, Value, last_campaign};

struct Title {
    tag: &'static str,
    title: &'static oag_title::Title,
    image: PathBuf,
    grids: Vec<Grid>,
    /// The presses on `Campaign Selection` that put the cursor on `Fury`: HD opens on it,
    /// Omega on its own `2048` entry, two presses right of it.
    to_fury: &'static str,
}

fn hd() -> Option<Title> {
    let image = oag_testdata::image("hdfury-ps3-eu-dec.iso")?;
    let mut archives = oag_hd::open(&image.display().to_string()).expect("open HD");
    let grids = oag_raceplay::campaign::read_grids(
        &mut archives,
        oag_hd::campaign::DEFINITION_ENTRY,
        oag_hd::TITLE.campaign.grid_archive,
    )
    .expect("the grids read");
    Some(Title {
        tag: "hd",
        to_fury: "",
        title: oag_hd::TITLE,
        image,
        grids,
    })
}

fn omega() -> Option<Title> {
    let image = oag_testdata::exact("data/extracted/ps4")?;
    let mut archives = oag_omega::open(&image.display().to_string()).expect("open Omega");
    let grids = oag_raceplay::campaign::read_grids(
        &mut archives,
        oag_omega::campaign::DEFINITION_ENTRY,
        oag_omega::TITLE.campaign.grid_archive,
    )
    .expect("the grids read");
    Some(Title {
        tag: "omega",
        to_fury: "press right; ticks 3; press right; ticks 3; ",
        title: oag_omega::TITLE,
        image,
        grids,
    })
}

/// A locked-build profile holding a gold on every cell of the grids `golds` names.
fn seeded(title: &Title, label: &str, golds: &[&str]) -> Profile {
    let profile = Profile::fresh(&format!("fury-{}-{label}", title.tag));
    let dir = profile.0.join("config/oag");
    std::fs::create_dir_all(&dir).expect("a config directory");
    std::fs::write(
        dir.join("settings.toml"),
        "[dev]\nunlock_everything = false\n",
    )
    .expect("settings.toml");
    let mut store = Store::default();
    for grid in title
        .grids
        .iter()
        .filter(|grid| golds.contains(&grid.name.as_str()))
    {
        for cell in &grid.cells {
            store.record_campaign(title.title.name, &cell.name, Some(Medal::Gold), None);
        }
    }
    std::fs::write(
        dir.join("records.toml"),
        toml::to_string_pretty(&store).expect("serialises"),
    )
    .expect("a seeded records file");
    profile
}

/// Opens Fury's `Grid Selection`, moves to `slot` and confirms there.
fn confirm_on_fury_slot(title: &Title, profile: &Profile, slot: usize) -> (String, String) {
    let script = format!(
        "{OPEN_DIRECT}; expect screen.id=selection; {}expect focus=FE_RC_FURY; press cross; \
         until screen.id=grid; expect focus=grid8; {}ticks 3; expect focus=grid{}; \
         press cross; ticks 20",
        title.to_fury,
        "press down; ticks 3; ".repeat(slot),
        8 + slot,
    );
    let states: Vec<Value> = profile.drive_on(&title.image, &script, &format!("{slot}.jsonl"));
    last_campaign(&states)
}

/// `HD`'s own progress opens none of `Fury`'s locked grids. Every HD grid is golded, which is
/// what opened `grid9`..`grid15` when Confirm read the HD grid under the same tile.
fn hd_progress_opens_no_fury_grid(title: &Title) {
    let hd: Vec<&str> = title.grids[..8].iter().map(|g| g.name.as_str()).collect();
    for slot in [1, 4, 7] {
        let profile = seeded(title, &format!("hd-gold-{slot}"), &hd);
        assert_eq!(
            confirm_on_fury_slot(title, &profile, slot),
            ("grid".into(), format!("grid{}", 8 + slot)),
            "{}: grid{} opened on HD medals alone",
            title.tag,
            8 + slot
        );
    }
}

/// `grid8`'s own points open `grid9` with no HD medal held, and `grid9`'s none leaves `grid10`
/// shut.
fn grid8_points_open_grid9(title: &Title) {
    let profile = seeded(title, "grid8-gold", &["grid8"]);
    assert_eq!(
        confirm_on_fury_slot(title, &profile, 1).0,
        "cell",
        "{}: grid9 stayed shut on grid8's points",
        title.tag
    );
    let profile = seeded(title, "grid8-gold-2", &["grid8"]);
    assert_eq!(
        confirm_on_fury_slot(title, &profile, 2),
        ("grid".into(), "grid10".into()),
        "{}: grid10 opened on grid8's points",
        title.tag
    );
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn hd_medals_open_no_fury_grid_on_hd() {
    let Some(title) = hd() else { return };
    hd_progress_opens_no_fury_grid(&title);
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn fury_grid9_waits_for_grid8_on_hd() {
    let Some(title) = hd() else { return };
    grid8_points_open_grid9(&title);
}

#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn hd_medals_open_no_fury_grid_on_omega() {
    let Some(title) = omega() else { return };
    hd_progress_opens_no_fury_grid(&title);
}

#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn fury_grid9_waits_for_grid8_on_omega() {
    let Some(title) = omega() else { return };
    grid8_points_open_grid9(&title);
}
