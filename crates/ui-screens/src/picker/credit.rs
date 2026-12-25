//! The author of a player's own skin, in the empty row under Loyalty on a Pulse Ship Select
//! (`docs/gameplay/player-skins.md`, "The info file").

use oag_ui::frontend::{Align, Draw};

use super::{Layout, Picker, body::text_draw};
use crate::picker::Text;

/// Where the line starts against the loyalty bar's foot, in grid lines.
const GAP: f32 = 0.0;

/// [`GAP`] on a half of a split screen, where the footer's ticker follows the lower panel closely.
const SPLIT_GAP: f32 = -2.0;

/// The loyalty bar's `(left, top of the line under it, right)`. `None` on a screen with no
/// loyalty bar.
fn row(layout: &Layout) -> Option<[f32; 3]> {
    let Some(bar) = layout
        .screen
        .images
        .iter()
        .find(|image| image.name.as_deref() == Some("Loyalty Bar"))
    else {
        return super::selector::credit_room(layout);
    };
    let gap = if layout.split_half.is_some() {
        SPLIT_GAP
    } else {
        GAP
    };
    let margin = 14.0 * layout.scale[0];
    let left = layout.panel[0] + margin;
    let width = bar.width.unwrap_or(layout.panel[2] - 2.0 * margin);
    Some([
        left,
        bar.y + bar.height.unwrap_or(10.0 * layout.scale[1]) + gap * layout.scale[1],
        left + width,
    ])
}

/// `credit` on one line at the size of the skin's name `text`, at rest at the row's left edge.
pub(super) fn draw(text: &Text, credit: &str, layout: &Layout) -> Option<Draw> {
    let [left, top, _] = row(layout)?;
    let mut under = text.clone();
    under.x = left;
    under.y = top;
    under.align = "left".to_string();
    under.wrap_width = None;
    Some(text_draw(&under, credit, layout))
}

/// Scrolls each seat's credit that is wider than the loyalty bar, as a menu row's value scrolls
/// ([`oag_ui::anim::marquee_offset`]), from the last selection. Returns the clips of the scrolled
/// ones as `(draw index, left, right)`, the indices moved on by `before` draws that will go in
/// front of `list`. `measure` is a string's width in a face by role, at scale 1.
#[must_use]
pub fn scroll(
    list: &mut [Draw],
    before: usize,
    seats: [Option<(&Picker, &Layout)>; 2],
    measure: &dyn Fn(Option<&str>, &str) -> f32,
) -> Vec<(usize, f32, f32)> {
    let mut clips = Vec::new();
    for (picker, layout) in seats.into_iter().flatten() {
        let (Some(credit), Some([left, top, right])) = (picker.credit(), row(layout)) else {
            continue;
        };
        for (index, draw) in list.iter_mut().enumerate() {
            let (role, x, y, scale, align, text) = match draw {
                Draw::FacedText {
                    role,
                    x,
                    y,
                    scale,
                    align,
                    text,
                    ..
                } => (Some(*role), x, *y, *scale, *align, text),
                Draw::Text {
                    x,
                    y,
                    scale,
                    align,
                    text,
                    ..
                } => (None, x, *y, *scale, *align, text),
                _ => continue,
            };
            if align != Align::Left || (y - top).abs() > 0.5 || text.as_str() != credit {
                continue;
            }
            let overflow = measure(role, credit) * scale - (right - left);
            if overflow > 0.0 {
                *x = left - oag_ui::anim::marquee_offset(picker.since_selection(), overflow);
                clips.push((index + before, left, right));
            }
        }
    }
    clips
}
