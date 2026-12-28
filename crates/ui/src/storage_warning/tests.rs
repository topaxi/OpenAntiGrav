use oag_core::buttons::{Button, Input};

use super::*;

const LAYOUT: NoticeLayout = NoticeLayout {
    panel: Some([90.0, 59.0, 300.0, 121.0]),
    rules: None,
    icon: [107.0, 104.0, 32.0, 32.0],
    body: [155.0, 66.0],
    body_width: 225.0,
    text_global: None,
    flowed: true,
    answers: [[100.0, 186.0, 60.0, 18.0], [170.0, 186.0, 210.0, 18.0]],
};

fn press(choice: &mut Choice, button: Button) -> Option<Answer> {
    let mut input = Input::default();
    input.begin_frame(button.bit());
    choice.update(&mut input)
}

#[test]
fn ok_is_selected_first_and_back_is_ok() {
    let mut choice = Choice::default();
    assert_eq!(press(&mut choice, Button::Cross), Some(Answer::Ok));
    assert_eq!(press(&mut choice, Button::Right), None);
    assert_eq!(press(&mut choice, Button::Circle), Some(Answer::Ok));
    assert_eq!(
        press(&mut choice, Button::Cross),
        Some(Answer::DontShowAgain)
    );
    assert_eq!(press(&mut choice, Button::Up), None);
    assert_eq!(press(&mut choice, Button::Cross), Some(Answer::Ok));
}

#[test]
fn the_pointer_selects_and_takes_the_answer_it_is_on() {
    let mut choice = Choice::default();
    let size = (960.0, 544.0);
    let over_second = Pointer {
        at: Some((400.0, 390.0)),
        moved: true,
        ..Pointer::default()
    };
    assert_eq!(choice.pointer(&over_second, &LAYOUT, size), None);
    assert_eq!(choice.selected(), 1);
    let click = Pointer {
        clicked: true,
        ..over_second
    };
    assert_eq!(
        choice.pointer(&click, &LAYOUT, size),
        Some(Answer::DontShowAgain)
    );
    let elsewhere = Pointer {
        at: Some((10.0, 10.0)),
        clicked: true,
        ..Pointer::default()
    };
    assert_eq!(choice.pointer(&elsewhere, &LAYOUT, size), None);
}

#[test]
fn a_dismissal_is_kept_per_title() {
    assert_ne!(dismiss_key("Wipeout Pulse"), dismiss_key("Wipeout Pure"));
}

#[test]
fn a_notice_without_an_icon_centres_its_text_in_the_box() {
    let text_x = |icon| {
        let mut out = Vec::new();
        draw(
            &HashMap::new(),
            &StringTable::default(),
            (480.0, 272.0),
            &LAYOUT,
            0,
            icon,
            &mut out,
        );
        out.iter()
            .find_map(|draw| match draw {
                Draw::Text { x, .. } => Some(*x),
                _ => None,
            })
            .expect("text")
    };
    assert_eq!(text_x(true), 155.0);
    assert_eq!(text_x(false), 127.5);
}

#[test]
fn a_flowed_notice_has_no_line_break_of_its_own() {
    let mut out = Vec::new();
    draw(
        &HashMap::new(),
        &StringTable::default(),
        (480.0, 272.0),
        &LAYOUT,
        0,
        true,
        &mut out,
    );
    assert!(out.iter().any(|draw| matches!(
        draw,
        Draw::Text { text, .. }
            if text.contains("ENDS AND WHEN") && !text.contains(LINE_BREAK)
    )));
}
