//! A look selector on a ship page that authors no livery row, where a player's own pictures give a
//! team more than one look (`docs/gameplay/player-skins.md`, "Pure's Ship Select").
//!
//! Pure's `Team Selection` has no `skin` widget: one text row, `< NAME >`, stands above the stat
//! block, with the picture's maker on the same row. **Chosen, not measured**: the original has
//! neither.

use oag_ui::frontend::Draw;
use oag_ui::screen::Text;

use super::{Layout, Picker};
use crate::picker::pointer::{Target, What};

/// Where the row stands on a screen whose stat block is in the entry's own `screen.xml`
/// (Pure), in the PSP's grid: just over that block's first title, at its x.
const PLACE: [f32; 2] = [249.0, 148.0];

/// The stat titles' scale and colour (`Data\Ships\<team>\screen.xml`, `StatColor`).
const SCALE: f32 = 0.8;
const COLOUR: u32 = 0xff34_acc2;

/// The row for a ship page that authors no livery widget, neither a `skin` text nor the stat
/// block that stands beside one, while the craft has more than one look to step through.
pub(super) fn row(picker: &Picker, layout: &Layout) -> Option<(Text, String)> {
    if picker.variants().len() < 2
        || layout
            .screen
            .texts
            .iter()
            .any(|text| matches!(text.name.as_deref(), Some("skin" | "Speed")))
    {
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

/// Who made the look, on the right of the row, shrunk to what the row's words leave.
pub(super) fn credit_draw(
    (row, words): (&Text, &str),
    credit: &str,
    layout: &Layout,
    measure: &dyn Fn(&str) -> f32,
) -> Option<Draw> {
    let face = layout.face_scale(&row.font);
    let gap = 8.0 * layout.scale[0];
    let right = layout.panel[0] + layout.panel[2] - 14.0 * layout.scale[0];
    let used = measure(words) * row.scale * face;
    let room = right - row.x - used - gap;
    if room <= 0.0 {
        return None;
    }
    let mut maker = row.clone();
    maker.x = right;
    maker.align = "right".to_string();
    let width = measure(credit) * maker.scale * face;
    // The face's glyphs break up when shrunk, so a line that fits is left at its size.
    if width > room {
        maker.scale *= 0.84 * room / width;
    }
    Some(super::body::text_draw(&maker, credit, layout))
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
