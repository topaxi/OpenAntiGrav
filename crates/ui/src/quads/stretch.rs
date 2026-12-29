//! How a raster HUD is stretched: the whole-texel sizes `integer` draws at and the pen rules
//! a title's HUD text takes.

use oag_display::display::{HudScale, integer_factor};

/// A renderer's HUD stretch: the mode, and how many output pixels one grid
/// unit covers this frame.
#[derive(Debug, Clone, Copy)]
pub struct HudStretch {
    pub mode: HudScale,
    /// Output pixels per grid unit of the fitted viewport, measured by
    /// the renderer at the top of every frame. Zero until the first.
    pub pixels_per_grid: f32,
    /// Whether each glyph's advance is rounded to a whole pixel, see
    /// `Renderer::set_whole_pixel_advances`.
    pub whole_advances: bool,
    /// Whether each glyph's ink edge steps up to a whole grid unit, see
    /// `Renderer::set_snapped_pens`.
    pub snapped_pens: bool,
    /// With [`Self::snapped_pens`], whether each glyph keeps its fractional size on the snapped
    /// pen instead of the whole-unit sprite: a screen that draws the grid below one pixel a unit
    /// can lose a one-unit sprite.
    pub unsnapped_quads: bool,
    /// Whether the pen starts at the first glyph's ink and steps by bearing, see
    /// `Renderer::set_bearing_pens`.
    pub bearing_pens: bool,
    /// Whether right- and centre-aligned text ends on its last glyph's ink, see
    /// `Renderer::set_ink_aligned_text`.
    pub ink_aligned: bool,
    /// Whether a glyph quad is its cell grown half a grid unit, see
    /// `Renderer::set_half_unit_glyph_quads`.
    pub half_unit_glyphs: bool,
    /// Whether the pens round up as Pure's HUD text does, see `Renderer::set_ceiled_pens`.
    pub ceiled_pens: bool,
    /// The texels the line's top rises before a string's origin is cut to whole pixels, see
    /// `Renderer::set_whole_pixel_text`; `None` lays text out on fractional pens.
    pub whole_pixel_text: Option<u8>,
    /// Text set on the console's own pixels in one pass, in place of every rule above. See
    /// [`oag_title::hud::RasterText`].
    pub raster_text: Option<oag_title::hud::RasterText>,
    /// Whether text draws in one pass in its own colour, see `Renderer::set_one_pass_text`.
    pub one_pass: bool,
}

impl Default for HudStretch {
    fn default() -> Self {
        Self {
            mode: HudScale::Linear,
            pixels_per_grid: 0.0,
            whole_advances: false,
            snapped_pens: false,
            unsnapped_quads: false,
            bearing_pens: false,
            ink_aligned: false,
            half_unit_glyphs: false,
            ceiled_pens: false,
            whole_pixel_text: None,
            raster_text: None,
            one_pass: false,
        }
    }
}

impl HudStretch {
    /// The pen's step past a glyph of `advance` grid units.
    pub fn advance(&self, advance: f32) -> f32 {
        if self.whole_advances {
            advance.round()
        } else {
            advance
        }
    }

    /// Takes every text rule of a title's race HUD, from its [`oag_title::HudArt`].
    pub fn take_hud_text(&mut self, art: &oag_title::HudArt) {
        self.ceiled_pens = art.ceiled_pens;
        self.whole_advances = art.raster && !art.ceiled_pens;
        self.ink_aligned = art.ink_aligned_text;
        self.half_unit_glyphs = art.half_unit_glyph_quads;
        self.raster_text = art.raster_text.map(|text| text.value);
        self.one_pass = art.raster_text.is_some();
        self.whole_pixel_text = art.whole_pixel_text.map(|text| text.value.top_texels);
    }

    /// The `text scale` an `integer` HUD draws a texel run at, so that each
    /// atlas texel covers a whole number of pixels. `scale` unchanged for any
    /// other mode and for a texel shown under one pixel.
    pub fn text_scale(&self, texel: f32, scale: f32) -> f32 {
        if !self.mode.snaps_geometry() || self.pixels_per_grid <= 0.0 {
            return scale;
        }
        match integer_factor(scale * texel * self.pixels_per_grid) {
            Some(factor) => factor / (self.pixels_per_grid * texel),
            None => scale,
        }
    }

    /// `value` (grid units) moved onto a whole output pixel, for `integer`.
    pub fn snap(&self, value: f32) -> f32 {
        if self.mode.snaps_geometry() && self.pixels_per_grid > 0.0 {
            (value * self.pixels_per_grid).round() / self.pixels_per_grid
        } else {
            value
        }
    }

    /// How a text's pen is laid out, the choice every measure of a draw shares
    /// ([`crate::font::Pens`]): a snapped pen first, whole-pixel advances keep their own law.
    pub fn pens(&self) -> crate::font::Pens {
        if self.ceiled_pens {
            // Pure's HUD measure is the bearing walk (`Text_MeasureString`), ceiled per glyph.
            crate::font::Pens::Bearing
        } else if self.whole_advances && !self.snapped_pens {
            crate::font::Pens::Advance
        } else {
            crate::font::Pens::of(self.snapped_pens, self.bearing_pens)
        }
    }

    /// The `hud` uniform `ui.wesl` reads.
    pub fn uniform(&self) -> [f32; 4] {
        let sharp = f32::from(u8::from(self.mode.is_sharp_bilinear()));
        [self.pixels_per_grid, sharp, 0.0, 0.0]
    }
}
