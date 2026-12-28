use oag_core::buttons::{Button, Input};
use oag_ui::language::StringTable;
use oag_ui::screen::Screens;
use oag_ui::storage_warning::{Answer, Page};

use super::*;

const XML: &str = r#"<FrontEnd>
  <Screen name="Intro Screen">
    <Image><Values width="480" height="272" color="0xFFFFFFFF"></Values></Image>
  </Screen>
</FrontEnd>"#;

const SIZE: (f32, f32) = (480.0, 272.0);

fn page(boot: &oag_title::BootProfile) -> Option<Page> {
    Page::read(&Screens::from_xml(XML), boot, SIZE)
}

fn up(boot: &oag_title::BootProfile) -> BootWarning {
    BootWarning::new(page(boot).as_ref(), true, false).expect("up")
}

fn press(warning: &mut BootWarning, button: Button) -> Option<Answer> {
    let mut input = Input::default();
    input.begin_frame(button.bit());
    let answer = warning.update(&mut input);
    assert!(!input.is_pressed(button), "not left for the menu");
    answer
}

#[test]
fn a_person_who_has_not_dismissed_it_is_shown_the_notice() {
    for boot in [
        oag_pure::frontend::BOOT_PROFILE,
        oag_pulse::frontend::BOOT_PROFILE,
    ] {
        let page = page(boot);
        assert!(BootWarning::new(page.as_ref(), true, false).is_some());
        assert!(BootWarning::new(page.as_ref(), false, false).is_none());
        assert!(BootWarning::new(page.as_ref(), true, true).is_none());
    }
}

#[test]
fn the_notice_is_the_parent_screens_fill_and_then_the_words() {
    let list = up(oag_pure::frontend::BOOT_PROFILE).list(&StringTable::default(), SIZE);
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
fn cross_takes_ok_and_right_then_cross_asks_not_again() {
    let pulse = oag_pulse::frontend::BOOT_PROFILE;
    assert_eq!(press(&mut up(pulse), Button::Cross), Some(Answer::Ok));
    assert_eq!(press(&mut up(pulse), Button::Circle), Some(Answer::Ok));
    let mut warning = up(pulse);
    assert_eq!(press(&mut warning, Button::Right), None);
    assert_eq!(
        press(&mut warning, Button::Cross),
        Some(Answer::DontShowAgain)
    );
}

#[test]
fn the_savers_icon_is_left_out_where_it_would_stand_on_the_dialog() {
    assert!(up(oag_pure::frontend::BOOT_PROFILE).paints_icon());
    assert!(!up(oag_pulse::frontend::BOOT_PROFILE).paints_icon());
}
