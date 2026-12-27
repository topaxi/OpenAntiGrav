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

/// `picture` in the shape of `mask`, the size of `mask`: it covers the box the mask's opaque
/// texels span (cropped about its centre, not stretched), takes the mask's alpha, and its outer
/// ring of texels is white, the border a disc still has baked in.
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
    let opaque = |x: i64, y: i64| {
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
            let alpha = mask.at(x, y)[3];
            if alpha == 0 {
                continue;
            }
            let (ix, iy) = (i64::from(x), i64::from(y));
            let rim = [(-1, 0), (1, 0), (0, -1), (0, 1)]
                .iter()
                .any(|(dx, dy)| !opaque(ix + dx, iy + dy));
            let [r, g, b] = if rim {
                [0xff; 3]
            } else {
                let at = |v: u32, axis: usize| origin[axis] + (v - lo[axis]) as f32 * step;
                let (sx, sy) = (at(x, 0), at(y, 1));
                picture.mean(sx, sx + step, sy, sy + step)
            };
            let i = ((y * mask.width + x) * 4) as usize;
            out[i..i + 4].copy_from_slice(&[r, g, b, alpha]);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests;
