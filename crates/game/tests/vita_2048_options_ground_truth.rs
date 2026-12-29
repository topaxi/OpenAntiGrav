//! The disc's own `OptionsAudio` panel under `--original-menu`, by pad and by tap: the music
//! order toggles and sliders.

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
