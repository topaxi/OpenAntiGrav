//! The way out a typing prompt draws for a finger: a BACK at the panel's top right. A phone's
//! soft keyboard covers the bottom of the screen, the hint line's CANCEL with it, and not
//! every phone has a Back of its own.

use oag_ui::frontend::{Align, Draw};
use oag_ui::menu::Skin;
use oag_ui::pointer::Pointer;

/// The box, as shares of the grid: a finger tall (7 mm on a 6.2 inch phone in landscape) and
/// inside the panels of both typing prompts. **Chosen, not measured.**
const RIGHT: f32 = 0.92;
const TOP: f32 = 0.055;
const WIDTH: f32 = 0.20;
const HEIGHT: f32 = 0.12;

fn rect(skin: &Skin) -> [f32; 4] {
    let (width, height) = skin.space().size;
    [
        width * (RIGHT - WIDTH),
        height * TOP,
        width * WIDTH,
        height * HEIGHT,
    ]
}

/// Whether `pointer` tapped it; never where it has no word to say.
pub(crate) fn tapped(word: &str, pointer: &Pointer, skin: &Skin) -> bool {
    !word.is_empty()
        && pointer.clicked
        && pointer
            .at
            .is_some_and(|at| oag_ui::pointer::contains(rect(skin), at))
}

/// The box and its word; nothing without one.
pub(crate) fn draw(word: &str, skin: &Skin) -> Vec<Draw> {
    if word.is_empty() {
        return Vec::new();
    }
    let [x, y, width, height] = rect(skin);
    vec![
        Draw::Fill {
            rect: [x, y, width - 2.0, height - 2.0],
            color: [1.0, 1.0, 1.0, 0.14],
        },
        Draw::Text {
            x: x + width * 0.5,
            y: y + (height - skin.row_pitch()).max(0.0) * 0.5,
            scale: skin.row_scale(),
            color: skin.selected(),
            border: None,
            align: Align::Centre,
            text: word.to_string(),
            wrap_width: None,
        },
    ]
}
