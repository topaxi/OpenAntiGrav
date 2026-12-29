use oag_display::space::Space;
use oag_hud::anchor::Span;

use super::*;
use crate::settings::Settings;

const ULTRAWIDE: (f32, f32) = (3440.0, 1440.0);

#[test]
fn an_untouched_row_shows_what_the_screens_shape_gives() {
    let space = Space::PSP;
    for target in [(1920.0, 1080.0), (1024.0, 768.0), (1280.0, 800.0)] {
        assert_eq!(untouched(WIDTH, space, target), 100, "{target:?}");
        assert_eq!(untouched(HEIGHT, space, target), 100, "{target:?}");
    }
    assert_eq!(untouched(WIDTH, space, ULTRAWIDE), 74);
    assert_eq!(untouched(HEIGHT, space, ULTRAWIDE), 100);
}

#[test]
fn stepping_back_onto_the_untouched_step_forgets_the_value() {
    let space = Space::PSP;
    let mut span = Span::default();
    assert!(set(&mut span, WIDTH, 76, space, ULTRAWIDE));
    assert_eq!(span.hud_width, Some(76));
    assert!(set(&mut span, WIDTH, 74, space, ULTRAWIDE));
    assert_eq!(span.hud_width, None);
    assert!(set(&mut span, HEIGHT, 70, space, ULTRAWIDE));
    assert_eq!(span.hud_height, Some(70));
    assert!(!set(&mut span, "graphics.fov", 70, space, ULTRAWIDE));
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
