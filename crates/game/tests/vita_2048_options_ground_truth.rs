//! The disc's own `OptionsAudio` panel under `--original-menu`, by pad and by tap: the music
//! order toggles and sliders, and `OptionsControls`' `VIEW CONFIG`.

use oag_2048::frontend::states as w2048;
use oag_game::boot;
use oag_gameplay::input::{Button, Input};
use oag_ui::frontend;

use super::vita_2048_boot_ground_truth::{drive_to_home, options, press_release, source};

/// `OptionsAudio`'s two sliders take the value under a tap, and its `Music Sequential` and
/// `Music Random` toggles (the disc's own widgets, drawn with their glyphs) set the order by pad
/// and by tap. Fails if the toggles stop being drawn or heard.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn options_audio_toggles_and_sliders_answer_the_pad_and_a_tap() {
    let Some(source) = source() else { return };
    let loaded = boot::load(&options(&source)).expect("the whole boot");
    let mut frontend = loaded.frontend;
    // The disc's own panels, which a comparison with the original keeps.
    frontend.use_original_controls();
    drive_to_home(&mut frontend);
    let mut input = Input::new();
    for _ in 0..3 {
        press_release(&mut frontend, &mut input, Button::Right);
    }
    press_release(&mut frontend, &mut input, Button::Cross);
    press_release(&mut frontend, &mut input, Button::Circle);
    press_release(&mut frontend, &mut input, Button::Right);
    press_release(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.machine().is(w2048::OPTIONS_AUDIO));
    let sprites = |frontend: &oag_ui::frontend::Frontend| {
        frontend
            .draw_list()
            .iter()
            .filter(|draw| {
                matches!(draw, frontend::Draw::Sprite { rect, .. } if rect[1] > 320.0
                && rect[1] < 400.0 && rect[0] > 500.0)
            })
            .count()
    };
    assert_eq!(sprites(&frontend), 2, "both toggles' glyphs");
    assert_eq!(frontend.music_order_choice(), None, "untouched");
    press_release(&mut frontend, &mut input, Button::Down);
    press_release(&mut frontend, &mut input, Button::Down);
    press_release(&mut frontend, &mut input, Button::Right);
    assert_eq!(frontend.music_order_choice(), Some(true), "Right: random");
    press_release(&mut frontend, &mut input, Button::Left);
    assert_eq!(
        frontend.music_order_choice(),
        Some(false),
        "Left: sequential"
    );
    let tap = |frontend: &mut oag_ui::frontend::Frontend, at| {
        frontend.pointer(&oag_ui::pointer::Pointer {
            at: Some(at),
            moved: true,
            clicked: true,
            ..Default::default()
        });
    };
    tap(&mut frontend, (844.0, 362.0));
    assert_eq!(frontend.music_order_choice(), Some(true), "the random box");
    tap(&mut frontend, (634.0, 362.0));
    assert_eq!(
        frontend.music_order_choice(),
        Some(false),
        "the sequential box"
    );
    // The sliders are 513 wide from x 430: half way along is half the volume.
    tap(&mut frontend, (686.0, 155.0));
    assert_eq!(frontend.music_choice(), Some(50), "the music slider");
    tap(&mut frontend, (533.0, 257.0));
    assert_eq!(frontend.sfx_choice(), Some(20), "the SFX slider");
}

/// `OptionsControls` draws the disc's `VIEW CONFIG` button and no `Motion Sensor` list, which
/// nothing reads (the list draws only under the original's controls). Cross and a tap on the
/// button ask for the bindings page, and coming back puts the panel up again.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn options_controls_view_config_opens_the_bindings_page_and_comes_back() {
    let Some(source) = source() else { return };
    let loaded = boot::load(&options(&source)).expect("the whole boot");
    let mut frontend = loaded.frontend;
    // The disc's own panels, which a comparison with the original keeps.
    frontend.use_original_controls();
    drive_to_home(&mut frontend);
    let mut input = Input::new();
    for _ in 0..3 {
        press_release(&mut frontend, &mut input, Button::Right);
    }
    press_release(&mut frontend, &mut input, Button::Cross);
    // A choice made on another panel is still shown after the round trip.
    press_release(&mut frontend, &mut input, Button::Right);
    let camera = frontend.camera_choice();
    assert!(camera.is_some(), "the camera list moved");
    press_release(&mut frontend, &mut input, Button::Circle);
    press_release(&mut frontend, &mut input, Button::Right);
    press_release(&mut frontend, &mut input, Button::Right);
    press_release(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.machine().is(w2048::OPTIONS_CONTROLS));
    let boxes = |frontend: &oag_ui::frontend::Frontend| {
        frontend
            .draw_list()
            .iter()
            .filter(|draw| {
                matches!(draw, frontend::Draw::Fill { rect, .. }
                if rect[0] >= 430.0 && rect[2] <= 510.0 && (100.0..400.0).contains(&rect[1]))
            })
            .count()
    };
    assert_eq!(boxes(&frontend), 4, "the button and the disc's motion list");
    let page = |frontend: &oag_ui::frontend::Frontend| match frontend.launch() {
        Some(frontend::Launch::Page(id)) => Some(id.clone()),
        _ => None,
    };
    for tapped in [false, true] {
        if tapped {
            frontend.pointer(&oag_ui::pointer::Pointer {
                at: Some((685.0, 320.0)),
                moved: true,
                clicked: true,
                ..Default::default()
            });
        } else {
            press_release(&mut frontend, &mut input, Button::Cross);
        }
        assert_eq!(page(&frontend).as_deref(), Some("buttons"), "tap {tapped}");
        frontend.return_to_mode_grid();
        assert!(
            frontend.machine().is(w2048::OPTIONS_CONTROLS),
            "tap {tapped}"
        );
        assert_eq!(page(&frontend), None);
        assert_eq!(frontend.camera_choice(), camera, "tap {tapped}");
    }
    frontend.use_original_controls();
    assert!(boxes(&frontend) > 1, "the original's motion list");
}
