use oag_display::space::Space;
use oag_hud::anchor::Span;
use oag_title::hud::span::SpanLimits;

use super::*;
use crate::settings::Settings;

const PLAIN: SpanLimits = SpanLimits::PLAIN;
const ULTRAWIDE: (f32, f32) = (3440.0, 1440.0);

#[test]
fn an_untouched_row_shows_what_the_screens_shape_gives() {
    let space = Space::PSP;
    for target in [(1920.0, 1080.0), (1024.0, 768.0), (1280.0, 800.0)] {
        assert_eq!(untouched(WIDTH, PLAIN, space, target), 100, "{target:?}");
        assert_eq!(untouched(HEIGHT, PLAIN, space, target), 100, "{target:?}");
    }
    assert_eq!(untouched(WIDTH, PLAIN, space, ULTRAWIDE), 74);
    assert_eq!(untouched(HEIGHT, PLAIN, space, ULTRAWIDE), 100);
}

#[test]
fn stepping_back_onto_the_untouched_step_forgets_the_value() {
    let space = Space::PSP;
    let mut span = Span::default();
    assert!(set(&mut span, WIDTH, 76, PLAIN, space, ULTRAWIDE));
    assert_eq!(span.hud_width, Some(76));
    assert!(set(&mut span, WIDTH, 74, PLAIN, space, ULTRAWIDE));
    assert_eq!(span.hud_width, None);
    assert!(set(&mut span, HEIGHT, 70, PLAIN, space, ULTRAWIDE));
    assert_eq!(span.hud_height, Some(70));
    assert!(!set(&mut span, "graphics.fov", 70, PLAIN, space, ULTRAWIDE));
}

#[test]
fn the_saved_file_holds_only_what_the_player_set() {
    let mut settings = Settings::default();
    let untouched = toml::to_string(&settings).expect("writing the settings");
    assert!(!untouched.contains("hud_width") && !untouched.contains("hud_height"));
    settings.graphics.hud_span = Span {
        hud_width: Some(70),
        hud_height: Some(62),
    };
    let written = toml::to_string(&settings).expect("writing the settings");
    let read: Settings = toml::from_str(&written).expect("reading them back");
    assert_eq!(read.graphics.hud_span, settings.graphics.hud_span);
    assert!(written.contains("hud_width = 70"), "{written}");
}

#[test]
fn a_saved_value_under_the_screens_lowest_shows_as_drawn_and_stays_saved() {
    let settings: Settings =
        toml::from_str("[graphics]\nhud_width = 40\n").expect("reading the settings");
    let span = settings.graphics.hud_span;
    assert_eq!(shown(span, WIDTH, PLAIN, Space::PSP, (1024.0, 768.0)), 68);
    assert_eq!(shown(span, WIDTH, PLAIN, Space::PSP, (3840.0, 1080.0)), 40);
    let written = toml::to_string(&settings).expect("writing the settings");
    assert!(written.contains("hud_width = 40"), "{written}");
}

#[test]
fn the_width_row_offers_nothing_under_the_screens_lowest() {
    let definition = oag_ui::menu::Definition::built_in(&oag_ui::language::StringTable::default())
        .expect("the built-in menu");
    let mut menu = oag_ui::menu::Menu::new(definition);
    menu.floor_choice(WIDTH, 68);
    assert!(!menu.seed(WIDTH, &Value::Text("66".into())));
    assert!(menu.seed(WIDTH, &Value::Text("68".into())));
    assert!(menu.seed(WIDTH, &Value::Text("100".into())));
}

#[test]
fn a_stored_width_under_hds_lowest_shows_at_it() {
    let span = Span {
        hud_width: Some(68),
        hud_height: None,
    };
    let hd = oag_hd::TITLE.hud_art.span;
    assert_eq!(shown(span, WIDTH, hd, Space::PSP, (1920.0, 1080.0)), 76);
    let omega = oag_omega::TITLE.hud_art.span;
    assert_eq!(shown(span, WIDTH, omega, Space::PSP, (1920.0, 1080.0)), 68);
}
