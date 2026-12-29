//! How far in front of the screen each part of the chooser stands in stereo 3D, as data a port
//! turns into eye offsets. The law is the chooser's own, chosen, not measured
//! (`docs/rendering/stereo.md`, "The launcher").

use std::ops::Range;

use oag_core::math;
use oag_ui::frontend::Draw;

/// The crossed disparity of a part at depth 1, as a share of the visible width, at `3D DEPTH`
/// 100.
pub const CROSSED: f32 = 0.01;

/// The depth of the focused card.
pub const CARD: f32 = 1.0;

/// The depth of the list's focused row: half a card's, as small text in front strains.
pub const ROW: f32 = 0.5;

/// Ticks the focus takes to move its depth from one card or row to the next.
const EASE_TICKS: f32 = 12.0;

/// Draws of a list that stand in front of the screen, from 0 (on it, never listed) to 1.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub range: Range<usize>,
    pub depth: f32,
    /// The depth of the draws' right end, [`Self::depth`] being their left end's. A bar or a
    /// turned sprite slopes from one to the other; for anything else the two are the same.
    pub to: f32,
}

/// Lists the draws `range` at `depth`, unless there is nothing to move.
pub(super) fn push(layers: &mut Vec<Layer>, range: Range<usize>, depth: f32) {
    push_slope(layers, range, depth, depth);
}

/// [`push`] for a piece whose left end stands at `depth` and whose right end stands at `to`.
pub(super) fn push_slope(layers: &mut Vec<Layer>, range: Range<usize>, depth: f32, to: f32) {
    if depth.max(to) > 0.0 && !range.is_empty() {
        layers.push(Layer { range, depth, to });
    }
}

/// How far one eye's picture of a part at `depth` moves along x, in the units of `width`, the
/// visible width. `share` is how much of the depth the player and the screen allow, from 0 to 1.
#[must_use]
pub fn offset(depth: f32, share: f32, width: f32, left_eye: bool) -> f32 {
    let half = depth * share * CROSSED * width / 2.0;
    // Crossed: the left eye's picture goes right, the right eye's left.
    if left_eye { half } else { -half }
}

/// Moves `draws` to where one eye sees them.
pub fn shift(draws: &mut [Draw], layers: &[Layer], share: f32, width: f32, left_eye: bool) {
    for layer in layers {
        let left = offset(layer.depth, share, width, left_eye);
        let right = offset(layer.to, share, width, left_eye);
        for draw in &mut draws[layer.range.clone()] {
            if left == right {
                draw.shift_x(left);
            } else {
                shift_ends(draw, left, right);
            }
        }
    }
}

/// Moves the left end of a bar or a turned sprite by `left` and its right end by `right`.
fn shift_ends(draw: &mut Draw, left: f32, right: f32) {
    match draw {
        Draw::Fill { rect, .. } => {
            rect[0] += left;
            rect[2] += right - left;
        }
        Draw::RotatedSprite { rect, rotation, .. } => {
            let (sin, cos) = math::sin_cos(*rotation);
            let rise = sin * rect[2];
            let run = cos * rect[2] + right - left;
            let length = (run * run + rise * rise).sqrt();
            // Its middle moves by the mean of its ends.
            rect[0] += f32::midpoint(left, right) + (rect[2] - length) / 2.0;
            rect[2] = length;
            *rotation = math::atan2(rise, run);
        }
        other => other.shift_x(f32::midpoint(left, right)),
    }
}

/// The depth on its way from one card or row to the next, one tick at a time. Nothing of the mono
/// picture reads it.
#[derive(Debug, Default)]
pub(super) struct Track {
    values: Vec<f32>,
    lit: f32,
    started: bool,
}

impl Track {
    /// One tick towards `focus` of `count` items, `None` while nothing is to stand in front. The
    /// first tick starts there.
    pub(super) fn step(&mut self, focus: Option<usize>, count: usize) {
        let target = |at: usize| f32::from(u8::from(focus == Some(at)));
        let lit = f32::from(u8::from(focus.is_some()));
        if !std::mem::replace(&mut self.started, true) {
            self.values = (0..count).map(target).collect();
            self.lit = lit;
            return;
        }
        self.values.resize(count, 0.0);
        for (at, value) in self.values.iter_mut().enumerate() {
            *value = approach(*value, target(at));
        }
        self.lit = approach(self.lit, lit);
    }

    /// Item `at`'s share of the depth, from 0 to 1. `focus` answers before the first tick.
    pub(super) fn item(&self, at: usize, focus: Option<usize>) -> f32 {
        if self.started {
            smooth(self.values.get(at).copied().unwrap_or(0.0))
        } else {
            f32::from(u8::from(focus == Some(at)))
        }
    }

    /// How much of any depth is drawn: it goes while nothing is focused.
    pub(super) fn lit(&self, focus: Option<usize>) -> f32 {
        if self.started {
            smooth(self.lit)
        } else {
            f32::from(u8::from(focus.is_some()))
        }
    }
}

fn approach(from: f32, to: f32) -> f32 {
    let step = 1.0 / EASE_TICKS;
    from + (to - from).clamp(-step, step)
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests;
