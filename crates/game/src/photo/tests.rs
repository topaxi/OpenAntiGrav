//! Photo mode's screen and files, with no GPU and no disc.

use super::*;
use oag_raceplay::photo::Pad;

fn words<'a>(say: &'a dyn Fn(&str) -> String, button: &'a dyn Fn(Button) -> String) -> Words<'a> {
    Words {
        say,
        button,
        roles: oag_ui::roles::Roles::DEFAULT,
        touch: false,
        mouse: false,
    }
}

fn texts(list: &[Draw]) -> Vec<String> {
    list.iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_mode_is_not_on_offer_in_a_split() {
    assert!(offered(1));
    assert!(!offered(2));
    assert!(!offered(4));
}

#[test]
fn the_race_does_not_tick_while_the_mode_is_open() {
    assert!(ticks(false));
    assert!(!ticks(true));
}

#[test]
fn a_second_shot_in_the_same_second_gets_a_name_of_its_own() {
    let dir = oag_testdata::scratch::dir("photo-name");
    let first = shot_path(&dir, "Wipeout Pulse", 1_700_000_000, &Default::default());
    assert_eq!(
        first.file_name().unwrap().to_str().unwrap(),
        "oag-wipeout-pulse-1700000000-1.png"
    );
    std::fs::write(&first, b"x").unwrap();
    let second = shot_path(&dir, "Wipeout Pulse", 1_700_000_000, &Default::default());
    assert_ne!(first, second);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A job that takes a while, then writes its file.
fn slow_write(writes: &mut writes::Writes, path: &std::path::Path) {
    writes.start(path.to_path_buf(), |path| {
        std::thread::sleep(std::time::Duration::from_millis(200));
        Ok(std::fs::write(path, b"x")?)
    });
}

#[test]
fn a_name_still_being_written_is_not_given_to_the_next_shot() {
    let dir = oag_testdata::scratch::dir("photo-name-held");
    let mut under_way = writes::Writes::default();
    let first = shot_path(&dir, "x", 1, &under_way);
    slow_write(&mut under_way, &first);
    assert!(!first.exists(), "the write is still under way");
    assert_ne!(shot_path(&dir, "x", 1, &under_way), first);
}

#[test]
fn leaving_the_game_waits_for_the_photos_being_written() {
    let dir = oag_testdata::scratch::dir("photo-drop");
    let path = dir.join("shot.png");
    let mut under_way = writes::Writes::default();
    slow_write(&mut under_way, &path);
    assert!(under_way.finished().is_empty(), "it has not ended yet");
    drop(under_way);
    assert!(path.exists(), "dropping the writes lost a photo");
}

#[test]
fn every_chip_has_a_rect_inside_the_grid_and_a_click_finds_it() {
    let grid = (483.0, 272.0);
    for chip in CHIPS {
        let [x, y, w, h] = chip_rect(chip, grid);
        assert!(x >= 0.0 && x + w <= grid.0 && y >= 0.0 && y + h <= grid.1);
        assert_eq!(chip_at(grid, (x + w / 2.0, y + h / 2.0), false), Some(chip));
    }
    assert_eq!(chip_at(grid, (240.0, 150.0), true), None);
}

#[test]
fn the_help_names_the_lens_and_the_hud_and_hiding_it_leaves_only_the_message() {
    let say = |id: &str| id.trim_start_matches("OAG_PHOTO_").to_string();
    let button = |b: Button| b.to_string().to_uppercase();
    let mut photo = Photo::new(0, true, None);
    let grid = (483.0, 272.0);
    let shown = texts(&draw_list(&photo, grid, &words(&say, &button), None, None));
    assert!(shown.contains(&"CAMERA: INTERNAL".to_string()), "{shown:?}");
    assert!(shown.contains(&"HUD: OFF".to_string()));
    let start = Pad {
        help: true,
        ..Pad::default()
    };
    // START shows the effects panel after the help, and hides both after that.
    photo.step(start, &[0]);
    photo.step(start, &[0]);
    assert!(!photo.help());
    assert!(draw_list(&photo, grid, &words(&say, &button), None, None).is_empty());
    let saved = draw_list(&photo, grid, &words(&say, &button), Some("SAVED"), None);
    assert_eq!(texts(&saved), ["SAVED"]);
}

#[test]
fn a_row_the_disc_words_takes_the_discs_text_and_one_it_does_not_keeps_ours() {
    let table = oag_ui::language::StringTable::from_xml(
        r#"<StringTable><Entry ID="MSC_PHOTO_PAN" String="Pan Camera"></Entry></StringTable>"#,
    );
    assert_eq!(
        disc_word(strings::PAN, &oag_title::photo::Strings::HD, &table).as_deref(),
        Some("PAN CAMERA")
    );
    assert_eq!(
        disc_word(strings::PAN, &oag_title::photo::Strings::NONE, &table),
        None,
        "a title with no word of its own"
    );
    assert_eq!(
        disc_word(strings::SHIP, &oag_title::photo::Strings::HD, &table),
        None,
        "the disc has the id but this table does not"
    );
    assert_eq!(
        disc_word(strings::TAKE, &oag_title::photo::Strings::HD, &table),
        None,
        "a chip with no disc row"
    );
}

#[test]
fn a_disc_row_marked_not_used_keeps_our_word() {
    let table = oag_ui::language::StringTable::from_xml(
        r#"<StringTable><Entry ID="ER_PHOTO_CAM" String="Not Used"></Entry></StringTable>"#,
    );
    assert_eq!(
        disc_word(strings::CAMERA, &oag_title::photo::Strings::PULSE, &table),
        None
    );
}

#[test]
fn the_effects_panel_lists_four_rows_and_two_more_with_depth_of_field_on() {
    let say = |id: &str| id.to_string();
    let button = |b: Button| b.to_string().to_uppercase();
    let grid = (483.0, 272.0);
    let mut photo = Photo::new(0, false, None);
    let help_only = texts(&draw_list(&photo, grid, &words(&say, &button), None, None));
    assert!(
        !help_only.contains(&"OAG_PHOTO_EXPOSURE".to_string()),
        "the panel is not up yet"
    );
    photo.toggle_panel();
    let shown = texts(&draw_list(&photo, grid, &words(&say, &button), None, None));
    for id in [
        "OAG_PHOTO_EXPOSURE",
        "OAG_PHOTO_SATURATION",
        "OAG_PHOTO_SPEED_BLUR",
        "OAG_PHOTO_DEPTH",
    ] {
        assert!(shown.contains(&id.to_string()), "{id} in {shown:?}");
    }
    assert!(
        shown.contains(&"33%".to_string()) && shown.contains(&"20%".to_string()),
        "{shown:?}"
    );
    assert!(!shown.contains(&"OAG_PHOTO_APERTURE".to_string()));
    photo
        .effects_mut()
        .select(oag_raceplay::photo::effects::Row::DepthOfField);
    photo.effects_mut().adjust(1);
    let shown = texts(&draw_list(&photo, grid, &words(&say, &button), None, None));
    assert!(
        shown.contains(&"OAG_PHOTO_APERTURE".to_string())
            && shown.contains(&"OAG_PHOTO_FOCUS".to_string())
    );
}

#[test]
fn a_click_on_the_panel_finds_its_row_and_its_arrows() {
    use oag_raceplay::photo::effects::Row;
    let grid = (483.0, 272.0);
    let mut photo = Photo::new(0, false, None);
    assert_eq!(
        row_at(&photo, grid, (400.0, 40.0)),
        None,
        "no panel, no rows"
    );
    photo.toggle_panel();
    for (index, &row) in photo.effects().rows().iter().enumerate() {
        let [x, y, w, h] = row_rect(index, grid);
        assert!(x >= 0.0 && x + w <= grid.0 && y + h <= grid.1);
        let mid = y + h / 2.0;
        assert_eq!(
            row_at(&photo, grid, (x + 8.0, mid)),
            Some(RowHit { row, step: 0 })
        );
        assert_eq!(
            row_at(&photo, grid, (x + w - 3.0, mid)),
            Some(RowHit { row, step: 1 })
        );
        assert_eq!(
            row_at(&photo, grid, (x + w - ARROW - VALUE - 3.0, mid)),
            Some(RowHit { row, step: -1 })
        );
    }
    assert_eq!(row_at(&photo, grid, (20.0, 150.0)), None);
    let _ = Row::Exposure;
}

#[test]
fn a_chip_whose_row_word_is_too_long_for_it_says_its_value_alone() {
    let say = |id: &str| match id {
        strings::CAMERA => "PHOTO CAMERA MODE".to_string(),
        strings::INTERNAL => "INTERNAL".to_string(),
        other => other.to_string(),
    };
    let button = |b: Button| b.to_string().to_uppercase();
    let photo = Photo::new(0, false, None);
    let shown = texts(&draw_list(
        &photo,
        (483.0, 272.0),
        &words(&say, &button),
        None,
        None,
    ));
    assert!(shown.contains(&"INTERNAL".to_string()), "{shown:?}");
    assert!(
        !shown.iter().any(|t| t.starts_with("PHOTO CAMERA MODE:")),
        "{shown:?}"
    );
}

#[test]
fn the_rewind_row_shows_the_race_clock() {
    assert_eq!(clock(0), "0:00.0");
    assert_eq!(clock(60), "0:01.0");
    assert_eq!(clock(90), "0:01.5");
    assert_eq!(clock(60 * 75 + 6), "1:15.1");
}

#[test]
fn a_shot_under_way_shows_its_progress_and_the_way_out_and_nothing_else() {
    let say = |id: &str| id.trim_start_matches("OAG_PHOTO_").to_string();
    let button = |b: Button| b.to_string().to_uppercase();
    let photo = Photo::new(0, false, None);
    let shown = texts(&draw_list(
        &photo,
        (483.0, 272.0),
        &words(&say, &button),
        None,
        Some((37, 120)),
    ));
    assert_eq!(
        shown,
        vec!["PROGRESS  37 / 120".to_string(), "ANY_INPUT".to_string()],
        "no chips and no help while the frames are drawn"
    );
}

/// The legend words the mouse's own controls only while the mouse spoke
/// last; the pad's wording stays otherwise.
#[test]
fn the_legend_words_the_mouse_only_while_it_spoke_last() {
    let say = |id: &str| id.to_string();
    let button = |b: Button| b.to_string().to_uppercase();
    let mut photo = Photo::new(0, true, None);
    let grid = (483.0, 272.0);
    for _ in 0..3 {
        photo.cycle_lens();
    }
    assert_eq!(photo.lens(), Lens::Free);
    let mut mouse_words = words(&say, &button);
    mouse_words.mouse = true;
    let shown = texts(&draw_list(&photo, grid, &mouse_words, None, None));
    assert!(
        shown.iter().any(|t| t.contains(strings::MOUSE_KEYS)),
        "{shown:?}"
    );
    assert!(
        !shown.iter().any(|t| t.contains(strings::FREE_KEYS)),
        "{shown:?}"
    );
    let shown = texts(&draw_list(&photo, grid, &words(&say, &button), None, None));
    assert!(
        shown.iter().any(|t| t.contains(strings::FREE_KEYS)),
        "{shown:?}"
    );
    photo.toggle_panel();
    let shown = texts(&draw_list(&photo, grid, &mouse_words, None, None));
    assert!(
        shown.iter().any(|t| t.contains(strings::PANEL_MOUSE_KEYS)),
        "{shown:?}"
    );
}

/// The legend names the buttons Back and the camera reset are on, handed in as the roles: the
/// PS2's `original` has the triangle leave and the circle reset.
#[test]
fn the_legend_names_the_buttons_the_roles_hand_it() {
    let say = |id: &str| id.trim_start_matches("OAG_PHOTO_").to_string();
    let button = |b: Button| b.to_string().to_uppercase();
    let draw = |roles| {
        let photo = Photo::new(0, true, None);
        let words = Words {
            say: &say,
            button: &button,
            roles,
            touch: false,
            mouse: false,
        };
        texts(&draw_list(&photo, (483.0, 272.0), &words, None, None))
    };
    let ps2 = draw(oag_ui::roles::Roles {
        back: Button::Triangle,
        help: Button::Circle,
    });
    assert!(ps2.iter().any(|t| t.contains("TRIANGLE BACK")), "{ps2:?}");
    assert!(ps2.iter().any(|t| t.contains("CIRCLE RESET")), "{ps2:?}");
    let psp = draw(oag_ui::roles::Roles::DEFAULT);
    assert!(psp.iter().any(|t| t.contains("CIRCLE BACK")), "{psp:?}");
    assert!(psp.iter().any(|t| t.contains("TRIANGLE RESET")), "{psp:?}");
}

fn legend(photo: &Photo, roles: oag_ui::roles::Roles) -> Vec<oag_ui::hints::Hint> {
    let say = |id: &str| id.to_string();
    let button = |button: Button| format!("{button:?}").to_uppercase();
    let words = Words {
        say: &say,
        button: &button,
        roles,
        touch: false,
        mouse: false,
    };
    legend_hints(photo, (483.0, 272.0), &words, false)
}

/// The legend's hints are the resolved Back and Help, so a title whose Back is the triangle (the
/// PS2's) has the triangle leave and the circle reset: fails if the legend names the circle.
#[test]
fn the_legend_hints_follow_the_resolved_back_and_help() {
    use oag_ui::hints::Press;
    let photo = Photo::new(0, false, None);
    let ps2 = oag_ui::roles::Roles {
        back: Button::Triangle,
        help: Button::Circle,
    };
    let presses = |roles| -> Vec<Press> { legend(&photo, roles).iter().map(|h| h.press).collect() };
    let psp = presses(oag_ui::roles::Roles::DEFAULT);
    assert!(psp.contains(&Press::Button(Button::Circle)));
    let ps2 = presses(ps2);
    assert!(ps2.contains(&Press::Button(Button::Triangle)));
    assert!(ps2.contains(&Press::Button(Button::Circle)));
    for button in [Button::Cross, Button::Select, Button::Square, Button::Start] {
        assert!(psp.contains(&Press::Button(button)), "{button:?}");
    }
    assert!(
        psp.contains(&Press::Button(Button::L)) && psp.contains(&Press::Button(Button::R)),
        "the ship change takes L and R"
    );
}

/// A hint sits over its words on the line the legend draws, at the legend's own scale.
#[test]
fn a_legend_hint_sits_over_its_words_on_the_line_drawn() {
    let photo = Photo::new(0, false, None);
    let say = |id: &str| id.to_string();
    let button = |button: Button| format!("{button:?}").to_uppercase();
    let words = words(&say, &button);
    let grid = (483.0, 272.0);
    let hints = legend_hints(&photo, grid, &words, false);
    let list = draw_list(&photo, grid, &words, None, None);
    let atlas = oag_ui::font::builtin();
    let cross = hints
        .iter()
        .find(|hint| hint.press == oag_ui::hints::Press::Button(Button::Cross))
        .expect("the cross hint");
    let line = list
        .iter()
        .find_map(|draw| match draw {
            Draw::Text { text, x, y, .. } if text.starts_with("CROSS ") => Some((*x, *y)),
            _ => None,
        })
        .expect("the first line of the legend");
    assert_eq!(cross.rect[0], line.0);
    assert_eq!(cross.rect[1], line.1);
    let width = oag_ui::font::measure(atlas, &format!("CROSS {}", strings::TAKE)) * SCALE;
    assert!((cross.rect[2] - width).abs() < 0.01);
    assert!(legend_hints(&photo, grid, &words, true).is_empty());
}

#[test]
fn only_a_page_cannot_write_a_shot() {
    assert!(writes_on(false));
    assert!(!writes_on(true));
}

#[test]
fn a_shot_the_gallery_took_leaves_no_copy_and_one_it_refused_stays() {
    use oag_mobile::export::Error;
    let dir = oag_testdata::scratch::dir("settle");
    let kept = dir.join("kept.png");
    let moved = dir.join("moved.png");
    std::fs::write(&kept, b"x").unwrap();
    std::fs::write(&moved, b"x").unwrap();
    assert_eq!(
        settle(&moved, Ok("content://media/1".into())),
        strings::GALLERY
    );
    assert!(
        !moved.exists(),
        "the files-directory copy is removed once the gallery has it"
    );
    assert_eq!(
        settle(&kept, Err(Error::System("no".into()))),
        strings::SAVED
    );
    assert_eq!(
        settle(&kept, Err(Error::Unsupported("old"))),
        strings::SAVED
    );
    assert!(
        kept.exists(),
        "a refused export keeps the shot where it was written"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A tap keeps its old meaning on an on/off row's body, taking the cursor; a
/// mouse click toggles it.
#[test]
fn a_tap_on_a_row_takes_the_cursor_and_a_mouse_click_toggles_it() {
    use oag_raceplay::photo::effects::{Effects, Row};
    let hit = RowHit {
        row: Row::DepthOfField,
        step: 0,
    };
    let mut effects = Effects::new();
    row_click(&mut effects, hit, true);
    assert_eq!(effects.selected(), Row::DepthOfField);
    assert_eq!(effects.value(Row::DepthOfField), 0, "a tap only selects");
    row_click(&mut effects, hit, false);
    assert_eq!(effects.value(Row::DepthOfField), 1);
    row_click(&mut effects, RowHit { step: -1, ..hit }, true);
    assert_eq!(effects.value(Row::DepthOfField), 0, "an arrow still steps");
}

#[test]
fn on_and_off_read_as_the_menus_do() {
    let mut table = oag_ui::strings::project_table(Some("German"));
    table.merge(
        [("FE_ON", "Ein"), ("FE_OFF", "Aus")]
            .map(|(id, text)| (id.to_string(), text.to_string()))
            .into_iter()
            .collect(),
    );
    let word = |id| disc_word(id, &oag_title::photo::Strings::NONE, &table);
    assert_eq!(word(strings::ON).as_deref(), Some("EIN"));
    assert_eq!(word(strings::OFF).as_deref(), Some("AUS"));
    let english = oag_ui::strings::project_table(None);
    assert_eq!(
        disc_word(strings::ON, &oag_title::photo::Strings::NONE, &english),
        None,
        "English keeps the screen's own word"
    );
}
