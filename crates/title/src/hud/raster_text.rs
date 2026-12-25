//! The race text of a console that sets it on its own frame buffer's pixels.

/// How the original's text builder sets a string on a frame buffer whose pixels are not the
/// layout's units, in one pass (`docs/ghidra/functions/ps2-pulse-eu/hud-text.md`).
///
/// The anchor is cut to a whole unit and then to a whole pixel, the line's top is rounded up,
/// and **each glyph's ink edge is rounded up to a whole pixel** before the pen steps on, so a
/// line is wider than its advances. The quad is the cell grown by the face's
/// `borderExtendPixels` and half a pixel. The widget's `BorderColor` is stored and never read:
/// the face's own dark rim draws at the text's alpha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RasterText {
    /// The frame buffer, in pixels.
    pub raster: [u16; 2],
    /// The grid the layouts are authored in, drawn over the whole of [`Self::raster`].
    pub grid: [u16; 2],
}

impl RasterText {
    /// Pixels per layout unit, across and down.
    #[must_use]
    pub fn pixels_per_unit(&self) -> [f32; 2] {
        [0, 1].map(|axis| f32::from(self.raster[axis]) / f32::from(self.grid[axis]))
    }

    /// The whole pixel an authored coordinate lands on along `axis`.
    #[must_use]
    pub fn anchor(&self, axis: usize, units: f32) -> f32 {
        (units.trunc() * f32::from(self.raster[axis]) / f32::from(self.grid[axis])).trunc()
    }

    /// The top of a line anchored at `y`, `rise` units below its top, in units: a whole pixel.
    #[must_use]
    pub fn line_top(&self, y: f32, rise: f32) -> f32 {
        let down = self.pixels_per_unit()[1];
        (self.anchor(1, y) - rise * down).ceil() / down
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAL: RasterText = RasterText {
        raster: [512, 512],
        grid: [640, 448],
    };

    #[test]
    fn an_anchor_is_cut_twice_and_a_top_rounded_up() {
        assert_eq!(PAL.pixels_per_unit()[0], 0.8);
        // 390 units are 312 pixels; 61 are 69.7.
        assert_eq!(PAL.anchor(0, 390.0), 312.0);
        assert_eq!(PAL.anchor(1, 61.9), 69.0);
        // A 25 px line anchored by its bottom: 69 - 28.57 is 40.43, drawn from 41.
        assert_eq!(PAL.line_top(61.0, 25.0) * 8.0 / 7.0, 41.0);
    }
}
