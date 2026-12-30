//! A title's pause screen as a page: `super::super::definition::pause`.

use super::*;

use oag_title::{Origin, PauseAction, PauseMenu, PauseScreen, pause_menu::row};

const SCREENS: &PauseMenu = &PauseMenu {
    heading: "IG_PAUSE_GPAUSED",
    screens: &[
        PauseScreen {
            name: "Pause",
            rows: &[
                row("IG_PAUSE_CONT", Some(PauseAction::Resume)),
                row("OPT_GAME_OPT", Some(PauseAction::Options)),
                row("IG_PAUSE_GMAN", None),
                row("IG_PAUSE_REST", Some(PauseAction::Restart)),
                row("IG_PAUSE_QUIT", Some(PauseAction::Quit)),
            ],
        },
        PauseScreen {
            name: "Pause Tournament",
            rows: &[
                row("IG_PAUSE_CONT", Some(PauseAction::Resume)),
                row("EXT_PHOTO", Some(PauseAction::Photo)),
                row("IG_PAUSE_SKIP", None),
                row("IG_PAUSE_QUIT", Some(PauseAction::Quit)),
            ],
        },
    ],
    default_screen: "Pause",
    by_mode: &[("tournament", "Pause Tournament")],
    scrim_argb: 0xe800_0000,
    page_scrim_argb: None,
    layout: None,
    hud_under_scrim: false,
    song_line_under_scrim: true,
    offers_photo: true,
    music_list: None,
    music_list_ps2: None,
    origin: Origin::Chosen,
};

fn words() -> crate::language::StringTable {
    crate::language::StringTable::from_xml(
        r#"<StringTable>
             <Entry ID="IG_PAUSE_GPAUSED" String="GAME PAUSED"></Entry>
             <Entry ID="IG_PAUSE_CONT" String="CONTINUE"></Entry>
             <Entry ID="IG_PAUSE_GMAN" String="GAME MANUAL"></Entry>
             <Entry ID="OPT_GAME_OPT" String="GAME OPTIONS"></Entry>
             <Entry ID="EXT_PHOTO" String="PHOTO MODE"></Entry>
             <Entry ID="IG_PAUSE_REST" String="RESTART RACE"></Entry>
             <Entry ID="IG_PAUSE_QUIT" String="QUIT RACE"></Entry>
           </StringTable>"#,
    )
}

fn ids(definition: &Definition) -> Vec<String> {
    let page = definition.page(PAUSE_PAGE).expect("the pause page");
    page.meta
        .iter()
        .map(|meta| meta.id.clone().unwrap_or_default())
        .collect()
}

/// A row the disc authors and this build has nothing behind is left off the live page and drawn, opening
/// nothing, on the page a comparison with the original's frame uses; the photo row this build adds is
/// on the live page only.
#[test]
fn a_page_as_authored_draws_the_rows_this_build_has_nothing_behind() {
    let labels = |definition: &Definition| -> Vec<String> {
        let page = definition.page(PAUSE_PAGE).expect("the pause page");
        page.entries
            .iter()
            .map(|entry| entry.label().to_string())
            .collect()
    };
    let mut live = built_in();
    live.open_on_pause_screen(SCREENS, "time_trial", &words());
    assert!(!labels(&live).contains(&"GAME MANUAL".to_string()));

    let mut authored = built_in();
    authored.open_on_pause_screen_as_authored(SCREENS, "time_trial", &words());
    assert_eq!(
        labels(&authored),
        [
            "CONTINUE",
            "GAME OPTIONS",
            "GAME MANUAL",
            "RESTART RACE",
            "QUIT RACE"
        ]
    );
}

#[test]
fn the_pause_page_holds_the_rows_the_disc_authors_for_the_mode() {
    let mut definition = built_in();
    let built = definition.open_on_pause_screen(SCREENS, "time_trial", &words());
    assert_eq!(built.screen, "Pause");
    assert_eq!(built.unbuilt, ["IG_PAUSE_GMAN"]);
    assert_eq!(
        ids(&definition),
        [
            "pause_resume",
            "pause_options",
            // The screen authors no photo row: this project's row follows OPTIONS.
            PHOTO_ROW,
            "pause_restart",
            "pause_quit"
        ]
    );
    let mut menu = Menu::new(definition);
    // `Menu::new` parks PHOTO MODE until the host says a race is held.
    menu.offer(Action::PhotoMode, true);
    assert_eq!(menu.page().id, PAUSE_PAGE, "the menu opens on it");
    assert_eq!(menu.page().title, "GAME PAUSED");
    let labels: Vec<&str> = menu.page().entries.iter().map(Entry::label).collect();
    assert_eq!(
        labels,
        [
            "CONTINUE",
            "GAME OPTIONS",
            "PHOTO MODE",
            "RESTART RACE",
            "QUIT RACE"
        ]
    );

    let mut tournament = built_in();
    let built = tournament.open_on_pause_screen(SCREENS, "tournament", &words());
    assert_eq!(built.screen, "Pause Tournament");
    assert_eq!(built.unbuilt, ["IG_PAUSE_SKIP"]);
    assert_eq!(
        ids(&tournament),
        ["pause_resume", PHOTO_ROW, "pause_quit"],
        "the authored photo row is the one row, not two"
    );
}

#[test]
fn a_row_whose_disc_words_are_missing_is_left_off_and_named() {
    let mut definition = built_in();
    let none = crate::language::StringTable::default();
    let built = definition.open_on_pause_screen(SCREENS, "time_trial", &none);
    assert_eq!(
        built.unworded,
        [
            "IG_PAUSE_CONT",
            "OPT_GAME_OPT",
            "IG_PAUSE_REST",
            "IG_PAUSE_QUIT"
        ]
    );
    assert!(
        !ids(&definition).contains(&"pause_resume".to_string()),
        "no stand-in word is drawn for a row"
    );
}

#[test]
fn the_extras_photo_row_leaves_the_main_page_for_the_pause_page() {
    let mut definition = built_in_hd();
    let main = |definition: &Definition| {
        definition
            .page("main")
            .expect("the main page")
            .meta
            .iter()
            .filter(|meta| meta.id.as_deref() == Some(PHOTO_ROW))
            .count()
    };
    assert_eq!(
        main(&definition),
        1,
        "the extras attach it to the main page"
    );
    definition.open_on_pause_screen(SCREENS, "tournament", &words());
    assert_eq!(main(&definition), 0);
}

#[test]
fn start_resumes_from_the_pause_page_and_confirms_a_row_elsewhere() {
    let mut definition = built_in();
    definition.open_on_pause_screen(SCREENS, "time_trial", &words());
    let mut menu = Menu::new(definition);
    menu.set_pause_screen(true);
    assert_eq!(press(&mut menu, &[Button::Start]), [MenuEvent::Closed]);
    // `ACCEPT`, the cue the original plays for START on its pause screen.
    assert_eq!(menu.take_nav(), [crate::menu::nav::Nav::Accept]);

    // GAME OPTIONS: START there is a confirm, as the disc's `forward="start"` is the pause
    // screen's alone.
    press(&mut menu, &[Button::Down]);
    press(&mut menu, &[Button::Cross]);
    assert_eq!(menu.page().id, "options");
    assert!(!press(&mut menu, &[Button::Start]).contains(&MenuEvent::Closed));
}

/// The disc's pause screen authors `backward="none"`: CIRCLE on its root is silent and does
/// nothing (measured). ESCAPE, ours, and the CONTINUE row resume, each with `ACCEPT`.
#[test]
fn circle_on_the_pause_root_does_nothing_and_escape_and_continue_resume() {
    use crate::menu::nav::Nav;

    let mut definition = built_in();
    definition.open_on_pause_screen(SCREENS, "time_trial", &words());
    let mut menu = Menu::new(definition);
    menu.set_pause_screen(true);
    assert_eq!(press(&mut menu, &[Button::Circle]), []);
    assert_eq!(menu.take_nav(), [], "silent");
    assert_eq!(menu.back(), [MenuEvent::Closed]);
    assert_eq!(menu.take_nav(), [Nav::Accept]);
    // CONTINUE is a Back row.
    assert_eq!(press(&mut menu, &[Button::Cross]), [MenuEvent::Closed]);
    assert_eq!(menu.take_nav(), [Nav::Accept]);

    // Below the root CIRCLE is back as everywhere.
    press(&mut menu, &[Button::Down]);
    press(&mut menu, &[Button::Cross]);
    assert_eq!(menu.page().id, "options");
    let _ = menu.take_nav();
    press(&mut menu, &[Button::Circle]);
    assert_eq!(menu.page().id, PAUSE_PAGE);
    assert_eq!(menu.take_nav(), [Nav::Decline]);
}

/// Every row of the pause page has a region the pointer lands on, and a click on one fires
/// what the pad's CROSS on it does.
#[test]
fn a_click_on_a_pause_row_does_what_confirm_does() {
    let build = || {
        let mut definition = built_in();
        definition.open_on_pause_screen(SCREENS, "time_trial", &words());
        let mut menu = Menu::new(definition);
        menu.offer(Action::PhotoMode, true);
        menu
    };
    click_is_confirm(&build, &skin());
}

/// HD's own table on HD's menu tree, with its AUDIO OPTIONS row: the same equality.
#[test]
fn a_click_on_an_hd_pause_row_does_what_confirm_does() {
    let words = crate::language::StringTable::from_xml(
        r#"<StringTable>
             <Entry ID="IG_PAUSE_GPAUSED" String="GAME PAUSED"></Entry>
             <Entry ID="IG_PAUSE_CONT" String="CONTINUE"></Entry>
             <Entry ID="OPT_GAME_OPT" String="GAME OPTIONS"></Entry>
             <Entry ID="FE_AUDIO_OPT" String="AUDIO OPTIONS"></Entry>
             <Entry ID="MSC_PHOTO_PHOTOMODE" String="PHOTO MODE"></Entry>
             <Entry ID="FE_PILOT_ASSIST" String="PILOT ASSIST"></Entry>
             <Entry ID="FE_GHOST" String="GHOST"></Entry>
             <Entry ID="FE_ON" String="ON"></Entry>
             <Entry ID="FE_OFF" String="OFF"></Entry>
             <Entry ID="ONL_VIEW_INV" String="VIEW INVITES"></Entry>
             <Entry ID="IG_PAUSE_REST" String="RESTART RACE"></Entry>
             <Entry ID="IG_PAUSE_QUIT" String="QUIT RACE"></Entry>
           </StringTable>"#,
    );
    let build = || {
        let mut definition = built_in_hd();
        let built = definition.open_on_pause_screen(
            oag_hd::TITLE.pause_menu.expect("HD authors pause screens"),
            "time_trial",
            &words,
        );
        assert!(built.unworded.is_empty(), "{:?}", built.unworded);
        let mut menu = Menu::new(definition);
        menu.offer(Action::PhotoMode, true);
        // Nine rows: the page is as tall as the disc's screen, not a scrolled list.
        menu.set_visible_rows(12);
        menu
    };
    let labels: Vec<String> = build()
        .page()
        .entries
        .iter()
        .map(|entry| entry.label().to_string())
        .collect();
    assert_eq!(
        labels,
        [
            "CONTINUE",
            "PILOT ASSIST",
            "GHOST",
            "GAME OPTIONS",
            "AUDIO OPTIONS",
            "PHOTO MODE",
            "VIEW INVITES",
            "RESTART RACE",
            "QUIT RACE"
        ]
    );
    let hd_skin = Skin::new(
        oag_hd::frontend::MENU_SKIN,
        oag_display::space::Space::HD,
        22.0,
    );
    click_is_confirm(&build, &hd_skin);
}

fn click_is_confirm(build: &dyn Fn() -> Menu, skin: &Skin) {
    use crate::menu::pointer::{self, Part, hit};
    use crate::pointer::Pointer;

    let rows = build().page().entries.len();
    let mut cursor_row = 0;
    for row in 0..rows {
        // An inert row has no region to click and the cursor never rests on it.
        if matches!(build().page().entries[row], Entry::Inert { .. }) {
            let regions = pointer::regions(&build(), skin, &Frame::default(), &measure);
            let rect = regions
                .iter()
                .find(|region| region.row == row)
                .map(|region| region.rect)
                .expect("the generic page still lays a region for it");
            let mut menu = build();
            let click = Pointer {
                at: Some((rect[0] + 1.0, rect[1] + 1.0)),
                moved: true,
                clicked: true,
                ..Pointer::default()
            };
            assert_eq!(
                menu.pointer(&click, &regions),
                [],
                "a click on an inert row does nothing"
            );
            assert_ne!(menu.selected(), row, "and the cursor does not land on it");
            continue;
        }
        let mut clicked = build();
        let regions = pointer::regions(&clicked, skin, &Frame::default(), &measure);
        let region = regions
            .iter()
            .find(|region| region.row == row && region.part == Part::Row)
            .unwrap_or_else(|| panic!("row {row} has a region"));
        let at = (region.rect[0] + 1.0, region.rect[1] + 1.0);
        assert_eq!(hit(&regions, at).map(|hit| hit.row), Some(row));
        let click = Pointer {
            at: Some(at),
            moved: true,
            clicked: true,
            ..Pointer::default()
        };
        let events = clicked.pointer(&click, &regions);

        let mut confirmed = build();
        for _ in 0..cursor_row {
            press(&mut confirmed, &[Button::Down]);
        }
        assert_eq!(confirmed.selected(), row, "the cursor skips inert rows");
        assert_eq!(events, press(&mut confirmed, &[Button::Cross]), "row {row}");
        cursor_row += 1;
        assert!(
            !events.is_empty() || ["options", "audio"].contains(&clicked.page().id.as_str()),
            "row {row} did something"
        );
    }
}

#[test]
fn an_audio_row_opens_the_audio_page_and_the_pause_page_is_a_column_not_a_strip() {
    const AUDIO: &PauseMenu = &PauseMenu {
        heading: "IG_PAUSE_GPAUSED",
        screens: &[PauseScreen {
            name: "Pause",
            rows: &[
                row("IG_PAUSE_CONT", Some(PauseAction::Resume)),
                row("FE_AUDIO_OPT", Some(PauseAction::Audio)),
                row("IG_PAUSE_QUIT", Some(PauseAction::Quit)),
            ],
        }],
        default_screen: "Pause",
        by_mode: &[],
        scrim_argb: 0xc000_0000,
        page_scrim_argb: None,
        layout: None,
        hud_under_scrim: false,
        song_line_under_scrim: true,
        offers_photo: false,
        music_list: None,
        music_list_ps2: None,
        origin: Origin::Chosen,
    };
    let words = crate::language::StringTable::from_xml(
        r#"<StringTable>
             <Entry ID="IG_PAUSE_GPAUSED" String="GAME PAUSED"></Entry>
             <Entry ID="IG_PAUSE_CONT" String="CONTINUE"></Entry>
             <Entry ID="FE_AUDIO_OPT" String="AUDIO OPTIONS"></Entry>
             <Entry ID="IG_PAUSE_QUIT" String="QUIT RACE"></Entry>
           </StringTable>"#,
    );
    let mut definition = built_in();
    let audio = definition
        .pages
        .iter()
        .position(|page| page.id == "audio")
        .expect("the AUDIO page");
    let built = definition.open_on_pause_screen(AUDIO, "single_race", &words);
    assert!(built.unbuilt.is_empty(), "{:?}", built.unbuilt);
    let page = definition.page(PAUSE_PAGE).expect("the pause page");
    assert!(
        matches!(page.entries[1], Entry::Submenu { target, .. } if target == audio),
        "AUDIO OPTIONS opens the AUDIO page"
    );
    let at = (definition.pages.iter())
        .position(|page| page.id == PAUSE_PAGE)
        .expect("the pause page");
    assert!(
        !Menu::new(definition.clone()).is_strip_page(at),
        "every row is navigation, and the disc authors this screen as a column on HD"
    );
}

fn hd_words() -> crate::language::StringTable {
    crate::language::StringTable::from_xml(
        r#"<StringTable>
             <Entry ID="IG_PAUSE_GPAUSED" String="GAME PAUSED"></Entry>
             <Entry ID="IG_PAUSE_CONT" String="CONTINUE"></Entry>
             <Entry ID="OPT_GAME_OPT" String="GAME OPTIONS"></Entry>
             <Entry ID="FE_AUDIO_OPT" String="AUDIO OPTIONS"></Entry>
             <Entry ID="MSC_PHOTO_PHOTOMODE" String="PHOTO MODE"></Entry>
             <Entry ID="FE_PILOT_ASSIST" String="PILOT ASSIST"></Entry>
             <Entry ID="FE_GHOST" String="GHOST"></Entry>
             <Entry ID="FE_ON" String="ON"></Entry>
             <Entry ID="FE_OFF" String="OFF"></Entry>
             <Entry ID="ONL_VIEW_INV" String="VIEW INVITES"></Entry>
             <Entry ID="IG_PAUSE_REST" String="RESTART RACE"></Entry>
             <Entry ID="IG_PAUSE_QUIT" String="QUIT RACE"></Entry>
           </StringTable>"#,
    )
}

fn on(menu: &Menu) -> &str {
    menu.page().entries[menu.selected()].label()
}

fn hd_pause_menu(mode: &str) -> Menu {
    let mut definition = built_in_hd();
    definition.open_on_pause_screen(
        oag_hd::TITLE.pause_menu.expect("HD authors pause screens"),
        mode,
        &hd_words(),
    );
    let mut menu = Menu::new(definition);
    menu.offer(Action::PhotoMode, true);
    menu
}

/// The two lists change the settings the CONTROLS and DISPLAY pages edit, in the order the disc
/// spells their entries, and the cursor never rests on the greyed VIEW INVITES row.
#[test]
fn the_pause_lists_edit_the_shared_settings_and_the_cursor_skips_the_inert_row() {
    let mut menu = hd_pause_menu("time_trial");
    press(&mut menu, &[Button::Down]);
    assert_eq!(on(&menu), "PILOT ASSIST");
    assert_eq!(
        press(&mut menu, &[Button::Right]),
        [MenuEvent::Changed {
            setting: "controls.pilot_assist".to_string(),
            value: Value::Text("off".to_string()),
        }],
        "ON is Extreme, the level HD flies with; the list opens on ON"
    );
    press(&mut menu, &[Button::Down]);
    assert_eq!(on(&menu), "GHOST");
    assert!(menu.seed("display.ghost_ship_visible", &Value::Text("on".to_string())));
    assert_eq!(
        press(&mut menu, &[Button::Right]),
        [MenuEvent::Changed {
            setting: "display.ghost_ship_visible".to_string(),
            value: Value::Text("off".to_string()),
        }]
    );

    let mut menu = hd_pause_menu("time_trial");
    let mut seen = Vec::new();
    for _ in 0..12 {
        seen.push(on(&menu).to_string());
        press(&mut menu, &[Button::Down]);
    }
    assert!(
        !seen.iter().any(|label| label == "VIEW INVITES"),
        "{seen:?}"
    );
    assert!(seen.iter().any(|label| label == "RESTART RACE"), "{seen:?}");
    let invites = menu
        .page()
        .entries
        .iter()
        .find(|entry| entry.label() == "VIEW INVITES")
        .expect("the row is drawn");
    assert!(menu.is_disabled(invites), "greyed");
}

/// A Zone race authors no PILOT ASSIST row; the other single-player screens do.
#[test]
fn zone_has_no_pilot_assist_list_and_the_default_screen_has_no_ghost_list() {
    let labels = |mode| -> Vec<String> {
        hd_pause_menu(mode)
            .page()
            .entries
            .iter()
            .map(|entry| entry.label().to_string())
            .collect()
    };
    assert!(!labels("zone").contains(&"PILOT ASSIST".to_string()));
    assert!(labels("single_race").contains(&"PILOT ASSIST".to_string()));
    assert!(!labels("single_race").contains(&"GHOST".to_string()));
    assert!(labels("speed_lap").contains(&"GHOST".to_string()));
}

/// A table of every word the rows of `tables` are labelled by, each saying its own id.
fn words_of(tables: &[&PauseMenu]) -> crate::language::StringTable {
    let entries: std::collections::BTreeSet<&str> = tables
        .iter()
        .flat_map(|table| {
            table
                .screens
                .iter()
                .flat_map(|screen| screen.rows.iter().map(|row| row.word))
                .chain([table.heading])
        })
        .collect();
    let xml: String = entries
        .iter()
        .map(|id| format!(r#"<Entry ID="{id}" String="{id}"></Entry>"#))
        .collect();
    crate::language::StringTable::from_xml(&format!("<StringTable>{xml}</StringTable>"))
}

/// The pause page's row ids for `table` in `mode`, in play (`as_authored` false) or as a compare
/// shot lists them.
fn page_ids(table: &PauseMenu, mode: &str, as_authored: bool) -> Vec<String> {
    let words = words_of(&[
        oag_pure::pause_menu::PAUSE_MENU,
        oag_pulse::pause_menu::PAUSE_MENU,
    ]);
    let mut definition = built_in();
    let built = if as_authored {
        definition.open_on_pause_screen_as_authored(table, mode, &words)
    } else {
        definition.open_on_pause_screen(table, mode, &words)
    };
    assert!(
        built.unworded.is_empty(),
        "{mode}: unworded {:?}",
        built.unworded
    );
    ids(&definition)
}

/// In play, Pure's pause lists what Pulse's does for the same mode, in the same order. Pure's own
/// rule for which modes may restart (Tournament may not) is the disc's and reads the same.
#[test]
fn pures_pause_rows_in_play_are_pulses_for_every_mode() {
    let pure = oag_pure::pause_menu::PAUSE_MENU;
    let pulse = oag_pulse::pause_menu::PAUSE_MENU;
    // Free Play is Pure's alone, and takes the default screen on Pulse.
    for mode in [
        "single_race",
        "time_trial",
        "zone",
        "tournament",
        "free_play",
    ] {
        assert_eq!(
            page_ids(pure, mode, false),
            page_ids(pulse, mode, false),
            "{mode}"
        );
    }
    assert_eq!(
        page_ids(pure, "single_race", false),
        [
            "pause_resume",
            "pause_options",
            PHOTO_ROW,
            "pause_restart",
            "pause_quit"
        ]
    );
    assert!(!page_ids(pure, "tournament", false).contains(&"pause_restart".to_string()));
}

/// A compare shot lists the rows the disc authors and no more: no options row and no photo row of
/// this build's.
#[test]
fn pures_pause_rows_for_a_compare_shot_are_the_discs() {
    let pure = oag_pure::pause_menu::PAUSE_MENU;
    for (mode, rows) in [
        (
            "single_race",
            &["pause_resume", "pause_restart", "pause_quit"][..],
        ),
        ("tournament", &["pause_resume", "pause_quit"][..]),
        (
            "free_play",
            &["pause_resume", "pause_restart", "pause_quit"][..],
        ),
    ] {
        assert_eq!(page_ids(pure, mode, true), rows, "{mode}");
    }
}

/// A pause opens with the cursor on the way back to the race, wherever the disc puts that row
/// (2048's continue tile is the last of its page).
#[test]
fn a_pause_screen_opens_on_its_resume_row() {
    const LAST: &PauseMenu = &PauseMenu {
        screens: &[PauseScreen {
            name: "Pause",
            rows: &[
                row("OPT_GAME_OPT", Some(PauseAction::Options)),
                row("IG_PAUSE_REST", Some(PauseAction::Restart)),
                row("IG_PAUSE_CONT", Some(PauseAction::Resume)),
            ],
        }],
        ..*SCREENS
    };
    let mut definition = built_in();
    definition.open_on_pause_screen(LAST, "time_trial", &words());
    let mut menu = Menu::new(definition);
    menu.offer(Action::PhotoMode, true);
    let page = menu.page();
    assert_eq!(page.id, PAUSE_PAGE);
    assert_eq!(
        page.meta[menu.selected()].id.as_deref(),
        Some(pause_row_id(PauseAction::Resume))
    );
}
