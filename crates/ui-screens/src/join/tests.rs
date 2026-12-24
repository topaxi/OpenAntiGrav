use super::*;
use oag_ui::menu::Frame;

fn skin() -> Skin {
    Skin::new(
        oag_pure::FRONT_END.menu.unwrap(),
        oag_display::space::Space::PSP,
        22.0,
    )
}

fn labels() -> Labels {
    Labels {
        title: "SPLIT SCREEN".into(),
        hint: "PRESS A BUTTON TO JOIN".into(),
        player: "PLAYER".into(),
        empty: "OPEN".into(),
        guest: None,
        keyboard: "KEYBOARD".into(),
        pad: "GAMEPAD".into(),
        settings: "ROOM SETTINGS".into(),
        max_players: "MAX PLAYERS".into(),
        laps: "LAPS".into(),
        barrel_rolls: "ROLLS".into(),
        pilot_assist: "ASSIST".into(),
        zone_target: "ZONE".into(),
        weapons: "WEAPONS".into(),
        start: "START".into(),
        back: "BACK".into(),
        ship: "TEAM".into(),
    }
}

fn screen(seated: usize) -> Join {
    let mut join = Join::new(labels(), 8);
    join.set_seats((0..seated).map(|n| format!("PAD {n}")).collect());
    join
}

/// The centre of row `index` in the grid the skin draws in.
fn centre(skin: &Skin, index: usize) -> (f32, f32) {
    let layout = Layout::new(skin);
    (
        layout.width / 2.0,
        layout.top + (index as f32 + 0.5) * layout.line,
    )
}

fn click(at: (f32, f32)) -> Pointer {
    Pointer {
        at: Some(at),
        moved: true,
        clicked: true,
        ..Pointer::default()
    }
}

#[test]
fn the_rows_are_the_seats_then_one_empty_seat_then_start_and_back() {
    assert_eq!(
        screen(0).rows(),
        [Row::Empty, Row::Start, Row::Back],
        "nobody yet"
    );
    assert_eq!(
        screen(2).rows(),
        [
            Row::Seat(0),
            Row::Seat(1),
            Row::Empty,
            Row::Start,
            Row::Back
        ]
    );
}

#[test]
fn a_full_grid_offers_no_empty_seat() {
    let rows = screen(8).rows();
    assert!(!rows.contains(&Row::Empty));
    assert_eq!(rows.len(), 10);
}

#[test]
fn a_click_on_the_empty_row_asks_the_keyboard_to_join() {
    let skin = skin();
    let mut join = screen(1);
    let events = join.pointer(&click(centre(&skin, 1)), &skin);
    assert!(events.contains(&Event::Join), "{events:?}");
}

#[test]
fn a_click_on_a_taken_seat_leaves_it() {
    let skin = skin();
    let mut join = screen(3);
    let events = join.pointer(&click(centre(&skin, 1)), &skin);
    assert!(events.contains(&Event::Leave(1)), "{events:?}");
}

#[test]
fn start_answers_only_with_somebody_seated() {
    let skin = skin();
    let mut nobody = screen(0);
    let at = centre(&skin, 1);
    assert!(!nobody.pointer(&click(at), &skin).contains(&Event::Start));

    let mut two = screen(2);
    let at = centre(&skin, 3);
    assert!(two.pointer(&click(at), &skin).contains(&Event::Start));
}

#[test]
fn back_is_a_click_on_back_or_the_secondary_button() {
    let skin = skin();
    let mut join = screen(1);
    let at = centre(&skin, 3);
    assert!(join.pointer(&click(at), &skin).contains(&Event::Back));
    let secondary = Pointer {
        back: true,
        ..Pointer::default()
    };
    assert_eq!(join.pointer(&secondary, &skin), [Event::Back]);
}

#[test]
fn hover_follows_a_move_and_an_idle_pointer_does_nothing() {
    let skin = skin();
    let mut join = screen(1);
    assert!(join.pointer(&Pointer::default(), &skin).is_empty());
    let at = centre(&skin, 2);
    let moved = Pointer {
        at: Some(at),
        moved: true,
        ..Pointer::default()
    };
    assert_eq!(join.pointer(&moved, &skin), [Event::Moved]);
    assert_eq!(join.hover(), Some(Row::Start));
}

#[test]
fn the_body_names_every_seat_and_its_device() {
    let join = screen(2);
    let texts: Vec<String> = join
        .body(&skin(), &Frame::default())
        .into_iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    for want in [
        "PLAYER 1", "PAD 0", "PLAYER 2", "PAD 1", "PLAYER 3", "OPEN", "START",
    ] {
        assert!(
            texts.iter().any(|t| t == want),
            "{want} missing in {texts:?}"
        );
    }
}

fn right_aligned_x(join: &Join, skin: &Skin) -> f32 {
    join.body(skin, &Frame::default())
        .into_iter()
        .find_map(|draw| match draw {
            Draw::Text {
                x,
                align: Align::Right,
                ..
            } => Some(x),
            _ => None,
        })
        .expect("a seated row has a device column")
}

fn hd_skin() -> Skin {
    Skin::new(
        oag_hd::frontend::FRONT_END.menu.unwrap(),
        oag_display::space::Space::HD,
        33.0,
    )
}

fn block_frame() -> Frame {
    let placed = |x: u32, width: u32, height: u32| oag_ui::frontend::Placed {
        x,
        y: 0,
        width,
        height,
        quad_extent: None,
        quad_centre: None,
        blend: None,
        scale: [1.0, 1.0],
    };
    Frame {
        ink: Some([0.4, 0.4, 0.4, 1.0]),
        tab_selected: Some([0.54, 0.75, 0.79, 1.0]),
        blocks: Some(oag_ui::menu::block::BlockArt {
            frame: placed(0, 64, 64),
            fill_alpha: 110.0 / 255.0,
            solid_alpha: 1.0,
            cursor: None,
            arrow: None,
            marker: None,
            fury: false,
        }),
        ..Frame::default()
    }
}

/// HD's rows used to be mirrored off the strip's column (800 on a 1920 grid) with the title's
/// margin at 194, which left 320 units between a name and its seat's device, so "PLAYER 1"
/// and a pad's name drew over each other. The rows now take HD's own `<List>` geometry. Omega's
/// skin carries HD's numbers to the digit (`oag_omega::frontend::MENU_SKIN`).
#[test]
fn on_hds_grid_the_device_column_clears_the_player_names() {
    let skin = hd_skin();
    let layout = Layout::new(&skin);
    let list = skin.list().unwrap();
    assert!(
        (layout.text_x - list.x).abs() > 1.0,
        "the label is inside its block"
    );
    // "XBOX 360 CONTROLLER" at the list's own text scale is about 350 units.
    assert!(layout.right_x - layout.text_x > 700.0);
    assert!(
        layout.right_x < layout.width - 194.0,
        "inside the title's margin"
    );
    assert!((layout.line - list.pitch).abs() < f32::EPSILON);
}

/// A label and a value block per row, except BACK which has no value; and the same title with
/// a frame that has no block art (or a PSP title) draws none.
#[test]
fn a_title_that_draws_blocks_boxes_its_rows_and_a_bare_one_does_not() {
    let hd = hd_skin();
    let join = screen(2);
    assert!(join.blocks(&hd, &Frame::default()).is_empty());
    let with = join.blocks(&hd, &block_frame());
    // 2 seats + empty + START + BACK = 5 rows, 3 of them with a value block (START and BACK are buttons).
    let plain = {
        let mut one = Vec::new();
        let frame = block_frame();
        let art = frame.blocks.unwrap();
        let block = oag_ui::menu::block::Block {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 40.0,
            color: [1.0; 4],
            landing: false,
        };
        oag_ui::menu::block::draw(&block, &art, (1.0, 1.0), &mut one);
        one.len()
    };
    assert_eq!(
        with.len(),
        plain * 8,
        "{} draws for eight blocks",
        with.len()
    );
    assert!(
        screen(2).blocks(&skin(), &block_frame()).is_empty(),
        "no list on a PSP skin"
    );
}

/// The PSP titles' rows and title share a margin, so mirroring it is what it always was.
#[test]
fn on_the_psp_grid_the_device_column_is_where_it_was() {
    let skin = skin();
    let (width, _) = skin.space().size;
    assert!((right_aligned_x(&screen(1), &skin) - (width - skin.menu_x())).abs() < f32::EPSILON);
}

/// Where the race box authored the head count, START waits for every seat: a click on it
/// with one of two seated does nothing, and with both it starts.
#[test]
fn start_waits_for_every_seat_when_the_head_count_is_authored() {
    let skin = skin();
    let two = |seated: usize| {
        let mut join = Join::new(labels(), 2).requiring(2);
        join.set_seats((0..seated).map(|n| format!("PAD {n}")).collect());
        join
    };
    let mut one = two(1);
    assert!(!one.can_start());
    let start = one
        .rows()
        .iter()
        .position(|row| *row == Row::Start)
        .unwrap();
    assert!(
        !one.pointer(&click(centre(&skin, start)), &skin)
            .contains(&Event::Start),
        "one of two is not a race"
    );
    let mut both = two(2);
    assert!(both.can_start());
    assert_eq!(
        both.rows(),
        [Row::Seat(0), Row::Seat(1), Row::Start, Row::Back]
    );
    let start = both
        .rows()
        .iter()
        .position(|row| *row == Row::Start)
        .unwrap();
    assert!(
        both.pointer(&click(centre(&skin, start)), &skin)
            .contains(&Event::Start)
    );
    // The generic screen is unchanged: one seat is enough.
    assert!(screen(1).can_start());
    assert!(!screen(0).can_start());
}

/// START and BACK are buttons: START used to draw the head count beside it, which read as a
/// stray number. The seats still say which device holds them.
#[test]
fn a_button_row_shows_no_value() {
    let skin = skin();
    let texts: Vec<(String, Align)> = screen(2)
        .body(&skin, &Frame::default())
        .into_iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, align, .. } => Some((text, align)),
            _ => None,
        })
        .collect();
    let rights: Vec<&str> = texts
        .iter()
        .filter(|(_, align)| *align == Align::Right)
        .map(|(text, _)| text.as_str())
        .collect();
    assert_eq!(
        rights,
        ["PAD 0", "PAD 1", "OPEN"],
        "no value beside START or BACK"
    );
}

/// LAN's host list is this screen as a list: no START row, a row says what the caller named it
/// rather than "PLAYER n", a confirm on a host answers with its index, and the cursor a pad
/// moves is the highlight the pointer sets.
#[test]
fn a_list_has_no_start_names_its_own_rows_and_answers_a_confirm_with_the_index() {
    let mut list = Join::new(labels(), 8).as_list();
    list.set_seats(vec!["VINETA K".into(), "PHANTOM".into()]);
    list.set_row_labels(vec!["ADA".into(), "BOB".into()]);
    assert_eq!(
        list.rows(),
        [Row::Seat(0), Row::Seat(1), Row::Empty, Row::Back],
        "hosts, the typed address, back; never START"
    );
    let skin = skin();
    let frame = Frame::default();
    let text: Vec<String> = list
        .body(&skin, &frame)
        .into_iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert!(
        text.contains(&"ADA".to_string()) && text.contains(&"BOB".to_string()),
        "{text:?}"
    );
    assert!(!text.iter().any(|t| t.starts_with("PLAYER")), "{text:?}");
    assert_eq!(
        list.confirm(),
        Some(Event::Leave(0)),
        "it opens on the first host"
    );
    list.step(1);
    assert_eq!(list.confirm(), Some(Event::Leave(1)), "the second host");
    list.step(1);
    assert_eq!(list.confirm(), Some(Event::Join), "the typed address");
    list.step(1);
    assert_eq!(list.confirm(), Some(Event::Back));
    list.step(1);
    assert_eq!(list.confirm(), Some(Event::Leave(0)), "it wraps");
    list.step(-1);
    assert_eq!(list.confirm(), Some(Event::Back), "and wraps the other way");
    // The click on a host is the same answer as a confirm on it.
    let mut pointer = click(centre(&skin, 1));
    pointer.back = false;
    assert_eq!(list.pointer(&pointer, &skin).last(), Some(&Event::Leave(1)));
}

/// A list row with a note is dimmed, cannot be chosen by a confirm or a click, and its note
/// replaces the hint while the cursor is on it.
#[test]
fn a_row_with_a_note_is_dimmed_unselectable_and_says_why() {
    let mut list = Join::new(labels(), 8).as_list();
    list.set_seats(vec!["OK".into(), "NO".into()]);
    list.set_notes(
        vec![Some("TRACK".into()), Some("DIFFERENT VERSION".into())],
        vec![false, true],
    );
    let skin = skin();
    let said = |list: &Join| -> Vec<String> {
        list.body(&skin, &Frame::default())
            .into_iter()
            .filter_map(|draw| match draw {
                Draw::Text { text, .. } => Some(text),
                _ => None,
            })
            .collect()
    };
    assert!(
        said(&list).contains(&"TRACK".to_string()),
        "a joinable row says its own line too"
    );
    assert_eq!(list.confirm(), Some(Event::Leave(0)));
    list.step(1);
    assert_eq!(list.confirm(), None, "the dimmed row answers nothing");
    assert!(
        said(&list).contains(&"DIFFERENT VERSION".to_string()),
        "the note is the hint"
    );
    assert_eq!(
        list.pointer(&click(centre(&skin, 1)), &skin).last(),
        None,
        "nor does a click"
    );
    list.step(-1);
    assert!(said(&list).contains(&"TRACK".to_string()));
    list.step(-1);
    assert!(
        said(&list).contains(&"PRESS A BUTTON TO JOIN".to_string()),
        "on BACK the hint comes back"
    );
}

#[test]
fn a_room_on_the_network_never_asks_the_second_seat_to_press_start() {
    // HD and Omega author "PLAYER 2 PRESS START TO JOIN" for local split screen; a room's
    // empty seat is somebody still to arrive over the network.
    let strings = oag_ui::language::StringTable::from_xml(
        r#"<Strings><Entry ID="FE_GUEST_JOIN" String="Player 2 press start to join"></Entry></Strings>"#,
    );
    assert!(
        Labels::read(&strings).guest.is_some(),
        "the premise: the disc authors one"
    );
    assert_eq!(Labels::read_online_room(&strings).guest, None);
    assert_eq!(Labels::read_lan_lobby(&strings).guest, None);
}

#[test]
fn only_the_room_owner_has_the_settings_and_max_players_rows() {
    let mut join = screen(2);
    assert_eq!(
        join.rows(),
        [
            Row::Seat(0),
            Row::Seat(1),
            Row::Empty,
            Row::Start,
            Row::Back
        ],
        "a guest sees neither"
    );
    join.set_owner(Some(6));
    assert_eq!(
        join.rows(),
        [
            Row::Seat(0),
            Row::Seat(1),
            Row::Empty,
            Row::Settings,
            Row::MaxPlayers,
            Row::Start,
            Row::Back
        ]
    );
    join.set_owner(None);
    assert_eq!(join.rows().len(), 5);
}

#[test]
fn the_owners_rows_answer_the_pad_and_the_pointer_alike() {
    let skin = skin();
    let mut join = screen(2);
    join.set_owner(Some(6));
    // Pad: step up onto each of them from START, where a room's owner opens.
    assert_eq!(join.hover(), Some(Row::Start));
    join.step(-1);
    join.step(-1);
    assert_eq!(join.hover(), Some(Row::Settings));
    assert_eq!(join.confirm(), Some(Event::Settings));
    assert_eq!(
        join.adjust(1),
        None,
        "left and right do nothing on ROOM SETTINGS"
    );
    join.step(1);
    assert_eq!(join.hover(), Some(Row::MaxPlayers));
    assert_eq!(join.confirm(), Some(Event::MaxPlayers(1)));
    assert_eq!(join.adjust(-1), Some(Event::MaxPlayers(-1)));
    // Pointer: the same rows by a click, on the rows as this screen draws them.
    let mut join = screen(2);
    join.set_owner(Some(6));
    let layout = join.layout(&skin);
    let row = |index: usize| {
        (
            layout.width / 2.0,
            layout.top + (index as f32 + 0.5) * layout.line,
        )
    };
    assert_eq!(
        join.pointer(&click(row(3)), &skin),
        [Event::Moved, Event::Settings]
    );
    assert_eq!(
        join.pointer(&click(row(4)), &skin),
        [Event::Moved, Event::MaxPlayers(1)]
    );
}

/// A click on each settings row, on the rows as this screen draws them, answers that setting.
#[test]
fn a_click_on_a_settings_row_steps_that_setting() {
    let skin = skin();
    let mut join = screen(2);
    join.set_owner(Some(6));
    join.set_settings(vec![
        (Setting::Laps, "3".into()),
        (Setting::Weapons, "ON".into()),
        (Setting::BarrelRolls, "ON".into()),
        (Setting::PilotAssist, "ON".into()),
        (Setting::ZoneTarget, "30".into()),
    ]);
    let layout = join.layout(&skin);
    for setting in [
        Setting::Laps,
        Setting::Weapons,
        Setting::BarrelRolls,
        Setting::PilotAssist,
        Setting::ZoneTarget,
    ] {
        let index = join
            .rows()
            .iter()
            .position(|row| *row == Row::Setting(setting))
            .expect("the row is there");
        let at = (
            layout.width / 2.0,
            layout.top + (index as f32 + 0.5) * layout.line,
        );
        assert_eq!(
            join.pointer(&click(at), &skin),
            [Event::Moved, Event::Setting(setting, 1)],
            "{setting:?}"
        );
    }
}

#[test]
fn a_rooms_size_is_how_many_seats_the_grid_has() {
    let mut join = screen(2);
    join.set_capacity(2);
    assert_eq!(
        join.rows(),
        [Row::Seat(0), Row::Seat(1), Row::Start, Row::Back],
        "full: no empty seat"
    );
    join.set_capacity(4);
    assert!(join.rows().contains(&Row::Empty));
}

#[test]
fn the_owner_of_a_full_room_still_sees_and_can_click_start_and_back() {
    // Twelve rows (eight seats, ROOM SETTINGS, MAX PLAYERS, START, BACK) ran off the picture
    // at the usual pitch on both PSP titles.
    for menu in [
        oag_pulse::FRONT_END.menu.unwrap(),
        oag_pure::FRONT_END.menu.unwrap(),
    ] {
        let skin = Skin::new(menu, oag_display::space::Space::PSP, 22.0);
        let mut join = Join::new(labels(), 8);
        join.set_seats((0..8).map(|n| format!("P{n}")).collect());
        join.set_owner(Some(8));
        assert_eq!(join.rows().len(), 12);
        let layout = join.layout(&skin);
        let (_, height) = skin.space().size;
        let last = layout.top + 12.0 * layout.line;
        assert!(last <= height * 0.85, "the rows end at {last} of {height}");
        // The same layout answers the pointer: a click on the drawn BACK row is BACK.
        let at = (layout.width / 2.0, layout.top + 11.5 * layout.line);
        let events = join.pointer(&click(at), &skin);
        assert!(events.contains(&Event::Back), "{events:?}");
        // A screen with few rows keeps the skin's own pitch.
        let few = screen(2);
        assert_eq!(few.layout(&skin).line, Layout::new(&skin).line);
    }
}

#[test]
fn the_settings_rows_are_the_owners_and_come_and_go_with_the_mode() {
    let mut join = screen(2);
    join.set_owner(Some(8));
    assert!(!join.rows().contains(&Row::Setting(Setting::Laps)));
    join.set_settings(vec![
        (Setting::Laps, "OWN".into()),
        (Setting::BarrelRolls, "ON".into()),
    ]);
    let rows = join.rows();
    let at = rows
        .iter()
        .position(|r| *r == Row::Setting(Setting::Laps))
        .expect("laps row");
    assert_eq!(rows[at - 1], Row::MaxPlayers, "right under MAX PLAYERS");
    assert_eq!(
        rows[at + 1],
        Row::Setting(Setting::BarrelRolls),
        "in the order given"
    );
    join.step(1);
    while join.hover() != Some(Row::Setting(Setting::BarrelRolls)) {
        join.step(1);
    }
    assert_eq!(
        join.confirm(),
        Some(Event::Setting(Setting::BarrelRolls, 1))
    );
    assert_eq!(
        join.adjust(-1),
        Some(Event::Setting(Setting::BarrelRolls, -1))
    );
    join.set_settings(Vec::new());
    assert!(!join.rows().contains(&Row::Setting(Setting::BarrelRolls)));
    assert_eq!(
        join.hover(),
        Some(Row::Start),
        "the cursor was on the row that went, and is where a fresh screen puts it"
    );
}

/// The Weapons row answers the pad's confirm and right, and the pointer, with the same event.
#[test]
fn the_weapons_row_answers_the_pad_and_the_pointer_alike() {
    let skin = skin();
    let mut join = screen(2);
    join.set_owner(Some(6));
    join.set_settings(vec![(Setting::Weapons, "ON".into())]);
    let index = join
        .rows()
        .iter()
        .position(|row| *row == Row::Setting(Setting::Weapons))
        .expect("the row is there");
    // Pad: walk down onto it, then right and confirm both step it forwards.
    while join.hover() != Some(join.rows()[index]) {
        join.step(1);
    }
    assert_eq!(join.hover(), Some(Row::Setting(Setting::Weapons)));
    assert_eq!(join.confirm(), Some(Event::Setting(Setting::Weapons, 1)));
    assert_eq!(join.adjust(1), Some(Event::Setting(Setting::Weapons, 1)));
    assert_eq!(join.adjust(-1), Some(Event::Setting(Setting::Weapons, -1)));
    // Pointer, on a screen whose cursor is elsewhere: a click on the row as it is drawn.
    let mut join = screen(2);
    join.set_owner(Some(6));
    join.set_settings(vec![(Setting::Weapons, "ON".into())]);
    let layout = join.layout(&skin);
    let at = (
        layout.width / 2.0,
        layout.top + (index as f32 + 0.5) * layout.line,
    );
    assert_eq!(
        join.pointer(&click(at), &skin),
        [Event::Moved, Event::Setting(Setting::Weapons, 1)]
    );
}

/// A line too long for one goes under the rows and wraps inside them; a short one stays where
/// it was. Both kinds of a mod line together are the longest a row says.
#[test]
fn a_long_note_wraps_under_the_rows() {
    let skin = skin();
    let frame = Frame::default();
    let hint_of = |note: &str| {
        let mut screen = Join::new(labels(), 4).as_list();
        screen.set_seats(vec!["WIPEOUT PULSE (1/8)".into()]);
        screen.set_notes(vec![Some(note.into())], vec![false]);
        let layout = screen.layout(&skin);
        let text = screen
            .body(&skin, &frame)
            .into_iter()
            .find_map(|draw| match draw {
                Draw::Text {
                    text,
                    y,
                    wrap_width,
                    ..
                } if text == note => Some((y, wrap_width)),
                _ => None,
            })
            .expect("the note is drawn");
        (text, layout.top, layout.right_x - layout.text_x)
    };
    let ((y, wrap), top, _) = hint_of("A SHORT LINE");
    assert!(y < top && wrap.is_none(), "{y} {wrap:?}");
    let long = "YOU HAVE ANOTHER VERSION OF: REBALANCE (OAG.REBALANCE) 1.0.0 \
                YOU LACK THE MOD: SLIPSTREAM (OAG.SLIPSTREAM)";
    let ((y, wrap), top, width) = hint_of(long);
    assert!(y > top, "under the rows: {y} {top}");
    assert_eq!(wrap, Some(width));
}

/// A long line of its own wraps inside the rows, and the hint under it starts below its last
/// line.
#[test]
fn a_long_footnote_wraps_and_the_hint_stays_under_it() {
    let skin = skin();
    let note = "PLAYER-HOSTED: RUN BY A PLAYER, NOT THE SERVER - UNOFFICIAL";
    let hint = "NOT JOINABLE: FULL, STARTED, OR NOT YOUR TITLE, BUILD OR MODS";
    let drawn_at = |footnote: &str| {
        let mut screen = Join::new(labels(), 4).as_list();
        screen.set_seats(vec!["WIPEOUT PULSE (1/8)".into()]);
        screen.set_notes(vec![Some(hint.into())], vec![false]);
        screen.set_footnote(Some(footnote.into()));
        let layout = screen.layout(&skin);
        let of = |wanted: &str| {
            screen
                .body(&skin, &Frame::default())
                .into_iter()
                .find_map(|draw| match draw {
                    Draw::Text {
                        text,
                        y,
                        wrap_width,
                        ..
                    } if text == wanted => Some((y, wrap_width)),
                    _ => None,
                })
                .expect("the line is drawn")
        };
        (
            of(footnote),
            of(hint),
            layout.line,
            layout.right_x - layout.text_x,
        )
    };
    let ((under, wrap), (below, _), line, width) = drawn_at(note);
    assert_eq!(wrap, Some(width));
    assert!(
        below - under >= 2.0 * FOOTNOTE_ROWS * line - 0.01,
        "{under} {below}"
    );
}

#[test]
fn a_screen_of_actions_says_why_under_its_rows_with_the_cursor_on_the_first() {
    let join = Join::new(labels(), 0).with_actions(vec!["TRY AGAIN".into(), "CHANGE".into()]);
    assert_eq!(join.rows(), [Row::Action(0), Row::Action(1), Row::Back]);
    assert_eq!(join.confirm(), Some(Event::Action(0)));
    let drawn = join.body(&skin(), &Frame::default());
    let y_of = |text: &str| {
        drawn
            .iter()
            .find_map(|draw| match draw {
                Draw::Text { text: said, y, .. } if said == text => Some(*y),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{text} is not drawn"))
    };
    assert!(y_of("PRESS A BUTTON TO JOIN") > y_of("BACK"));
}

#[test]
fn a_blocked_title_says_why_at_the_rows_own_size() {
    let join = Join::new(labels(), 0).with_actions(vec!["TRY AGAIN".into()]);
    let scales = |skin: &Skin| {
        let drawn = join.body(skin, &block_frame());
        let of = |said: &str| {
            drawn
                .iter()
                .find_map(|draw| match draw {
                    Draw::Text { text, scale, .. } if text == said => Some(*scale),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{said} is not drawn"))
        };
        (of("PRESS A BUTTON TO JOIN"), of("TRY AGAIN"))
    };
    let (why, row) = scales(&hd_skin());
    assert!((why - row).abs() < f32::EPSILON, "HD: {why} against {row}");
    let (why, row) = scales(&skin());
    assert!(
        why < row,
        "a bare title keeps the reason apart from its rows"
    );
}

/// A screen opens with a row a confirm answers already highlighted, and keeps it off dimmed
/// rows and off BACK as its rows arrive.
#[test]
fn a_screen_opens_on_its_first_usable_row() {
    let mut list = Join::new(labels(), 16).as_list();
    assert_eq!(list.hover(), Some(Row::Empty), "no games yet: make one");
    list.set_seats(vec!["a".into(), "b".into()]);
    assert_eq!(list.hover(), Some(Row::Seat(0)));
    list.set_notes(vec![Some("full".into()), None], vec![true, false]);
    assert_eq!(
        list.hover(),
        Some(Row::Seat(1)),
        "a dimmed row is passed over"
    );
    assert_eq!(list.confirm(), Some(Event::Leave(1)));
    list.step(-1);
    assert_eq!(
        list.hover(),
        Some(Row::Seat(0)),
        "the pad still walks onto it"
    );
    assert_eq!(list.confirm(), None);
    list.set_seats(Vec::new());
    assert_eq!(list.hover(), Some(Row::Empty), "back in range");
    let notice = Join::new(labels(), 0)
        .as_list()
        .with_message("THE LOBBY CLOSED".into());
    assert_eq!(notice.hover(), Some(Row::Back), "read and left");
    assert_eq!(notice.confirm(), Some(Event::Back));
    let waiting = Join::new(labels(), 0).as_list();
    assert_eq!(
        waiting.hover(),
        None,
        "only the way out: a press cancels nothing"
    );
    assert_eq!(waiting.confirm(), None);
    let couch = Join::new(labels(), 8).without_cursor();
    assert_eq!(couch.hover(), None);
    assert_eq!(couch.confirm(), None);
}

/// The footnote is a line of its own between the last row and the hint, and with every seat
/// taken everything still ends above the footer.
#[test]
fn a_footnote_covers_no_row_and_no_hint() {
    let long = "A HINT TOO LONG FOR ONE LINE OF THE WIDEST FACE THIS SCREEN IS SET IN";
    for skin in [skin(), hd_skin()] {
        for hint in ["A SHORT LINE", long] {
            for seated in 0..=8 {
                let mut join = screen(seated);
                join.set_hint(hint.into());
                let without = join.body(&skin, &Frame::default()).len();
                join.set_footnote(Some("HD ONLY".into()));
                let drawn = join.body(&skin, &Frame::default());
                assert_eq!(drawn.len(), without + 1);
                let y_of = |said: &str| {
                    drawn.iter().find_map(|draw| match draw {
                        Draw::Text { y, text, .. } if text == said => Some(*y),
                        _ => None,
                    })
                };
                let layout = join.layout(&skin);
                let (note, hint_y) = (y_of("HD ONLY").unwrap(), y_of(hint).unwrap());
                let back = y_of("BACK").unwrap();
                assert!(note >= back + layout.line * 0.6, "{seated}: on BACK");
                assert!(
                    hint_y >= note + layout.line * 0.6 || hint_y < layout.top,
                    "{seated}: on the hint"
                );
                assert!(
                    note.max(hint_y) < skin.space().size.1 * 0.84,
                    "{seated}: on the footer"
                );
            }
        }
    }
}

/// Pure's frame: a rule close under the title and a footer that starts above the usual row limit.
/// A full room keeps its status line under the one, and its rows and footnote above the other.
#[test]
fn a_full_room_keeps_between_the_frames_rules() {
    // Pure's own face height, so the full room closes up without reaching its smallest.
    let mut skin = Skin::new(
        oag_pure::FRONT_END.menu.unwrap(),
        oag_display::space::Space::PSP,
        15.0,
    );
    let fill = |rect| Draw::Fill {
        rect,
        color: [1.0; 4],
    };
    skin.set_chrome(&Frame {
        marks: vec![
            fill([21.0, 38.0, 448.0, 2.0]),
            Draw::Sprite {
                rect: [28.0, 215.0, 8.0, 1.0],
                uv: [0.0, 0.0, 8.0, 1.0],
                color: [1.0; 4],
            },
        ],
        ..Frame::default()
    });
    let mut join = screen(8);
    join.set_owner(Some(8));
    join.set_footnote(Some("TRACK / CLASS / MODE".into()));
    let layout = join.layout(&skin);
    let end = layout.top + (join.rows().len() as f32 + FOOTNOTE_ROWS) * layout.line;
    assert!(end <= 215.0, "rows and footnote end at {end}");
    assert!(
        layout.top - layout.line * 0.5 >= 40.0,
        "{}",
        layout.top - layout.line * 0.5
    );
}

/// An online room's owner with the grid full: every row the screen can have.
fn full_room() -> Join {
    let mut join = screen(8);
    join.set_owner(Some(8));
    join.set_settings(
        [
            Setting::Laps,
            Setting::BarrelRolls,
            Setting::PilotAssist,
            Setting::Weapons,
        ]
        .map(|setting| (setting, "ON".to_string()))
        .to_vec(),
    );
    join
}

/// 7 mm on a 6.2 inch 2340x1080 phone held in landscape, whose picture is 66 mm high, as a
/// share of the height, allowing for HD's menus drawn at nine tenths of the grid.
const FINGER: f32 = 7.0 / 66.0 / 0.9;

fn drag(rows_up: f32, layout: &Layout) -> Pointer {
    Pointer {
        drag: (0.0, -rows_up * layout.line),
        ..Pointer::default()
    }
}

/// A finger's whole drag of `rows_up` rows, held still before it lifts so nothing coasts.
fn swipe(join: &mut Join, skin: &Skin, rows_up: f32) {
    let layout = join.layout(skin);
    join.pointer(
        &Pointer {
            pressed: true,
            ..Pointer::default()
        },
        skin,
    );
    join.pointer(&drag(rows_up, &layout), skin);
    for _ in 0..10 {
        join.pointer(&Pointer::default(), skin);
    }
    join.pointer(
        &Pointer {
            released: true,
            ..Pointer::default()
        },
        skin,
    );
    for _ in 0..120 {
        join.pointer(&Pointer::default(), skin);
    }
}

/// The middle of line `line`, on the left or right half.
fn on_line(layout: &Layout, line: usize, right: bool) -> (f32, f32) {
    (
        layout.width * if right { 0.6 } else { 0.25 },
        layout.top + (line as f32 + 0.5) * layout.line,
    )
}

#[test]
fn a_fingers_rows_are_a_finger_tall_and_every_one_is_reached_and_tapped() {
    for mut skin in [skin(), hd_skin()] {
        skin.set_touch_rows(true);
        let height = skin.space().size.1;
        let mut join = full_room();
        let rows = join.rows();
        let layout = join.layout(&skin);
        assert!(
            layout.line >= height * FINGER,
            "{} of {height}",
            layout.line
        );
        assert_eq!(layout.pinned, 2, "START and BACK share the last line");
        assert_eq!(layout.first, 0, "a room opens on its seats");
        assert!(layout.top + layout.lines(rows.len()) as f32 * layout.line <= height * 0.84);
        let last = layout.lines(rows.len()) - 1;
        let start = join.pointer(&click(on_line(&layout, last, false)), &skin);
        assert!(start.contains(&Event::Start), "{start:?}");
        let back = join.pointer(&click(on_line(&layout, last, true)), &skin);
        assert!(back.contains(&Event::Back), "{back:?}");

        // A row at a time to the bottom: every scrolled row is on a line at some stop, and a
        // tap on that line lands on it.
        let mut join = full_room();
        let mut reached = std::collections::BTreeSet::new();
        for _ in 0..rows.len() {
            let layout = join.layout(&skin);
            for line in 0..layout.visible {
                let mut tapped = join.clone();
                tapped.pointer(&click(on_line(&layout, line, false)), &skin);
                assert_eq!(tapped.hover, Some(rows[layout.first + line]));
                reached.insert(layout.first + line);
            }
            swipe(&mut join, &skin, 1.0);
        }
        assert_eq!(reached.len(), rows.len() - 2);
        let drawn = join
            .body(&skin, &Frame::default())
            .into_iter()
            .skip(1)
            .filter(|draw| {
                matches!(
                    draw,
                    Draw::Text {
                        align: Align::Left,
                        ..
                    }
                )
            })
            .count();
        let layout = join.layout(&skin);
        assert!(
            drawn <= layout.lines(rows.len()) + 1,
            "only the rows shown are drawn"
        );
    }
}

#[test]
fn a_pads_rows_are_as_they_were() {
    let join = full_room();
    let skin = skin();
    let layout = join.layout(&skin);
    assert!(layout.visible >= join.rows().len());
    assert_eq!((layout.first, layout.pinned), (0, 0));
}

/// A room list row too long for its two columns (a long owner's name beside the PLAYER-HOSTED
/// mark in French) is drawn smaller than its neighbours; the others keep their size.
#[test]
fn a_list_row_too_long_for_its_columns_is_drawn_smaller() {
    let mut list = Join::new(labels(), 16).as_list();
    list.set_seats(vec!["WIPEOUT PULSE (3/8)".into(); 2]);
    list.set_row_labels(vec![
        "ADA".into(),
        "SPEEDKIN - HÉBERGÉE PAR UN JOUEUR".into(),
    ]);
    let scales: Vec<f32> = list
        .body(&skin(), &Frame::default())
        .into_iter()
        .filter_map(|draw| match draw {
            Draw::Text {
                scale,
                align: Align::Right,
                ..
            } => Some(scale),
            _ => None,
        })
        .collect();
    assert_eq!(scales.len(), 2);
    assert!(scales[1] < scales[0], "{scales:?}");
    assert!(scales[1] > scales[0] * 0.7, "{scales:?}");
}

/// A finger's room keeps its text at full size, so an owner's longest rows (Portuguese's PILOT
/// ASSIST beside its value, a long name beside HOST and READY) are drawn smaller to keep their
/// columns apart; a short row keeps its size.
#[test]
fn a_room_row_too_long_for_its_columns_is_drawn_smaller_for_a_finger() {
    let mut skin = skin();
    skin.set_touch_rows(true);
    let labels = Labels {
        pilot_assist: "ASSISTÊNCIA AO PILOTO PERMITIDA".into(),
        ..labels()
    };
    let mut room = Join::new(labels, 8);
    room.set_owner(Some(8));
    room.set_settings(vec![(Setting::PilotAssist, "LIGADO".into())]);
    room.set_seats(vec!["MAXIMILIAN (ANFITRIÃO)  PRONTO".into(), "ADA".into()]);
    let mut long_rows = 0;
    for _ in 0..2 {
        for draw in room.body(&skin, &Frame::default()) {
            let Draw::Text {
                text,
                scale,
                align: Align::Right,
                ..
            } = draw
            else {
                continue;
            };
            let long = text == "LIGADO" || text.starts_with("MAXIMILIAN");
            assert_eq!(scale < skin.row_scale() * 0.85, long, "{text}: {scale}");
            long_rows += usize::from(long);
        }
        swipe(&mut room, &skin, 9.0);
    }
    assert_eq!(long_rows, 2, "both long rows were drawn");
}

/// The TEAM row of a network room: a pad's confirm asks for Ship Select, its left and right
/// step the team, and a click or a finger's tap on the row asks for Ship Select too.
#[test]
fn the_ship_row_is_reached_by_pad_pointer_and_touch() {
    let room = || {
        let mut join = screen(2);
        join.set_ship(Some("ASSEGAI".into()));
        join
    };
    let join = room();
    assert_eq!(join.hover(), Some(Row::Ship), "the cursor opens on it");
    assert_eq!(join.confirm(), Some(Event::Ship(0)));
    assert_eq!(join.adjust(-1), Some(Event::Ship(-1)));
    assert_eq!(join.adjust(1), Some(Event::Ship(1)));
    for touch in [false, true] {
        let mut skin = skin();
        skin.set_touch_rows(touch);
        let mut join = room();
        let layout = join.layout(&skin);
        let line = join.rows().iter().position(|r| *r == Row::Ship).unwrap();
        let events = join.pointer(&click(on_line(&layout, line, false)), &skin);
        assert!(events.contains(&Event::Ship(0)), "{touch}: {events:?}");
    }
    let mut gone = room();
    gone.set_ship(None);
    assert!(!gone.rows().contains(&Row::Ship));
}
