//! A look selector on a ship page that authors no livery row, where a player's own pictures give a
//! team more than one look (`docs/gameplay/player-skins.md`, "Pure's Ship Select").
//!
//! Pure's `Team Selection` has no `skin` widget: one text row, `< NAME >`, stands above the stat
//! block, with the picture's maker on the same row, scrolling where it is too long. **Chosen, not measured**: the original has
//! neither.

use oag_ui::screen::Text;

use super::{Layout, Picker};
use crate::picker::pointer::{Target, What};

/// Where the row stands on a screen whose stat block is in the entry's own `screen.xml`
/// (Pure), in the PSP's grid: just over that block's first title, at its x.
const PLACE: [f32; 2] = [249.0, 148.0];

/// The second stat column's x, where the picture's maker begins.
const CREDIT_LEFT: f32 = 357.0;

/// The stat titles' scale and colour (`Data\Ships\<team>\screen.xml`, `StatColor`).
const SCALE: f32 = 0.8;
const COLOUR: u32 = 0xff34_acc2;

/// The row for a ship page that authors no livery widget, neither a `skin` text nor the stat
/// block that stands beside one, while the craft has more than one look to step through.
pub(super) fn row(picker: &Picker, layout: &Layout) -> Option<(Text, String)> {
    if picker.variants().len() < 2 || !wanted(layout) {
        return None;
    }
    let words = format!("< {} >", picker.variant()?.1);
    let mut row = layout.screen.texts.first().cloned()?;
    row.name = Some("skin".to_string());
    row.idstring = None;
    row.string = None;
    row.font = "Stats".to_string();
    row.align = "left".to_string();
    (row.x, row.y) = (PLACE[0] * layout.scale[0], PLACE[1] * layout.scale[1]);
    row.scale = SCALE;
    row.color = COLOUR;
    row.transition = 0.0;
    Some((row, words))
}

/// Where the picture's maker stands, `(left, top, right)`: the second stat column of the row,
/// which the words of the row are kept out of. `None` where the screen has no such row.
pub(super) fn credit_room(layout: &Layout) -> Option<[f32; 3]> {
    if !wanted(layout) {
        return None;
    }
    Some([
        CREDIT_LEFT * layout.scale[0],
        PLACE[1] * layout.scale[1],
        layout.panel[0] + layout.panel[2] - 14.0 * layout.scale[0],
    ])
}

/// The widest the row's words may be, in the layout's units.
pub(super) fn room(layout: &Layout) -> f32 {
    (CREDIT_LEFT - PLACE[0] - 8.0) * layout.scale[0]
}

fn wanted(layout: &Layout) -> bool {
    !layout
        .screen
        .texts
        .iter()
        .any(|text| matches!(text.name.as_deref(), Some("skin" | "Speed")))
}

/// The row's two halves: the left steps back, the right forward.
pub(super) fn targets(picker: &Picker, layout: &Layout) -> Vec<Target> {
    let Some((row, _)) = row(picker, layout) else {
        return Vec::new();
    };
    let half = 50.0 * layout.scale[0];
    let height = 14.0 * layout.scale[1];
    let rect = |x| [x, row.y - 2.0 * layout.scale[1], half, height];
    vec![
        Target {
            what: What::PreviousVariant,
            rect: rect(row.x),
        },
        Target {
            what: What::NextVariant,
            rect: rect(row.x + half),
        },
    ]
}
