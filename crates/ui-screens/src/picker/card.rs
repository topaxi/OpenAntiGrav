//! A plain rectangular picture cut to the shape of a disc still card
//! (`docs/architecture/menus.md`, "Own circuits in Pulse's Track Creation").

/// An RGBA8888 picture, row-major from the top left.
#[derive(Debug, Clone, Copy)]
pub struct Pixels<'a> {
    pub width: u32,
    pub height: u32,
    pub rgba: &'a [u8],
}

impl Pixels<'_> {
    fn at(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.width + x) * 4) as usize;
        [
            self.rgba[i],
            self.rgba[i + 1],
            self.rgba[i + 2],
            self.rgba[i + 3],
        ]
    }

    /// The mean colour of the texels in `x0..x1` by `y0..y1`, at least one texel.
    fn mean(&self, x0: f32, x1: f32, y0: f32, y1: f32) -> [u8; 3] {
        let span = |lo: f32, hi: f32, size: u32| {
            let first = (lo.floor().max(0.0) as u32).min(size - 1);
            first..(hi.ceil() as u32).clamp(first + 1, size)
        };
        let (mut sum, mut n) = ([0u32; 3], 0u32);
        for y in span(y0, y1, self.height) {
            for x in span(x0, x1, self.width) {
                let texel = self.at(x, y);
                for (sum, value) in sum.iter_mut().zip(texel) {
                    *sum += u32::from(value);
                }
                n += 1;
            }
        }
        sum.map(|s| (s / n) as u8)
    }
}

/// How many texels in from the outside a disc card's frame reaches: its white and the
/// anti-aliasing of its slopes.
const FRAME: i64 = 2;

/// A mask texel is frame white when every channel is above this.
const WHITE: u8 = 180;

/// `picture` in the shape of `mask`, the size of `mask`: it covers the box the mask's opaque
/// texels span (cropped about its centre, not stretched). Within [`FRAME`] texels of the outside
/// the card keeps the mask's alpha, which anti-aliases the slopes, and the mask's own colour
/// wherever that is white, which is the frame a disc still has baked in; a disc still has white
/// only in part of its slopes. Everywhere else the picture is opaque: a disc still's alpha also
/// dips there with its own content, not with the card's shape.
///
/// `None` when either is empty or the mask has no opaque texel.
#[must_use]
pub fn cut(mask: Pixels<'_>, picture: Pixels<'_>) -> Option<Vec<u8>> {
    let holds = |p: &Pixels<'_>| p.rgba.len() >= (p.width as usize) * (p.height as usize) * 4;
    if mask.width == 0 || mask.height == 0 || picture.width == 0 || picture.height == 0 {
        return None;
    }
    if !holds(&mask) || !holds(&picture) {
        return None;
    }
    let shaped = |x: i64, y: i64| {
        x >= 0
            && y >= 0
            && x < i64::from(mask.width)
            && y < i64::from(mask.height)
            && mask.at(x as u32, y as u32)[3] > 0
    };
    let inside = (0..mask.height)
        .flat_map(|y| (0..mask.width).map(move |x| (x, y)))
        .filter(|&(x, y)| mask.at(x, y)[3] > 0);
    let (lo, hi) = inside.fold(([u32::MAX; 2], [0u32; 2]), |(lo, hi), (x, y)| {
        (
            [lo[0].min(x), lo[1].min(y)],
            [hi[0].max(x + 1), hi[1].max(y + 1)],
        )
    });
    if lo[0] >= hi[0] {
        return None;
    }
    let area = [(hi[0] - lo[0]) as f32, (hi[1] - lo[1]) as f32];
    // Source texels per card texel: the smaller, so the picture covers the box.
    let step = (picture.width as f32 / area[0]).min(picture.height as f32 / area[1]);
    let origin = [
        (picture.width as f32 - area[0] * step) * 0.5,
        (picture.height as f32 - area[1] * step) * 0.5,
    ];
    let mut out = vec![0; (mask.width as usize) * (mask.height as usize) * 4];
    for y in lo[1]..hi[1] {
        for x in lo[0]..hi[0] {
            let [mr, mg, mb, alpha] = mask.at(x, y);
            if alpha == 0 {
                continue;
            }
            let (ix, iy) = (i64::from(x), i64::from(y));
            let frame =
                (-FRAME..=FRAME).any(|dx| (-FRAME..=FRAME).any(|dy| !shaped(ix + dx, iy + dy)));
            let [r, g, b] = if frame && mr.min(mg).min(mb) > WHITE {
                [mr, mg, mb]
            } else {
                let at = |v: u32, axis: usize| origin[axis] + (v - lo[axis]) as f32 * step;
                let (sx, sy) = (at(x, 0), at(y, 1));
                picture.mean(sx, sx + step, sy, sy + step)
            };
            let alpha = if frame { alpha } else { u8::MAX };
            let i = ((y * mask.width + x) * 4) as usize;
            out[i..i + 4].copy_from_slice(&[r, g, b, alpha]);
        }
    }
    Some(out)
}

/// `picture` covering a `width` by `height` card (cropped about its centre), with no shape of
/// its own: for a disc circuit whose still will not read, so there is no card to take one from.
#[must_use]
pub fn plain(width: u32, height: u32, picture: Pixels<'_>) -> Option<Vec<u8>> {
    let needed = (picture.width as usize) * (picture.height as usize) * 4;
    if width == 0 || height == 0 || needed == 0 || picture.rgba.len() < needed {
        return None;
    }
    let step = (picture.width as f32 / width as f32).min(picture.height as f32 / height as f32);
    let origin = [
        (picture.width as f32 - width as f32 * step) * 0.5,
        (picture.height as f32 - height as f32 * step) * 0.5,
    ];
    let mut out = Vec::with_capacity((width as usize) * (height as usize) * 4);
    for y in 0..height {
        for x in 0..width {
            let (sx, sy) = (origin[0] + x as f32 * step, origin[1] + y as f32 * step);
            let [r, g, b] = picture.mean(sx, sx + step, sy, sy + step);
            out.extend([r, g, b, u8::MAX]);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests;
