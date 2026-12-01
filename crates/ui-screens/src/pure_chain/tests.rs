use super::*;

fn tick(buttons: &[Button]) -> Input {
    let mut input = Input::new();
    let mask = buttons.iter().fold(0u32, |mask, &b| mask | 1 << b.index());
    input.begin_frame(mask);
    input
}

fn skin() -> Skin {
    Skin::new(
        oag_pure::FRONT_END.menu.unwrap(),
        oag_display::space::Space::PSP,
        22.0,
    )
}

const PITCH: f32 = 18.0;

fn rows(events: usize) -> Vec<Row> {
    let mut rows = Vec::new();
    for tag in 0..events {
        rows.push(Row::event(
            format!("EVENT {tag}"),
            tag,
            Status::Open,
            String::new(),
        ));
    }
    rows
}

fn list(events: usize) -> Choice {
    Choice::new("CLASS".into(), "VENOM".into(), PITCH, rows(events))
}

#[test]
fn the_cursor_starts_on_the_first_row_and_stops_at_both_ends() {
    let mut list = list(4);
    assert_eq!(list.selected_row().map(|r| r.tag), Some(0));
    assert!(list.update(&mut tick(&[Button::Up])).is_empty());
    assert_eq!(list.selected_row().map(|r| r.tag), Some(0), "no wrap");
    for _ in 0..5 {
        list.update(&mut tick(&[Button::Down]));
    }
    assert_eq!(list.selected_row().map(|r| r.tag), Some(3));
    assert!(list.update(&mut tick(&[Button::Down])).is_empty());
}

#[test]
fn confirm_hands_back_the_rows_tag() {
    let mut list = list(2);
    let events = list.update(&mut tick(&[Button::Cross]));
    assert_eq!(events, [Event::Confirmed(0)]);
    list.replace(vec![Row::event("A", 7, Status::Open, "LOCKED".into())]);
    assert_eq!(
        list.update(&mut tick(&[Button::Start])),
        [Event::Confirmed(7)]
    );
}

#[test]
fn circle_backs_out_and_left_and_right_do_nothing() {
    let mut list = list(1);
    assert!(list.update(&mut tick(&[Button::Right])).is_empty());
    assert!(list.update(&mut tick(&[Button::Left])).is_empty());
    assert_eq!(list.update(&mut tick(&[Button::Circle])), [Event::Back]);
}

#[test]
fn replacing_the_rows_keeps_the_cursor_on_the_same_event() {
    let mut list = list(4);
    list.update(&mut tick(&[Button::Down]));
    list.update(&mut tick(&[Button::Down]));
    assert_eq!(list.selected_row().unwrap().tag, 2);
    list.replace(rows(4));
    assert_eq!(list.context(), "VENOM");
    assert_eq!(list.selected_row().unwrap().tag, 2);
}

#[test]
fn a_click_on_a_row_selects_and_confirms_it_and_a_click_past_the_rows_does_nothing() {
    let skin = skin();
    let mut list = list(3);
    let layout = Layout::new(&skin, PITCH, None);
    let at = |slot: usize| {
        (
            layout.text_x + 20.0,
            layout.rows_y + (slot as f32 + 0.5) * layout.line,
        )
    };
    let click = |(x, y): (f32, f32)| Pointer {
        at: Some((x, y)),
        moved: true,
        clicked: true,
        ..Pointer::default()
    };
    let events = list.pointer(&click(at(1)), &skin);
    assert_eq!(events, [Event::Moved, Event::Confirmed(1)]);
    assert!(
        list.pointer(&click(at(5)), &skin).is_empty(),
        "below the last row is not a target"
    );
    let back = Pointer {
        back: true,
        ..Pointer::default()
    };
    assert_eq!(list.pointer(&back, &skin), [Event::Back]);
}

#[test]
fn the_wheel_scrolls_a_long_list_and_keeps_the_cursor_in_view() {
    let skin = skin();
    let mut list = list(40);
    let wheel = Pointer {
        scroll: 1,
        ..Pointer::default()
    };
    for _ in 0..30 {
        list.pointer(&wheel, &skin);
        list.follow(&skin, 1.0 / 60.0);
    }
    let drawn: Vec<String> = list
        .body(&skin)
        .into_iter()
        .filter_map(|d| match d {
            Draw::Text { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    let tag = list.selected_row().unwrap().tag;
    assert!(tag >= 20, "the cursor travelled: {tag}");
    assert!(
        drawn.contains(&format!("EVENT {tag}")),
        "and the window followed it"
    );
    assert!(
        !drawn.contains(&"EVENT 0".to_string()),
        "the top has scrolled off"
    );
}

#[test]
fn a_medal_is_inked_and_the_screen_is_drawn_on_the_skins_own_background_and_title() {
    let skin = skin();
    let gold = Row::event("VINETA K", 1, Status::Medal(Medal::Gold), "GOLD".into());
    let plain = Row::event("KARBONIS", 0, Status::Open, String::new());
    let list = Choice::new(
        "TRACK SELECTION".into(),
        "TIME TRIAL".into(),
        PITCH,
        vec![plain, gold],
    );
    let layers = draw_list(&list, &skin, &Frame::default(), None, false);
    let draws: Vec<Draw> = layers.flatten();
    let text_at = |wanted: &str| {
        draws.iter().find_map(|d| match d {
            Draw::Text {
                text, x, y, color, ..
            }
            | Draw::FacedText {
                text, x, y, color, ..
            } if text == wanted => Some((*x, *y, *color)),
            _ => None,
        })
    };
    assert!(
        matches!(draws.first(), Some(Draw::Fill { .. })),
        "the skin's background first"
    );
    let (title_x, title_y, _) = skin.title_at();
    let title = text_at("TRACK SELECTION").unwrap();
    assert_eq!(
        (title.0, title.1),
        (title_x, title_y),
        "at the skin's title position"
    );
    assert_eq!(title.2, skin.title_color(None));
    let first = text_at("KARBONIS").unwrap();
    assert_eq!((first.0, first.1), (skin.menu_x(), skin.first_row_y()));
    assert_eq!(
        first.2,
        skin.selected(),
        "the cursor row in the skin's selected ink"
    );
    assert_eq!(text_at("VINETA K").unwrap().2, skin.normal());
    assert_eq!(
        text_at("GOLD").unwrap().2,
        GOLD,
        "the medal word in its ink"
    );
}

#[test]
fn the_chain_backs_out_on_the_button_it_is_handed() {
    let mut choice = Choice::new(String::new(), String::new(), PITCH, rows(3));
    choice.set_roles(oag_ui::roles::Roles {
        back: Button::Triangle,
        help: Button::Circle,
    });
    assert!(choice.update(&mut tick(&[Button::Circle])).is_empty());
    assert_eq!(choice.update(&mut tick(&[Button::Triangle])), [Event::Back]);
}

/// Pointing at the row at either edge of the window leaves the window where it
/// is: a click after the hover confirms that row.
#[test]
fn hovering_an_edge_row_of_a_long_list_never_scrolls_it() {
    let skin = skin();
    let mut list = list(40);
    let layout = Layout::new(&skin, PITCH, None);
    let at = |slot: usize| {
        Some((
            layout.text_x + 20.0,
            layout.rows_y + (slot as f32 + 0.5) * layout.line,
        ))
    };
    let hover = |slot: usize| Pointer {
        at: at(slot),
        moved: true,
        ..Pointer::default()
    };
    let click = |slot: usize| Pointer {
        at: at(slot),
        clicked: true,
        ..Pointer::default()
    };
    let bottom = layout.visible - 1;
    list.pointer(&hover(bottom), &skin);
    list.follow(&skin, 1.0 / 60.0);
    assert_eq!(list.window_start(&layout), 0, "the bottom edge");
    assert_eq!(
        list.pointer(&click(bottom), &skin),
        [Event::Confirmed(bottom)]
    );

    for _ in 0..layout.visible + 4 {
        list.pointer(
            &Pointer {
                scroll: 1,
                ..Pointer::default()
            },
            &skin,
        );
        list.follow(&skin, 1.0 / 60.0);
    }
    let first = list.window_start(&layout);
    assert!(first > 0, "the wheel still scrolls");
    list.pointer(&hover(0), &skin);
    list.follow(&skin, 1.0 / 60.0);
    assert_eq!(list.window_start(&layout), first, "the top edge");
    assert_eq!(list.pointer(&click(0), &skin), [Event::Confirmed(first)]);
}

/// The disc's strip: 162 lines over 18 is the nine rows the original shows, and a finger on a row
/// drags the view, the cursor staying inside it.
#[test]
fn the_authored_strip_shows_nine_rows_and_a_finger_drags_them() {
    let skin = skin();
    let mut list = list(40).with_strip(Some(162));
    let layout = Layout::new(&skin, PITCH, Some(162));
    assert_eq!(layout.visible, 9);
    let labels = |list: &Choice| -> Vec<String> {
        list.body(&skin)
            .into_iter()
            .filter_map(|d| match d {
                Draw::Text { text, .. } if text.starts_with("EVENT") => Some(text),
                _ => None,
            })
            .collect()
    };
    assert_eq!(labels(&list).len(), 9);

    let start = (layout.text_x + 20.0, layout.rows_y + 8.5 * layout.line);
    list.pointer(
        &Pointer {
            pressed: true,
            press_at: Some(start),
            ..Pointer::default()
        },
        &skin,
    );
    for _ in 0..30 {
        list.pointer(
            &Pointer {
                drag: (0.0, -layout.line / 10.0),
                drag_at: Some(start),
                ..Pointer::default()
            },
            &skin,
        );
        list.follow(&skin, 1.0 / 60.0);
    }
    assert_eq!(labels(&list).first().map(String::as_str), Some("EVENT 3"));
    assert_eq!(list.selected_row().map(|r| r.tag), Some(3), "pushed inside");
}
