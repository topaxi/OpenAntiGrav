//! A fixed grid on a window taller than its shape.
//!
//! The front end places its widgets in the title's own grid and the renderer centres that grid
//! in the window, so a window taller than the grid's display shape left bands above and below
//! the picture. Here the grid is extended instead by the rows the window shows beyond it: what
//! sits at the top of the grid moves up to the window's edge, what sits at the bottom moves
//! down to it, a picture covering the whole grid grows to cover the window, and everything
//! between stays where the grid put it. The race load's fly-by panel does the same with the
//! same measure ([`extra_rows`], `docs/gameplay/race-intro.md`).
//!
//! **Chosen, not measured** (the originals ran at one shape). See
//! `docs/ui/taller-windows.md`.
//!
//! The shift is made in grid units before the draw list is rendered, so everything that
//! reads positions off the drawn list (the footer hints' click rects) follows it.

use oag_display::space::Space;

use crate::frontend::Draw;
use crate::menu::{Frame, Layers};

/// How far from an edge, as a fraction of the grid's height, content counts as chrome on a
/// screen whose frame draws no mark there. **Chosen, not measured.**
const FALLBACK_BAND: f32 = 0.12;

/// Grid rows the `viewport` shows above the grid, and again below it, once `space`'s grid is
/// fitted into it at `space.display_aspect`: zero on a viewport no taller than that shape.
///
/// A viewport within one part in a thousand of the shape counts as the shape itself, so a
/// window that is `480:272` up to rounding is drawn exactly as before.
#[must_use]
pub fn extra_rows(space: Space, viewport: (f32, f32, f32, f32)) -> f32 {
    let (width, height) = (viewport.2.max(1.0), viewport.3.max(1.0));
    let aspect = width / height;
    if aspect >= space.display_aspect * (1.0 - 1.0e-3) {
        return 0.0;
    }
    (space.size.1 * space.display_aspect / aspect - space.size.1) * 0.5
}

/// The viewport of the grid's own shape flush with the bottom of `viewport`, for a pass of its
/// own that draws in the footer (the loading wave): `viewport` itself when it is no taller than
/// that shape.
#[must_use]
pub fn bottom_viewport(space: Space, viewport: (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
    if extra_rows(space, viewport) <= 0.0 {
        return viewport;
    }
    let (x, y, width, height) = viewport;
    let fit = width / space.display_aspect;
    (x, y + height - fit, width, fit)
}

/// Where one screen's chrome is, and how many rows the window shows beyond its grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    /// [`extra_rows`] of the viewport the screen is drawn into.
    pub extra: f32,
    /// The grid's own size.
    pub size: (f32, f32),
    /// Draws that start above this line move up by [`Self::extra`].
    pub header: f32,
    /// Draws that start on or below this line move down by it.
    pub footer: f32,
}

impl Reach {
    /// The reach of a screen drawn in `space` into `viewport`, its chrome lines read off
    /// `frame`: the bottom of the marks hung at the top of the grid, and the top of those in
    /// its lower half ([`Frame::content_bottom`]).
    #[must_use]
    pub fn new(space: Space, viewport: (f32, f32, f32, f32), frame: &Frame) -> Self {
        let (width, height) = space.size;
        let header = frame
            .mark_rects()
            .into_iter()
            .filter(|&[x, y, w, h]| y <= 0.0 && !covers((width, height), [x, y, w, h]))
            .map(|[_, y, _, h]| y + h)
            .reduce(f32::max)
            .unwrap_or(height * FALLBACK_BAND);
        let footer = frame
            .content_bottom(space)
            .unwrap_or(height * (1.0 - FALLBACK_BAND));
        Self {
            extra: extra_rows(space, viewport),
            size: space.size,
            header,
            footer,
        }
    }

    /// [`Self::new`] for a screen drawn without a front-end frame: only its covering pictures
    /// have somewhere to grow to, and the chrome lines are the fallback bands.
    #[must_use]
    pub fn unframed(space: Space, viewport: (f32, f32, f32, f32)) -> Self {
        Self {
            extra: extra_rows(space, viewport),
            size: space.size,
            header: space.size.1 * FALLBACK_BAND,
            footer: space.size.1 * (1.0 - FALLBACK_BAND),
        }
    }

    /// A screen that is already no taller than its grid.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            extra: 0.0,
            size: (1.0, 1.0),
            header: 0.0,
            footer: 1.0,
        }
    }

    /// Whether anything moves.
    #[must_use]
    pub fn is_none(&self) -> bool {
        self.extra <= 0.0
    }

    /// Moves one screen's [`Layers`] to the window's edges: every draw of the backdrop and
    /// chrome by where it sits. The body stays where the grid put it except for pictures
    /// covering the grid and, where [`Layers::footer_in_body`] says so, the footer prompts
    /// among it. A table's rules and row fills, which reach into the footer on a full table,
    /// therefore stay with their table.
    #[must_use]
    pub fn layers(&self, mut layers: Layers) -> Layers {
        if self.is_none() {
            return layers;
        }
        for draw in layers.backdrop.iter_mut().chain(&mut layers.chrome) {
            self.chrome(draw);
        }
        for draw in &mut layers.body {
            if layers.footer_in_body {
                self.content_with_footer(draw);
            } else {
                self.content(draw);
            }
        }
        layers
    }

    /// A draw of the screen's chrome: grown if it covers the grid, otherwise moved to the edge
    /// its position names.
    pub fn chrome(&self, draw: &mut Draw) {
        if self.is_none() || self.grow(draw) {
            return;
        }
        if let Some(y) = top_of(draw) {
            draw.shift_y(self.shift_of(y));
        }
    }

    /// A draw of the screen's content: grown if it covers the grid, otherwise left where it is,
    /// so a table, list or headline stays together.
    pub fn content(&self, draw: &mut Draw) {
        if !self.is_none() {
            self.grow(draw);
        }
    }

    /// [`Self::content`] for a screen whose content also holds its footer prompts (an XML
    /// screen's own widgets): text and sprites in the footer's band move down with it.
    pub fn content_with_footer(&self, draw: &mut Draw) {
        if self.is_none() || self.grow(draw) {
            return;
        }
        if (draw.is_text() || matches!(draw, Draw::Sprite { .. }))
            && top_of(draw).is_some_and(|y| y >= self.footer)
        {
            draw.shift_y(self.extra);
        }
    }

    /// Moves every draw of a footer appended after a screen's layers.
    pub fn footer_draws(&self, draws: &mut [Draw]) {
        if self.is_none() {
            return;
        }
        for draw in draws {
            if !self.grow(draw) {
                draw.shift_y(self.extra);
            }
        }
    }

    /// [`Self::footer_draws`] on draws about to be appended.
    #[must_use]
    pub fn footer(&self, mut draws: Vec<Draw>) -> Vec<Draw> {
        self.footer_draws(&mut draws);
        draws
    }

    fn shift_of(&self, top: f32) -> f32 {
        if top >= self.footer {
            self.extra
        } else if top < self.header {
            -self.extra
        } else {
            0.0
        }
    }

    /// Grows a draw covering the whole grid to cover the window. A flat fill stretches; a
    /// picture scales uniformly about the middle, its sides cropped by the viewport; a tiled
    /// one repeats further.
    fn grow(&self, draw: &mut Draw) -> bool {
        let (width, height) = self.size;
        let extra = self.extra;
        match draw {
            Draw::Fill { rect, .. } | Draw::GradientFill { rect, .. } => {
                if !covers(self.size, *rect) {
                    return false;
                }
                rect[1] -= extra;
                rect[3] += 2.0 * extra;
                true
            }
            Draw::TiledSprite { rect, repeat, .. } => {
                if !covers(self.size, *rect) {
                    return false;
                }
                let before = rect[3];
                rect[1] -= extra;
                rect[3] += 2.0 * extra;
                repeat[1] *= rect[3] / before;
                true
            }
            Draw::Sprite { rect, .. }
            | Draw::GradientSprite { rect, .. }
            | Draw::BlendedSprite { rect, .. }
            | Draw::Video { rect, .. } => {
                if !covers(self.size, *rect) {
                    return false;
                }
                let scale = (height + 2.0 * extra) / height;
                *rect = [
                    width * 0.5 + (rect[0] - width * 0.5) * scale,
                    rect[1] - extra,
                    rect[2] * scale,
                    rect[3] * scale,
                ];
                true
            }
            _ => false,
        }
    }
}

/// Whether `rect` covers a grid of `size`, within half a unit.
fn covers(size: (f32, f32), [x, y, w, h]: [f32; 4]) -> bool {
    x <= 0.5 && y <= 0.5 && x + w >= size.0 - 0.5 && y + h >= size.1 - 0.5
}

/// The top of a draw in grid units, `None` for one with no position of its own.
fn top_of(draw: &Draw) -> Option<f32> {
    match draw {
        Draw::Fill { rect, .. }
        | Draw::ChamferedFill { rect, .. }
        | Draw::GradientFill { rect, .. }
        | Draw::GradientSprite { rect, .. }
        | Draw::Sprite { rect, .. }
        | Draw::RotatedSprite { rect, .. }
        | Draw::TiledSprite { rect, .. }
        | Draw::BlendedSprite { rect, .. }
        | Draw::Video { rect, .. }
        | Draw::GlowStamp { rect, .. } => Some(rect[1]),
        Draw::Text { y, .. } | Draw::FacedText { y, .. } => Some(*y),
        Draw::Stretched { text, .. } => top_of(text),
        Draw::Magnified {
            factor,
            offset,
            text,
        } => top_of(text).map(|y| y * *factor + offset.1),
        Draw::Triangles(triangles) => triangles
            .iter()
            .flatten()
            .map(|corner| corner.at[1])
            .reduce(f32::min),
        Draw::SolidTriangles { triangles, .. } => triangles
            .iter()
            .flatten()
            .map(|point| point[1])
            .reduce(f32::min),
        Draw::FuryBackdrop(_)
        | Draw::SceneBackdrop(_)
        | Draw::GlowText { .. }
        | Draw::GlowTexel => None,
    }
}

impl Default for Reach {
    fn default() -> Self {
        Self::none()
    }
}

#[cfg(test)]
mod tests;
