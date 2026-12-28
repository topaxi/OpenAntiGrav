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
    let list =
        up(oag_pure::frontend::BOOT_PROFILE).list(&StringTable::default(), SIZE, oag_pure::TITLE);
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
fn the_savers_put_the_icon_where_each_notice_does() {
    assert_eq!(
        up(oag_pure::frontend::BOOT_PROFILE).icon(),
        oag_ui::storage_warning::ICON
    );
    assert_eq!(
        up(oag_pulse::frontend::BOOT_PROFILE).icon(),
        [107.0, 104.0, 32.0, 32.0]
    );
}

#[test]
fn a_dismissal_is_read_back_and_the_rest_of_the_file_is_kept() {
    let key = oag_ui::storage_warning::dismiss_key("Wipeout Pulse");
    let file = "[player]\nname = \"Ace\"\n";
    assert!(!dismissed_in(file, &key));
    let written = with_dismissed(file, key.clone()).expect("written");
    assert!(dismissed_in(&written, &key));
    assert!(written.contains("name = \"Ace\""));
    assert!(!dismissed_in(&written, "save-notice:Wipeout Pure"));
}

#[test]
fn only_dont_show_again_keeps_the_notice_away_after_a_reload() {
    let pulse = oag_pulse::frontend::BOOT_PROFILE;
    let file = "[player]\nname = \"Ace\"\n";
    let after = |buttons: &[Button]| {
        let mut warning = up(pulse);
        let answer = buttons
            .iter()
            .find_map(|&button| press(&mut warning, button))
            .expect("answered");
        let written = to_remember(answer, "Wipeout Pulse")
            .and_then(|key| with_dismissed(file, key))
            .unwrap_or_else(|| file.to_string());
        let key = oag_ui::storage_warning::dismiss_key("Wipeout Pulse");
        BootWarning::new(page(pulse).as_ref(), true, dismissed_in(&written, &key)).is_some()
    };
    assert!(after(&[Button::Cross]), "plain OK");
    assert!(!after(&[Button::Right, Button::Cross]), "don't show again");
}

#[test]
fn the_notice_alone_steps_the_titles_pen() {
    let pulse = up(oag_pulse::frontend::BOOT_PROFILE);
    let pure = up(oag_pure::frontend::BOOT_PROFILE);
    assert!(text_rules(Some(&pulse), oag_pulse::TITLE).bearing_pens);
    assert!(!text_rules(None, oag_pulse::TITLE).bearing_pens);
    assert!(!text_rules(Some(&pure), oag_pure::TITLE).bearing_pens);
}

#[test]
fn pulses_words_are_in_its_body_face_and_pures_in_the_plain_one() {
    let words = |title: &oag_title::Title, boot| {
        let list = up(boot).list(&StringTable::default(), SIZE, title);
        let faced = list
            .iter()
            .filter(|draw| matches!(draw, Draw::FacedText { .. }))
            .count();
        let plain = list
            .iter()
            .filter(|draw| matches!(draw, Draw::Text { .. }))
            .count();
        (faced, plain)
    };
    assert_eq!(
        words(oag_pulse::TITLE, oag_pulse::frontend::BOOT_PROFILE),
        (3, 0)
    );
    assert_eq!(
        words(oag_pure::TITLE, oag_pure::frontend::BOOT_PROFILE),
        (0, 3)
    );
}
