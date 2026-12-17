//! A fixed grid on a window taller or wider than its shape.
//!
//! The front end places its widgets in the title's own grid and the renderer centres that grid
//! in the window, which alone leaves a window taller than the grid's display shape with bands
//! above and below the picture. Here the grid is extended by the rows the window shows beyond
//! it: what sits at the top of the grid moves up to the window's edge, what sits at the bottom
//! moves down to it, a picture covering the whole grid grows to cover the window, and
//! everything between stays where the grid put it. The race load's fly-by panel does the same
//! with the same measure ([`extra_rows`], `docs/gameplay/race-intro.md`).
//!
//! On a wider window ([`extra_columns`]) nothing moves: a picture covering the grid grows over
//! the window, and a strip running from the grid's left edge to its right one (a table's rules
//! and row fills) is drawn out to the window's edges.
//!
//! **Chosen, not measured** (the originals ran at one shape). See
//! `docs/ui/taller-windows.md`.
//!
//! The shift is made in grid units before the draw list is rendered, so everything that
//! reads positions off the drawn list (the footer hints' click rects) follows it.

use oag_display::space::Space;

use crate::frontend::Draw;
use crate::menu::{Frame, Layers};

/// How much taller than the grid's display shape a viewport may be and still count as it.
const SAME_SHAPE: f32 = 0.01;

/// How far from an edge, as a fraction of the grid's height, content counts as chrome on a
/// screen whose frame draws no mark there. **Chosen, not measured.**
const FALLBACK_BAND: f32 = 0.12;

/// How far above [`Reach::footer`], as a fraction of the grid's height, a draw of the chrome
/// still belongs to the footer: Pulse's tip ticker starts one unit above the bar it scrolls on
/// (235 against 236 of 272, `docs/ui/campaign-screens.md`). Content gets no such slack: the
/// eighth row of a full results table starts on the same line as the ticker.
const LINE_SLACK: f32 = 0.01;

/// Grid rows the `viewport` shows above the grid, and again below it, once `space`'s grid is
/// fitted into it at `space.display_aspect`: zero on a viewport no taller than that shape.
///
/// A viewport within [`SAME_SHAPE`] of the shape counts as the shape itself: the `psp`
/// aspect is 30:17, which is 0.7 % taller than the 16:9 grids of HD, Omega and the PS2, and
/// those must be drawn exactly as before in it.
#[must_use]
pub fn extra_rows(space: Space, viewport: (f32, f32, f32, f32)) -> f32 {
    let (width, height) = (viewport.2.max(1.0), viewport.3.max(1.0));
    let aspect = width / height;
    if aspect >= space.display_aspect * (1.0 - SAME_SHAPE) {
        return 0.0;
    }
    (space.size.1 * space.display_aspect / aspect - space.size.1) * 0.5
}

/// Grid columns the `viewport` shows left of the grid, and again right of it: zero on a viewport
/// no wider than `space.display_aspect`.
///
/// Unlike [`extra_rows`] it has no tolerance. The PSP's grid is 0.7 % narrower than a 16:9
/// window, seven pixels a side at 1920x1080, and a race drawn behind the screen shows there.
#[must_use]
pub fn extra_columns(space: Space, viewport: (f32, f32, f32, f32)) -> f32 {
    let aspect = viewport.2.max(1.0) / viewport.3.max(1.0);
    ((aspect / space.display_aspect - 1.0) * space.size.0 * 0.5).max(0.0)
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
    /// [`extra_columns`] of that viewport.
    pub side: f32,
    /// The grid's own size.
    pub size: (f32, f32),
    /// Draws that start above this line move up by [`Self::extra`].
    pub header: f32,
    /// Draws that start on or below this line move down by it, and chrome starting
    /// [`LINE_SLACK`] above it.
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
            side: extra_columns(space, viewport),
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
            side: extra_columns(space, viewport),
            size: space.size,
            header: space.size.1 * FALLBACK_BAND,
            footer: space.size.1 * (1.0 - FALLBACK_BAND),
        }
    }

    /// A screen that is already of its grid's shape.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            extra: 0.0,
            side: 0.0,
            size: (1.0, 1.0),
            header: 0.0,
            footer: 1.0,
        }
    }

    /// Whether nothing moves or grows.
    #[must_use]
    pub fn is_none(&self) -> bool {
        self.extra <= 0.0 && self.side <= 0.0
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

    /// [`Self::chrome`] over a list appended after a screen's layers: its footer, whose
    /// legend may also hang a caption at the top (HD's `SCREEN TITLE`).
    pub fn appended(&self, draws: &mut [Draw]) {
        for draw in draws {
            self.chrome(draw);
        }
    }

    /// [`Self::appended`] on draws about to be appended.
    #[must_use]
    pub fn placed(&self, mut draws: Vec<Draw>) -> Vec<Draw> {
        self.appended(&mut draws);
        draws
    }

    /// Moves a list that is wholly the screen's footer down, whatever line each draw starts on.
    pub fn down(&self, draws: &mut [Draw]) {
        if self.is_none() {
            return;
        }
        for draw in draws {
            if !self.grow(draw) {
                draw.shift_y(self.extra);
            }
        }
    }

    /// Where a `[x, y, width, height]` rect the screen's model computes is drawn once
    /// [`Self::chrome`] has moved what is at its position: a click rect kept beside the draws.
    #[must_use]
    pub fn moved(&self, [x, y, width, height]: [f32; 4]) -> [f32; 4] {
        if self.is_none() {
            return [x, y, width, height];
        }
        [x, y + self.shift_of(y), width, height]
    }

    fn shift_of(&self, top: f32) -> f32 {
        if top >= self.footer - self.size.1 * LINE_SLACK {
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
        self.widen(draw);
        let (width, height) = self.size;
        let extra = self.extra;
        match draw {
            Draw::Fill { rect, .. } | Draw::GradientFill { rect, .. } => {
                if !covers(self.size, *rect) {
                    return false;
                }
                rect[0] -= self.side;
                rect[2] += 2.0 * self.side;
                rect[1] -= extra;
                rect[3] += 2.0 * extra;
                true
            }
            Draw::TiledSprite { rect, repeat, .. } => {
                if !covers(self.size, *rect) {
                    return false;
                }
                let before = [rect[2], rect[3]];
                rect[0] -= self.side;
                rect[2] += 2.0 * self.side;
                rect[1] -= extra;
                rect[3] += 2.0 * extra;
                repeat[0] *= rect[2] / before[0];
                repeat[1] *= rect[3] / before[1];
                true
            }
            Draw::Sprite { rect, .. }
            | Draw::GradientSprite { rect, .. }
            | Draw::BlendedSprite { rect, .. }
            | Draw::Video { rect, .. } => {
                if !covers(self.size, *rect) {
                    return false;
                }
                if extra > 0.0 {
                    let scale = (height + 2.0 * extra) / height;
                    *rect = [
                        width * 0.5 + (rect[0] - width * 0.5) * scale,
                        rect[1] - extra,
                        rect[2] * scale,
                        rect[3] * scale,
                    ];
                } else {
                    let scale = (width + 2.0 * self.side) / width;
                    *rect = [
                        rect[0] - self.side,
                        height * 0.5 + (rect[1] - height * 0.5) * scale,
                        rect[2] * scale,
                        rect[3] * scale,
                    ];
                }
                true
            }
            _ => false,
        }
    }

    /// Draws a strip that runs across the whole grid, but does not cover it, out to the sides of
    /// a wider window.
    fn widen(&self, draw: &mut Draw) {
        let (rect, repeat) = match draw {
            Draw::Fill { rect, .. }
            | Draw::GradientFill { rect, .. }
            | Draw::Sprite { rect, .. }
            | Draw::GradientSprite { rect, .. }
            | Draw::BlendedSprite { rect, .. } => (rect, None),
            Draw::TiledSprite { rect, repeat, .. } => (rect, Some(repeat)),
            _ => return,
        };
        let spans = rect[0] <= 0.5 && rect[0] + rect[2] >= self.size.0 - 0.5;
        if self.side <= 0.0 || !spans || covers(self.size, *rect) {
            return;
        }
        let before = rect[2];
        rect[0] -= self.side;
        rect[2] += 2.0 * self.side;
        if let Some(repeat) = repeat {
            repeat[0] *= rect[2] / before;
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
