//! The PSP's support list, checked here because the PSP's own crate builds for the console only.

mod common;

use common::{decides_every_row, every_setting_row_does_something, pause_words, rows};
use oag_ui::language::StringTable;

const PSP: &str = include_str!("../../../psp/race/menu-support.txt");

#[test]
fn the_psp_list_decides_every_row() {
    decides_every_row(PSP);
}

#[test]
fn the_psp_would_show_these_rows() {
    let tree =
        n3ds_drive::menu::tree(PSP, &StringTable::default(), oag_pulse::TITLE).expect("the tree");
    assert_eq!(
        rows(&tree),
        [
            "main: RACE CAMPAIGN",
            "main: RACEBOX",
            "main: OPTIONS",
            "main: RECORDS",
            "main: EXTRAS",
            "race: MODE",
            "race: SPEED CLASS",
            "race: WEAPONS",
            "race: AI DIFFICULTY",
            "race: KILLS",
            "race: TEAM",
            "race: VARIANT",
            "race: TRACK",
            "race: POWER MODE",
            "race: START",
            "race: BACK",
            "options: DISPLAY",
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
            "display: SCREEN SIZE",
            "display: BACK",
            "graphics: CAMERA VIEW",
            "graphics: CHASE CAMERA",
            "graphics: ADVANCED",
            "graphics: BACK",
            "audio: MUSIC VOLUME",
            "audio: SFX VOLUME",
            "audio: ANNOUNCER VOLUME",
            "audio: MUSIC ORDER",
            "audio: BACK",
            "controls: SIDESHIFT",
            "controls: PILOT ASSIST",
            "controls: MENU BACK",
            "controls: BACK",
            "licences: COMPONENT",
            "licences: BACK",
            "graphics_advanced: FIELD OF VIEW",
            "graphics_advanced: BOOST FOV KICK",
            "graphics_advanced: BACK",
        ]
    );
}

#[test]
fn the_psp_pause_screen_has_the_rows_it_can_serve() {
    let tree = n3ds_drive::menu::pause_tree(PSP, &pause_words(), oag_pulse::TITLE, "time_trial")
        .expect("the tree");
    let pause: Vec<String> = rows(&tree)
        .into_iter()
        .filter_map(|row| row.strip_prefix("pause: ").map(str::to_string))
        .collect();
    assert_eq!(
        pause,
        [
            "IG_PAUSE_CONT",
            "OPT_GAME_OPT",
            "IG_PAUSE_REST",
            "IG_PAUSE_QUIT"
        ]
    );
}

#[test]
fn the_psp_takes_every_row_it_shows() {
    let tree =
        n3ds_drive::menu::tree(PSP, &StringTable::default(), oag_pulse::TITLE).expect("the tree");
    every_setting_row_does_something(&tree, &["licences.row", "power.mode"]);
}
