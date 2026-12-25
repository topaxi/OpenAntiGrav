//! Text set on a console's own pixels ([`RasterText`]).

use oag_title::hud::RasterText;

use super::{Line, clipped};
use crate::font::{Atlas, Cell};
use crate::frontend::Align;
use crate::quads::Quad;

/// Slack under a rounding up, in pixels: a coordinate that is whole on the raster and came here
/// through layout units may sit a rounding error above it.
const SLACK: f32 = 1.0e-3;

fn ceil(pixels: f32) -> f32 {
    (pixels - SLACK).ceil()
}

/// Every glyph `text` draws with the pixel its ink starts at, from a line whose first ink starts
/// at `start`, and where the last one's ink ends.
fn walk(atlas: &Atlas, text: &str, unit: f32, start: f32) -> (Vec<(Cell, f32)>, f32) {
    let mut glyphs = Vec::with_capacity(text.len());
    let mut previous = None;
    let (mut pen, mut end) = (start, 0.0);
    for ch in text.chars() {
        let Some(cell) = atlas.cell(ch) else {
            continue;
        };
        let kern = match previous {
            Some(before) => atlas.kern(before, ch),
            None => {
                pen -= cell.bearing * unit;
                0.0
            }
        };
        previous = Some(ch);
        // The measure leaves the last glyph unrounded where the draw rounds every one.
        end = pen + (kern + cell.bearing + cell.ink) * unit;
        let ink_left = ceil(pen + (kern + cell.bearing) * unit);
        glyphs.push((cell, ink_left));
        pen = ink_left + (cell.advance - cell.bearing) * unit;
    }
    (glyphs, end)
}

/// The width a line is aligned by, in layout units: its first ink to its last.
pub(super) fn width(raster: RasterText, atlas: &Atlas, text: &str, scale: f32) -> f32 {
    let across = raster.pixels_per_unit()[0];
    walk(atlas, text, scale * atlas.texel_scale * across, 0.0).1 / across
}

pub(super) fn push(
    quads: &mut Vec<Quad>,
    raster: RasterText,
    atlas: &Atlas,
    line: Line<'_>,
    mode: f32,
    clip: Option<(f32, f32)>,
) {
    let [across, down] = raster.pixels_per_unit();
    let texel = line.scale * atlas.texel_scale;
    let unit = texel * across;
    let anchor = raster.anchor(0, line.x);
    let extent = || walk(atlas, line.text, unit, 0.0).1;
    let start = match line.align {
        Align::Left => anchor,
        Align::Centre => anchor - extent() / 2.0,
        Align::Right => anchor - extent(),
    };
    let top = ceil(line.y * down);
    for (cell, ink_left) in walk(atlas, line.text, unit, start).0 {
        let (mut rect, mut uv) = atlas.glyph_quad(&cell, ink_left / across, top / down, line.scale);
        // Half a pixel and half a texel wider on every side than the grown cell.
        for (axis, pixel) in [(0, 0.5 / across), (1, 0.5 / down)] {
            rect[axis] -= pixel;
            rect[axis + 2] += 2.0 * pixel;
            uv[axis] -= 0.5;
            uv[axis + 2] += 1.0;
        }
        if !clipped(&mut rect, &mut uv, clip) {
            continue;
        }
        quads.push(Quad {
            rect,
            uv,
            color: line.color,
            // One pass in the text's colour: the face's black rim at the text's own alpha.
            border: [0.0, 0.0, 0.0, line.color[3]],
            mode,
            rotation: 0.0,
            chamfer: [0.0, 0.0],
            tile: [0.0, 0.0],
            warp: [0.0; 4],
        });
    }
}
