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
            "main: RACE CAMPAIGN",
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
            "controls: TRIGGERS",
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

/// A list campaign (Pure's `SINGLE PLAYER`) opens off the same row a grid does.
#[test]
fn a_list_campaign_is_listed_on_the_main_page() {
    for support in [
        n3ds_drive::menu::SUPPORT,
        include_str!("../../../psp/race/menu-support.txt"),
    ] {
        let tree = n3ds_drive::menu::tree(support, &StringTable::default(), oag_pure::TITLE)
            .expect("the tree");
        let main = rows(&tree);
        assert!(
            main.iter().any(|row| row.ends_with("SINGLE PLAYER")),
            "{main:?}"
        );
    }
}

#[test]
fn an_old_3ds_has_no_triggers_row_to_offer() {
    for (new_model, offered) in [(true, true), (false, false)] {
        let tree = n3ds_drive::menu::tree(
            &n3ds_drive::menu::support(new_model),
            &StringTable::default(),
            oag_pulse::TITLE,
        )
        .expect("the tree");
        assert_eq!(
            rows(&tree).contains(&"controls: TRIGGERS".to_string()),
            offered
        );
    }
}
