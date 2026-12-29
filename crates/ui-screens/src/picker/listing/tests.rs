use oag_gameplay::input::{Button, Input};
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui::menu::{Frame, Skin};
use oag_ui::pointer::Pointer;
use oag_ui::screen::Screens;

use crate::picker::pointer::{What, targets};
use crate::picker::{Details, Entry, Event, FaceScales, Kind, Layout, Picker, draw_list};

/// Pure's shape: a `<Menu>` inside the viewport that states the strip its rows show in.
const XML: &str = r#"
<Screen name="Top">
<Screen type="TeamSelection" name="Team Selection">
<Viewport>
<Values x="12" y="45" width="220" height="162"></Values>
<Menu name="Team" x="21" y="45" scale="1" color="0xff11acd0" align="left" font="Default" allocate="16"></Menu>
</Viewport>
</Screen>
</Screen>
"#;

fn layout() -> Layout {
    let mut layout = Layout::read(
        &Screens::from_xml(XML),
        Kind::Ship,
        &StringTable::default(),
        FaceScales::default(),
        [480.0, 272.0],
    )
    .expect("the listing screen reads");
    layout.entry_pitch = Some(18.0);
    layout
}

fn skin() -> Skin {
    Skin::new(
        oag_pure::FRONT_END.menu.unwrap(),
        oag_display::space::Space::PSP,
        20.0,
    )
}

/// Sixteen teams, the count the original lists with every pack installed.
fn picker(selected: usize) -> Picker {
    listed(16, selected)
}

fn listed(teams: usize, selected: usize) -> Picker {
    let entries = (0..teams)
        .map(|at| Entry {
            id: format!("T{at}"),
            label: format!("TEAM {at}"),
            details: Details::Ship {
                loyalty: None,
                logo: None,
                models: Vec::new(),
                rating: None,
                variants: Vec::new(),
                stats: Vec::new(),
            },
        })
        .collect();
    let mut picker = Picker::new(Kind::Ship, entries, Some(&format!("T{selected}")), None);
    picker.fit(&layout());
    picker
}

fn press(picker: &mut Picker, button: Button) -> Vec<Event> {
    let mut input = Input::new();
    input.begin_frame(0);
    input.begin_frame(1 << button as u32);
    picker.update(&mut input)
}

/// The labels the screen draws down its list column.
fn drawn(picker: &Picker) -> Vec<String> {
    let layout = layout();
    let layers = draw_list(
        picker,
        &layout,
        &skin(),
        &Frame::default(),
        None,
        false,
        &|_| None,
        &|text| text.len() as f32 * 8.0,
    );
    layers
        .body
        .iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, x, .. } if (x - 21.0).abs() < 1e-3 => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn named(range: std::ops::Range<usize>) -> Vec<String> {
    range.map(|at| format!("TEAM {at}")).collect()
}

#[test]
fn the_strip_shows_nine_rows_and_the_focused_one_stays_among_them() {
    assert_eq!(layout().list_rows(), Some(9));
    let mut picker = picker(0);
    assert_eq!(drawn(&picker), named(0..9));
    for index in 1..16 {
        assert_eq!(press(&mut picker, Button::Down), [Event::Moved]);
        assert_eq!(picker.index(), index);
        let first = index.saturating_sub(8);
        assert_eq!(drawn(&picker), named(first..first + 9), "at {index}");
    }
    // The end stops the cursor.
    assert!(press(&mut picker, Button::Down).is_empty());
    assert_eq!(picker.index(), 15);
    // Back up: the window holds until the cursor passes its top row.
    for _ in 0..8 {
        press(&mut picker, Button::Up);
    }
    assert_eq!((picker.index(), picker.list_window()), (7, Some(7..16)));
    press(&mut picker, Button::Up);
    assert_eq!(picker.list_window(), Some(6..15));
    for _ in 0..20 {
        press(&mut picker, Button::Up);
    }
    assert_eq!((picker.index(), picker.list_window()), (0, Some(0..9)));
}

/// Ten is every team Pure ships: none may leave the strip, which ends over the description.
#[test]
fn a_click_reaches_the_tenth_team_and_no_row_leaves_the_strip() {
    let mut picker = listed(10, 9);
    let rows = targets(&picker, &layout(), &skin(), &|_| None);
    let row = |picker: &[_], index| {
        picker.iter().find_map(
            |target: &crate::picker::pointer::Target| match target.what {
                What::Entry(at) if at == index => Some(target.rect),
                _ => None,
            },
        )
    };
    assert_eq!(picker.list_window(), Some(1..10));
    for index in 1..10 {
        let [_, y, _, height] = row(&rows, index).expect("a row");
        assert!(
            y >= 45.0 && y + height <= 207.5,
            "row {index}: {y} {height}"
        );
    }
    let [x, y, width, height] = row(&rows, 9).expect("the last row");
    let at = (x + width / 2.0, y + height / 2.0);
    let events = picker.pointer(
        &Pointer {
            at: Some(at),
            clicked: true,
            ..Pointer::default()
        },
        &rows,
    );
    assert!(!events.is_empty(), "the click did nothing");
    assert_eq!(picker.index(), 9);
}

#[test]
fn a_picker_opened_far_down_shows_its_selection() {
    let picker = picker(14);
    assert_eq!(picker.list_window(), Some(6..15));
}

#[test]
fn only_the_rows_on_screen_are_targets_at_the_slots_they_are_drawn_at() {
    let picker = picker(14);
    let layout = layout();
    let rows: Vec<(usize, f32)> = targets(&picker, &layout, &skin(), &|_| None)
        .into_iter()
        .filter_map(|target| match target.what {
            What::Entry(index) => Some((index, target.rect[1])),
            _ => None,
        })
        .collect();
    assert_eq!(rows.len(), 9);
    assert_eq!(rows[0].0, 6);
    assert!(
        rows.windows(2)
            .all(|pair| (pair[1].1 - pair[0].1 - 18.0).abs() < 1e-3)
    );
    assert!(
        rows[0].1 < 60.0,
        "the first slot, not the sixth: {}",
        rows[0].1
    );
}

#[test]
fn the_wheel_moves_the_view_and_the_cursor_only_as_far_as_the_edge() {
    let mut picker = picker(0);
    let wheel = |picker: &mut Picker, scroll: i32| {
        let targets = targets(picker, &layout(), &skin(), &|_| None);
        picker.pointer(
            &Pointer {
                scroll,
                ..Pointer::default()
            },
            &targets,
        )
    };
    assert_eq!(wheel(&mut picker, 3), [Event::Moved]);
    assert_eq!((picker.index(), picker.list_window()), (3, Some(3..12)));
    assert!(
        wheel(&mut picker, -1).is_empty(),
        "the cursor is still inside"
    );
    assert_eq!((picker.index(), picker.list_window()), (3, Some(2..11)));
}

#[test]
fn a_finger_on_a_row_drags_the_list_and_one_elsewhere_does_not() {
    let drag = |from: (f32, f32)| {
        let mut picker = picker(0);
        let send = |picker: &mut Picker, pointer: Pointer| {
            let targets = targets(picker, &layout(), &skin(), &|_| None);
            picker.pointer(&pointer, &targets);
            picker.tick(1.0 / 60.0);
            picker.update(&mut Input::new());
        };
        send(
            &mut picker,
            Pointer {
                pressed: true,
                press_at: Some(from),
                ..Pointer::default()
            },
        );
        // Slowly up the screen, 3 rows in all.
        for _ in 0..30 {
            send(
                &mut picker,
                Pointer {
                    drag: (0.0, -1.8),
                    drag_at: Some(from),
                    ..Pointer::default()
                },
            );
        }
        (picker.index(), picker.list_window())
    };
    assert_eq!(drag((30.0, 190.0)), (3, Some(3..12)));
    assert_eq!(drag((400.0, 190.0)), (0, Some(0..9)), "off the list column");
}

#[test]
fn a_listed_team_is_named_once() {
    let picker = picker(3);
    let layers = draw_list(
        &picker,
        &layout(),
        &skin(),
        &Frame::default(),
        None,
        false,
        &|_| None,
        &|_| 0.0,
    );
    let named = layers
        .flatten()
        .iter()
        .filter(|draw| matches!(draw, Draw::Text { text, .. } | Draw::FacedText { text, .. } if text == "TEAM 3"))
        .count();
    assert_eq!(named, 1, "in its row, and nowhere else on the page");
}
