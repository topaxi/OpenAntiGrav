//! The tip card carried to the edges of a window wider or taller than the picture.
//!
//! The words and the picture keep their shape. Wider, the picture's right column is stretched
//! out (the ground and the band behind the help line) and its left one fades to black. Taller,
//! the card moves to the top and its bottom row dissolves into the ground the pictures share.
//!
//! **Chosen, not measured** (the originals ran at one shape). See
//! `docs/ui/taller-windows.md`.

use oag_hud::sprite::{Placed as Placement, Sheet};
use oag_ui::frontend::Draw;

/// Texels cropped off a side of the picture that is carried on, so no border texel is.
const INSET: usize = 2;

/// A sheet entry's texels.
pub(super) struct Texels {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

impl Texels {
    pub(super) fn of(sheet: &Sheet, name: &str) -> Option<Self> {
        Self::cut(&sheet.get(name)?, &sheet.rgba, sheet.width as usize)
    }

    /// The texels `placed` holds in a sheet `stride` wide: a texture pack's picture has more
    /// of them than the disc's size says.
    fn cut(placed: &Placement, sheet: &[u8], stride: usize) -> Option<Self> {
        let [x, y, width, height] = placed
            .sheet_rect([0.0, 0.0, placed.width as f32, placed.height as f32])
            .map(|side| side.round() as usize);
        let mut rgba = Vec::with_capacity(width * height * 4);
        for row in y..y + height {
            let at = (row * stride + x) * 4;
            rgba.extend_from_slice(&sheet[at..at + width * 4]);
        }
        (width > INSET * 2 && height > INSET * 2).then_some(Self {
            width,
            height,
            rgba,
        })
    }

    fn texel(&self, x: usize, y: usize) -> [u8; 4] {
        let at = (y * self.width + x) * 4;
        std::array::from_fn(|channel| self.rgba[at + channel])
    }

    /// The row carried down.
    pub(super) fn last_row(&self) -> Vec<[u8; 4]> {
        (0..self.width)
            .map(|x| self.texel(x, self.height - 1 - INSET))
            .collect()
    }

    fn left_column(&self) -> Vec<[u8; 4]> {
        (0..self.height).map(|y| self.texel(INSET, y)).collect()
    }

    /// The rows the downward fade spans.
    pub(super) fn below_rows(&self) -> usize {
        (self.height * 5 / 32).max(2)
    }

    /// The columns the leftward fade spans.
    pub(super) fn left_columns(&self) -> usize {
        (self.width / 12).max(2)
    }
}

/// The ground at the foot of the pictures: each column's median over `rows`, which the ship
/// that reaches the foot of some of them does not move.
pub(super) fn ground(rows: &[Vec<[u8; 4]>]) -> Vec<[u8; 4]> {
    let Some(width) = rows.first().map(Vec::len) else {
        return Vec::new();
    };
    (0..width)
        .map(|x| {
            std::array::from_fn(|channel| {
                let mut values: Vec<u8> = rows
                    .iter()
                    .filter_map(|row| row.get(x).map(|texel| texel[channel]))
                    .collect();
                values.sort_unstable();
                values[values.len() / 2]
            })
        })
        .collect()
}

/// `line` turned into `ground` over `steps` lines, blurring more the further it gets.
/// The first is `line` itself and the last `ground`.
fn dissolve(line: &[[u8; 4]], ground: &[[u8; 4]], steps: usize) -> Vec<Vec<[u8; 4]>> {
    let widest = line.len() / 8;
    (0..steps)
        .map(|step| {
            let t = step as f32 / (steps - 1) as f32;
            let share = t * t * (3.0 - 2.0 * t);
            let soft = blur(line, (t * widest as f32) as usize);
            soft.iter()
                .zip(ground)
                .map(|(from, to)| {
                    std::array::from_fn(|channel| {
                        let (from, to) = (f32::from(from[channel]), f32::from(to[channel]));
                        (from + (to - from) * share).round() as u8
                    })
                })
                .collect()
        })
        .collect()
}

fn blur(line: &[[u8; 4]], radius: usize) -> Vec<[u8; 4]> {
    (0..line.len())
        .map(|at| {
            let span = &line[at.saturating_sub(radius)..(at + radius + 1).min(line.len())];
            std::array::from_fn(|channel| {
                let sum: usize = span.iter().map(|texel| usize::from(texel[channel])).sum();
                ((sum + span.len() / 2) / span.len()) as u8
            })
        })
        .collect()
}

/// The picture's foot dissolving downwards, `width` by [`Texels::below_rows`].
pub(super) fn below(picture: &Texels, ground: &[[u8; 4]]) -> Vec<u8> {
    dissolve(&picture.last_row(), ground, picture.below_rows())
        .concat()
        .concat()
}

/// The picture's left edge dissolving into black, [`Texels::left_columns`] by `height`, the
/// picture's own column at the right.
pub(super) fn left(picture: &Texels) -> Vec<u8> {
    let black = vec![[0, 0, 0, 255]; picture.height];
    let columns = dissolve(&picture.left_column(), &black, picture.left_columns());
    (0..picture.height)
        .flat_map(|y| columns.iter().rev().flat_map(move |column| column[y]))
        .collect()
}

/// The sheet rectangles a shown picture and its two fades are in.
#[derive(Debug, Clone, Copy)]
pub(super) struct Placed {
    /// The picture's size in texels.
    pub size: [f32; 2],
    /// The picture.
    pub picture: [f32; 4],
    /// [`below`], `None` where no ground is known.
    pub below: Option<[f32; 4]>,
    /// [`left`].
    pub left: [f32; 4],
}

impl Placed {
    /// Carries `picture`, the sprite that draws this over `rect`, `side` grid units past each
    /// side and `under` past the foot. Returns the sprites to draw after it.
    pub(super) fn carry(&self, picture: &mut Draw, side: f32, under: f32) -> Vec<Draw> {
        let Draw::Sprite { rect, uv, color } = picture else {
            return Vec::new();
        };
        let [width, height] = self.size;
        let [x, y, w, h] = *rect;
        let (gx, gy) = (w / width, h / height);
        let [u, v, uw, uh] = self.picture;
        let (tx, ty) = (uw / width, uh / height);
        let color = *color;
        let sprite = |rect: [f32; 4], uv: [f32; 4]| Draw::Sprite { rect, uv, color };
        let inset = INSET as f32;
        let mut out = Vec::new();
        if side > 0.0 {
            rect[0] = x + inset * gx;
            rect[2] = w - 2.0 * inset * gx;
            uv[0] = u + inset * tx;
            uv[2] = uw - 2.0 * inset * tx;
            let [lu, lv, luw, luh] = self.left;
            let columns = luw / tx;
            let start = x + (inset - columns) * gx;
            out.push(sprite(
                [start, y, columns * gx, h],
                [lu + 0.5 * tx, lv, luw - tx, luh],
            ));
            out.push(sprite(
                [x + w - inset * gx, y, inset * gx + side, h],
                [u + uw - (inset + 0.5) * tx, v, 0.0, uh],
            ));
        }
        if under > 0.0
            && let Some([bu, bv, buw, buh]) = self.below
        {
            rect[3] = h - inset * gy;
            uv[3] = uh - inset * ty;
            let foot = y + h - inset * gy;
            let fade = (buh - ty) / ty * gy;
            out.push(sprite(
                [x, foot, w, fade],
                [bu, bv + 0.5 * ty, buw, buh - ty],
            ));
            let rest = y + h + under - (foot + fade);
            if rest > 0.0 {
                out.push(sprite(
                    [x, foot + fade, w, rest],
                    [bu, bv + buh - 0.5 * ty, buw, 0.0],
                ));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests;
