//! The soft edge of a text a marquee cuts off, so a player sees that it goes on
//! (`docs/architecture/menus.md`, "A selected label too wide for its room scrolls").
//!
//! A quad has one colour, so a glyph in the fade is cut into strips that each carry their own
//! alpha. Only the clipped rows pay for it, with no pass, pipeline or shader of its own.

use super::Quad;
use super::text::clipped;

/// The fade's width in average glyphs of the line: **chosen**.
const GLYPHS: f32 = 1.5;
/// Strips across one fade: enough that a step is below a sixteenth of the alpha at 4K.
const STRIPS: usize = 12;
/// A line has to be hidden by more than this, in grid units, for an edge to count as cut.
const CUT: f32 = 0.5;

/// Cuts the text quads `quads[from..]`, laid out whole, to `left..right`, and fades each edge the
/// line runs past. An edge with nothing hidden beyond it stays hard and at full alpha.
pub fn cut_and_fade(quads: &mut Vec<Quad>, from: usize, (left, right): (f32, f32)) {
    let line: Vec<Quad> = quads.split_off(from);
    let Some(first) = line.first() else {
        return;
    };
    let (mut start, mut end) = (first.rect[0], first.rect[0]);
    for quad in &line {
        start = start.min(quad.rect[0]);
        end = end.max(quad.rect[0] + quad.rect[2]);
    }
    let advance = (end - start) / line.len() as f32;
    let width = (advance * GLYPHS).min((right - left) / 4.0);
    // How strong each edge's fade is: full once half a fade's width is hidden, so it grows in
    // and out as the text slides instead of popping.
    let strength = |hidden: f32| ((hidden - CUT) / (width * 0.5)).clamp(0.0, 1.0);
    let (at_left, at_right) = (strength(left - start), strength(end - right));
    let alpha = |x: f32| {
        let ramp = |distance: f32, strength: f32| {
            1.0 - strength * (1.0 - (distance / width).clamp(0.0, 1.0))
        };
        ramp(x - left, at_left) * ramp(right - x, at_right)
    };
    let step = width / STRIPS as f32;
    let edges: Vec<f32> = (0..=STRIPS)
        .map(|i| left + i as f32 * step)
        .chain((0..=STRIPS).map(|i| right - width + i as f32 * step))
        .collect();
    for quad in line {
        let mut cut = quad;
        if !clipped(&mut cut.rect, &mut cut.uv, Some((left, right))) {
            continue;
        }
        let (x0, x1) = (cut.rect[0], cut.rect[0] + cut.rect[2]);
        let mut from_x = x0;
        for to_x in edges.iter().copied().chain([x1]) {
            let to_x = to_x.min(x1);
            if to_x - from_x <= f32::EPSILON {
                continue;
            }
            let mut strip = cut;
            if clipped(&mut strip.rect, &mut strip.uv, Some((from_x, to_x))) {
                let a = alpha((from_x + to_x) * 0.5);
                strip.color[3] *= a;
                strip.border[3] *= a;
                // Strips of one alpha are one quad again.
                match quads.last_mut() {
                    Some(last) if a == 1.0 && last.color[3] == strip.color[3] && from_x > x0 => {
                        last.rect[2] += strip.rect[2];
                        last.uv[2] += strip.uv[2];
                    }
                    _ => quads.push(strip),
                }
            }
            from_x = to_x;
        }
    }
}

#[cfg(test)]
mod tests;
