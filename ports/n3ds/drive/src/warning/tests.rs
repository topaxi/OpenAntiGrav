use oag_core::buttons::{Button, Input};
use oag_ui::language::StringTable;
use oag_ui::screen::Screens;
use oag_ui::storage_warning::Page;

use super::*;

const XML: &str = r#"<FrontEnd>
  <Screen name="Intro Screen">
    <Image><Values width="480" height="272" color="0xFFFFFFFF"></Values></Image>
  </Screen>
</FrontEnd>"#;

fn page(boot: &oag_title::BootProfile) -> Option<Page> {
    Page::read(&Screens::from_xml(XML), boot, (480.0, 272.0))
}

#[test]
fn a_person_on_pure_is_shown_the_notice_and_nobody_else_is() {
    let pure = page(oag_pure::frontend::BOOT_PROFILE);
    assert!(BootWarning::new(pure.as_ref(), true).is_some());
    assert!(BootWarning::new(pure.as_ref(), false).is_none());
    assert!(page(oag_pulse::frontend::BOOT_PROFILE).is_none());
}

#[test]
fn the_notice_is_the_parent_screens_fill_and_then_the_words() {
    let pure = page(oag_pure::frontend::BOOT_PROFILE);
    let up = BootWarning::new(pure.as_ref(), true).expect("up");
    let list = up.list(&StringTable::default(), 480.0);
    assert!(matches!(
        list[0],
        Draw::Fill {
            rect: [0.0, 0.0, 480.0, 272.0],
            ..
        }
    ));
    assert!(list.iter().any(|draw| matches!(
        draw,
        Draw::Text { text, .. } if text.starts_with("THIS GAME SAVES AUTOMATICALLY.")
    )));
}

#[test]
fn cross_accepts_it_once_and_is_not_left_for_the_menu() {
    let pure = page(oag_pure::frontend::BOOT_PROFILE);
    let mut up = BootWarning::new(pure.as_ref(), true).expect("up");
    let mut input = Input::default();
    input.begin_frame(Button::Circle.bit());
    assert!(!up.update(&mut input));
    input.begin_frame(Button::Cross.bit());
    assert!(up.update(&mut input));
    assert!(!input.is_pressed(Button::Cross));
}
