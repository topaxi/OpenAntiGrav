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
            "race: TRACK",
            "race: POWER MODE",
            "race: START",
            "race: BACK",
            "options: DISPLAY",
            "options: HUD",
            "options: AUDIO",
            "options: CONTROLS",
            "options: GAME",
            "options: LANGUAGE",
            "options: BACK",
            "records: MODE",
            "records: TRACK",
            "records: BACK",
            "extras: LICENCES",
            "extras: BACK",
            "display: CAMERA",
            "display: BACK",
            "hud: DYNAMIC HUD",
            "hud: REAR MARKERS",
            "hud: BACK",
            "audio: MUSIC VOLUME",
            "audio: SFX VOLUME",
            "audio: ANNOUNCER VOLUME",
            "audio: MUSIC ORDER",
            "audio: BACK",
            "controls: BUTTONS",
            "controls: SIDESHIFT",
            "controls: PILOT ASSIST",
            "controls: BACK",
            "game: PLAYER NAME",
            "game: PLAYER TAG",
            "game: BACK",
            "licences: COMPONENT",
            "licences: BACK",
            "camera: CAMERA VIEW",
            "camera: CHASE CAMERA",
            "camera: FIELD OF VIEW",
            "camera: BOOST FOV KICK",
            "camera: BACK",
            "buttons: MENU BACK",
            "buttons: BACK",
        ]
    );
}

#[test]
fn the_psp_picks_the_circuit_and_team_on_their_own_pages() {
    let words = StringTable::default();
    let race = |title| {
        let mut tree = n3ds_drive::menu::tree(PSP, &words, title).expect("the tree");
        n3ds_drive::menu::drop_picked_rows(&mut tree, title, PSP).expect("the rows drop");
        rows(&tree)
    };
    let pulse = race(oag_pulse::TITLE);
    assert!(!pulse.contains(&"race: TEAM".to_owned()));
    assert!(!pulse.contains(&"race: TRACK".to_owned()));
    let pure = race(oag_pure::TITLE);
    assert!(pure.contains(&"race: TEAM".to_owned()));
    assert!(pure.contains(&"race: TRACK".to_owned()));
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

/// A row's values read in the player's language: the disc's own word where it has one, else
/// this project's. What is stored stays the settings file's spelling.
#[test]
fn a_translated_menu_words_the_values_too() {
    let mut strings = StringTable::default();
    strings.merge(
        [
            ("OAG_VALUE_PERFORMANCE", "LEISTUNG"),
            ("OAG_VALUE_ON", "EIN"),
            ("FE_ON", "AN"),
            ("Zone", "ZONENMODUS"),
        ]
        .map(|(id, text)| (id.to_string(), text.to_string()))
        .into(),
    );
    let tree = n3ds_drive::menu::tree(PSP, &strings, oag_pulse::TITLE).expect("the tree");
    let shown = |stored: &str| {
        let mut labels: Vec<_> = tree
            .pages
            .iter()
            .flat_map(|page| &page.entries)
            .filter_map(|entry| match entry {
                oag_ui::menu::Entry::Choice { values, .. } => Some(values),
                _ => None,
            })
            .flatten()
            .filter(|choice| choice.value == stored)
            .map(|choice| choice.label.as_str())
            .collect();
        labels.dedup();
        labels
    };
    assert_eq!(shown("PERFORMANCE"), ["LEISTUNG"]);
    assert_eq!(shown("on"), ["AN"]);
    let pinned = tree
        .pages
        .iter()
        .flat_map(|page| &page.entries)
        .flat_map(|entry| entry.pins())
        .any(|pin| matches!(&pin.shows, oag_ui::menu::Shows::Label { text, .. } if text == "ZONENMODUS"));
    assert!(pinned, "a fixed row keeps the project's own word");
}

#[test]
fn the_psp_menu_still_lists_the_licences_after_the_picked_rows_go() {
    let words = StringTable::default();
    for title in [oag_pulse::TITLE, oag_pure::TITLE] {
        let mut tree = n3ds_drive::menu::tree(PSP, &words, title).expect("the tree");
        n3ds_drive::menu::complete(&mut tree, title, PSP, true).expect("the menu");
        let rows = rows(&tree);
        assert!(rows.contains(&"main: EXTRAS".to_owned()), "{}", title.name);
        assert!(
            rows.contains(&"extras: LICENCES".to_owned()),
            "{}",
            title.name
        );
        assert!(
            rows.iter()
                .any(|row| row.starts_with("licences: OpenAntiGrav")),
            "{}: {rows:?}",
            title.name
        );
    }
}
