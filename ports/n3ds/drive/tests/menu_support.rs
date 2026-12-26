//! The 3DS's support list decides every row of the shared menu, and shows these.

mod common;

use common::{decides_every_row, every_setting_row_does_something, rows};
use oag_ui::language::StringTable;

#[test]
fn the_3ds_list_decides_every_row() {
    decides_every_row(n3ds_drive::menu::SUPPORT);
}

#[test]
fn the_3ds_shows_these_rows() {
    let tree = n3ds_drive::menu::tree(
        n3ds_drive::menu::SUPPORT,
        &StringTable::default(),
        oag_pulse::TITLE,
    )
    .expect("the tree");
    assert_eq!(
        rows(&tree),
        [
            "main: RACEBOX",
            "main: OPTIONS",
            "main: RECORDS",
            "main: EXTRAS",
            "race: MODE",
            "race: SPEED CLASS",
            "race: WEAPONS",
            "race: AI DRIVER",
            "race: AI DIFFICULTY",
            "race: KILLS",
            "race: TEAM",
            "race: TRACK",
            "race: START",
            "race: BACK",
            "options: GRAPHICS",
            "options: AUDIO",
            "options: CONTROLS",
            "options: PLAYER NAME",
            "options: PLAYER TAG",
            "options: LANGUAGE",
            "options: BACK",
            "records: MODE",
            "records: TRACK",
            "records: BACK",
            "extras: LICENCES",
            "extras: BACK",
            "graphics: CAMERA VIEW",
            "graphics: BACK",
            "audio: SFX VOLUME",
            "audio: ANNOUNCER VOLUME",
            "audio: MASTER VOLUME",
            "audio: BACK",
            "controls: SIDESHIFT",
            "controls: PILOT ASSIST",
            "controls: BACK",
            "licences: COMPONENT",
            "licences: BACK",
        ]
    );
}

#[test]
fn the_3ds_races_every_mode_the_page_offers() {
    assert_eq!(
        oag_raceplay::catalogue::modes::offered_modes(oag_pulse::TITLE, &[]),
        n3ds_drive::menu::MODES
    );
}

#[test]
fn the_3ds_takes_every_row_it_shows() {
    let tree = n3ds_drive::menu::tree(
        n3ds_drive::menu::SUPPORT,
        &StringTable::default(),
        oag_pulse::TITLE,
    )
    .expect("the tree");
    every_setting_row_does_something(&tree, &["licences.row"]);
}
