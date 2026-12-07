//! How [`Renderer`] stretches a raster HUD: the sampler a mode wants, the
//! whole-texel sizes `integer` draws at, and the pixels-per-grid-unit both
//! need.
//!
//! The decision of *which* titles get a mode is `oag_title::HudArt::raster`,
//! made by the overlay that owns the renderer; this module only carries it
//! out. A renderer nobody calls [`Renderer::set_hud_scale`] on stays
//! [`HudScale::Linear`], which is every menu and every non-raster HUD.

use oag_display::display::{HudScale, integer_factor};

use super::*;

/// A renderer's HUD stretch: the mode, and how many output pixels one grid
/// unit covers this frame.
#[derive(Debug, Clone, Copy)]
pub(super) struct HudStretch {
    pub(super) mode: HudScale,
    /// Output pixels per grid unit of the fitted viewport, measured by
    /// [`Self::measure`] at the top of every frame. Zero until the first.
    pub(super) pixels_per_grid: f32,
    /// Whether each glyph's advance is rounded to a whole pixel, see
    /// [`Renderer::set_whole_pixel_advances`].
    pub(super) whole_advances: bool,
    /// Whether each glyph's ink edge steps up to a whole grid unit, see
    /// [`Renderer::set_snapped_pens`].
    pub(super) snapped_pens: bool,
    /// Whether the pen starts at the first glyph's ink and steps by bearing, see
    /// [`Renderer::set_bearing_pens`].
    pub(super) bearing_pens: bool,
    /// Whether right- and centre-aligned text ends on its last glyph's ink, see
    /// [`Renderer::set_ink_aligned_text`].
    pub(super) ink_aligned: bool,
    /// Whether a glyph quad is its cell grown half a grid unit, see
    /// [`Renderer::set_half_unit_glyph_quads`].
    pub(super) half_unit_glyphs: bool,
    /// Whether the pens round up as Pure's HUD text does, see [`Renderer::set_ceiled_pens`].
    pub(super) ceiled_pens: bool,
    /// The texels the line's top rises before a string's origin is cut to whole pixels, see
    /// [`Renderer::set_whole_pixel_text`]; `None` lays text out on fractional pens.
    pub(super) whole_pixel_text: Option<u8>,
}

impl Default for HudStretch {
    fn default() -> Self {
        Self {
            mode: HudScale::Linear,
            pixels_per_grid: 0.0,
            whole_advances: false,
            snapped_pens: false,
            bearing_pens: false,
            ink_aligned: false,
            half_unit_glyphs: false,
            ceiled_pens: false,
            whole_pixel_text: None,
        }
    }
}

impl HudStretch {
    /// The pen's step past a glyph of `advance` grid units.
    pub(super) fn advance(&self, advance: f32) -> f32 {
        if self.whole_advances {
            advance.round()
        } else {
            advance
        }
    }

    /// Pixels per grid unit once `space` is letterboxed into `viewport`.
    pub(super) fn measure(space: Space, viewport: (f32, f32, f32, f32)) -> f32 {
        let [scale_x, _] =
            letterbox_in((viewport.2 as u32, viewport.3 as u32), space.display_aspect);
        viewport.2 * scale_x / space.size.0
    }

    /// The `text scale` an `integer` HUD draws a texel run at, so that each
    /// atlas texel covers a whole number of pixels. `scale` unchanged for any
    /// other mode and for a texel shown under one pixel.
    pub(super) fn text_scale(&self, texel: f32, scale: f32) -> f32 {
        if !self.mode.snaps_geometry() || self.pixels_per_grid <= 0.0 {
            return scale;
        }
        match integer_factor(scale * texel * self.pixels_per_grid) {
            Some(factor) => factor / (self.pixels_per_grid * texel),
            None => scale,
        }
    }

    /// `value` (grid units) moved onto a whole output pixel, for `integer`.
    pub(super) fn snap(&self, value: f32) -> f32 {
        if self.mode.snaps_geometry() && self.pixels_per_grid > 0.0 {
            (value * self.pixels_per_grid).round() / self.pixels_per_grid
        } else {
            value
        }
    }

    /// How a text's pen is laid out, the choice every measure of a draw shares
    /// ([`oag_ui::font::Pens`]): a snapped pen first, whole-pixel advances keep their own law.
    pub(super) fn pens(&self) -> oag_ui::font::Pens {
        if self.ceiled_pens {
            // Pure's HUD measure is the bearing walk (`Text_MeasureString`), ceiled per glyph.
            oag_ui::font::Pens::Bearing
        } else if self.whole_advances && !self.snapped_pens {
            oag_ui::font::Pens::Advance
        } else {
            oag_ui::font::Pens::of(self.snapped_pens, self.bearing_pens)
        }
    }

    /// The `hud` uniform `ui.wesl` reads.
    pub(super) fn uniform(&self) -> [f32; 4] {
        let sharp = f32::from(u8::from(self.mode.is_sharp_bilinear()));
        [self.pixels_per_grid, sharp, 0.0, 0.0]
    }
}

/// Resizes every plain sprite quad to a whole number of pixels per texel on
/// each axis, anchored at its top left on a whole pixel.
///
/// Only quads that are a straight crop of the sheet: not rotated, tiled or
/// chamfered, and not a text or fill quad (text is sized as it is laid out,
/// see [`HudStretch::text_scale`]). A quad whose axis shows a texel under one
/// pixel keeps that axis.
pub(super) fn snap_sprites(quads: &mut [Quad], pixels_per_grid: f32) {
    if pixels_per_grid <= 0.0 {
        return;
    }
    let snapped = |value: f32| (value * pixels_per_grid).round() / pixels_per_grid;
    for quad in quads {
        let sprite = quad.mode == MODE_SPRITE || quad.mode == MODE_SPRITE_ADDITIVE;
        let plain = quad.rotation == 0.0 && quad.tile[0] <= 0.0 && quad.chamfer == [0.0, 0.0];
        if !(sprite && plain && quad.uv[2] > 0.0 && quad.uv[3] > 0.0) {
            continue;
        }
        let fit = |size: f32, texels: f32| {
            integer_factor(size * pixels_per_grid / texels)
                .map_or(size, |factor| texels * factor / pixels_per_grid)
        };
        quad.rect = [
            snapped(quad.rect[0]),
            snapped(quad.rect[1]),
            fit(quad.rect[2], quad.uv[2]),
            fit(quad.rect[3], quad.uv[3]),
        ];
    }
}

impl Renderer {
    /// Every text rule of a title's race HUD, from its [`oag_title::HudArt`].
    pub fn set_hud_text(&mut self, art: &oag_title::HudArt) {
        self.set_ceiled_pens(art.ceiled_pens);
        self.set_whole_pixel_advances(art.raster && !art.ceiled_pens);
        self.set_ink_aligned_text(art.ink_aligned_text);
        self.set_half_unit_glyph_quads(art.half_unit_glyph_quads);
        self.set_whole_pixel_text(art.whole_pixel_text.map(|text| text.value.top_texels));
    }

    /// The `(rect, uv)` of the glyph quads the last draw built: grid units and atlas texels.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn text_quads(&self) -> Vec<([f32; 4], [f32; 4])> {
        self.quads
            .iter()
            .filter(|quad| quad.mode == super::quad::MODE_ATLAS)
            .map(|quad| (quad.rect, quad.uv))
            .collect()
    }

    /// Lays text out as Pure's `Text_BuildGlyphQuads` (`HudArt::ceiled_pens`): see that field.
    pub fn set_ceiled_pens(&mut self, on: bool) {
        self.hud.ceiled_pens = on;
    }

    /// Steps the pen a whole pixel per glyph, as the PSP's HUD text does.
    ///
    /// **Measured on Pulse (PSP)**: a GE list of a Time Trial grid has the
    /// `0.00.00` of the best-lap row at pens 34.5, 44.5, 48.5, 58.5, 68.5, 72.5
    /// and 82.5 - steps of 10 and 4 where the face's advances at scale 0.6 are
    /// 9.6 and 3.6 - and `0 kmh` and the lap counter step the same way, so each
    /// advance is `round(advance * scale)`. Called for a title whose HUD is
    /// raster art (`HudArt::raster`: Pulse), unless it has its own pens
    /// (`HudArt::ceiled_pens`: Pure).
    pub fn set_whole_pixel_advances(&mut self, on: bool) {
        self.hud.whole_advances = on;
    }

    /// Steps each glyph's ink edge up to a whole grid unit ([`oag_ui::font::pen_step`]), as Pure's
    /// front end does (`oag_title::MenuSkin::snapped_pens`). Set for the front end's renderer
    /// only; the race HUD takes its rules from [`Self::set_hud_text`].
    pub fn set_snapped_pens(&mut self, on: bool) {
        self.hud.snapped_pens = on;
    }

    /// Starts each text's first glyph's ink at its x and sits every later glyph's ink its bearing
    /// right of the pen (`oag_title::MenuSkin::bearing_pens`), where the pen otherwise steps by the
    /// advance alone. Ignored while [`Self::set_snapped_pens`] or whole-pixel advances are on.
    pub fn set_bearing_pens(&mut self, on: bool) {
        self.hud.bearing_pens = on;
    }

    /// Whether the snapped pens are on ([`Self::set_snapped_pens`]).
    #[cfg(test)]
    #[must_use]
    pub(crate) fn snapped_pens(&self) -> bool {
        self.hud.snapped_pens
    }

    /// Ends right- and centre-aligned text on its last glyph's ink rather than its advance
    /// (`HudArt::ink_aligned_text`): the width an alignment uses loses that glyph's trailing
    /// bearing. Pulse's right-aligned rule rides on [`Self::set_whole_pixel_advances`] instead.
    pub fn set_ink_aligned_text(&mut self, on: bool) {
        self.hud.ink_aligned = on;
    }

    /// Draws each glyph as its cell grown half a grid unit on every side, with the uv grown half a
    /// texel (`HudArt::half_unit_glyph_quads`), in place of the face's `borderExtendPixels` scaled
    /// with the text.
    /// Lays text out as 2048's text builder does (`HudArt::whole_pixel_text`): the ink-aligned,
    /// kerned origin cut to whole pixels, the line's top `top_texels` texels higher before its cut.
    /// Ignored while snapped, bearing or whole-pixel pens are on.
    pub fn set_whole_pixel_text(&mut self, top_texels: Option<u8>) {
        self.hud.whole_pixel_text = top_texels;
    }

    pub fn set_half_unit_glyph_quads(&mut self, on: bool) {
        self.hud.half_unit_glyphs = on;
    }

    /// Draws this renderer's atlases and sprites the way `mode` asks. Only
    /// the HUD's own renderers call it, and only for a title whose HUD is
    /// raster art.
    ///
    /// `integer` and `nearest` swap the glyph atlas's and the sprite sheet's
    /// samplers to nearest; `sharp-bilinear` keeps them linear and the shader
    /// blends only the last pixel of each texel. The built-in 5x7 set is
    /// nearest whatever this says. Rebuilds the bind group, so call it at
    /// setup rather than per frame.
    pub fn set_hud_scale(&mut self, device: &wgpu::Device, mode: HudScale) {
        self.hud.mode = mode;
        let filter = if mode.samples_nearest() {
            wgpu::FilterMode::Nearest
        } else {
            wgpu::FilterMode::Linear
        };
        let make = |label| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some(label),
                mag_filter: filter,
                min_filter: filter,
                ..Default::default()
            })
        };
        if self.atlas.is_real() {
            self.atlas_sampler = make("atlas");
        }
        self.sprite_sampler = make("sprites");
        self.ui_bind_group = ui_bind_group(
            device,
            &self.ui_layout,
            &self.uniform_buffer,
            &self.atlas_view,
            &self.atlas_sampler,
            &self.sprite_view,
            &self.sprite_sampler,
            &self.face_view,
            &self.face_sampler,
            &self.buttons_view,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn integer_at(pixels_per_grid: f32) -> HudStretch {
        HudStretch {
            mode: HudScale::Integer,
            pixels_per_grid,
            ..HudStretch::default()
        }
    }

    fn sprite(rect: [f32; 4], uv: [f32; 4]) -> Quad {
        Quad {
            rect,
            uv,
            color: [1.0; 4],
            border: [1.0; 4],
            mode: MODE_SPRITE,
            rotation: 0.0,
            chamfer: [0.0, 0.0],
            tile: [0.0, 0.0],
            warp: [0.0; 4],
        }
    }

    #[test]
    fn a_1080p_screen_covers_one_grid_unit_with_just_under_four_pixels() {
        let space = Space::PSP;
        let s = HudStretch::measure(space, (0.0, 0.0, 1920.0, 1080.0));
        assert!(
            (s - 1080.0 / 272.0).abs() < 1e-4,
            "the grid's 272 rows fill the height: {s}"
        );
        // A 16:10 Steam Deck panel letterboxes the 16:9 grid: width-limited.
        let deck = HudStretch::measure(space, (0.0, 0.0, 1280.0, 800.0));
        assert!((deck - 1280.0 / 480.0).abs() < 1e-3, "{deck}");
    }

    #[test]
    fn integer_text_covers_a_whole_number_of_pixels_per_texel() {
        let stretch = integer_at(1080.0 / 272.0);
        let scale = stretch.text_scale(1.0, 1.0);
        let pixels = scale * stretch.pixels_per_grid;
        assert!(
            (pixels - 4.0).abs() < 1e-3,
            "3.97 px per texel is 4 within the tolerance: {pixels}"
        );
        let small = stretch.text_scale(1.0, 0.6);
        assert!(
            (small * stretch.pixels_per_grid - 2.0).abs() < 1e-3,
            "0.6 x 3.97 = 2.4 floors to 2"
        );
    }

    #[test]
    fn every_other_mode_leaves_text_and_positions_alone() {
        for mode in [HudScale::Linear, HudScale::Nearest, HudScale::SharpBilinear] {
            let stretch = HudStretch {
                mode,
                pixels_per_grid: 3.97,
                ..HudStretch::default()
            };
            assert_eq!(stretch.text_scale(1.0, 0.8), 0.8);
            assert_eq!(stretch.snap(12.34), 12.34);
        }
    }

    #[test]
    fn a_sprite_drawn_at_native_size_snaps_to_whole_texels_on_a_whole_pixel() {
        let pixels_per_grid = 3.5;
        let mut quads = [sprite([10.3, 5.2, 40.0, 20.0], [8.0, 8.0, 40.0, 20.0])];
        snap_sprites(&mut quads, pixels_per_grid);
        let [x, y, w, h] = quads[0].rect;
        assert!(
            ((w * pixels_per_grid) - 120.0).abs() < 1e-2,
            "40 texels x 3 px"
        );
        assert!(
            ((h * pixels_per_grid) - 60.0).abs() < 1e-2,
            "20 texels x 3 px"
        );
        assert!((x * pixels_per_grid - (x * pixels_per_grid).round()).abs() < 1e-3);
        assert!((y * pixels_per_grid - (y * pixels_per_grid).round()).abs() < 1e-3);
    }

    #[test]
    fn rotated_tiled_and_text_quads_are_left_as_laid_out() {
        let mut rotated = sprite([1.0, 1.0, 40.0, 20.0], [0.0, 0.0, 40.0, 20.0]);
        rotated.rotation = 0.5;
        let mut tiled = sprite([1.0, 1.0, 40.0, 20.0], [0.0, 0.0, 40.0, 20.0]);
        tiled.tile = [2.0, 2.0];
        let mut glyph = sprite([1.3, 1.3, 40.0, 20.0], [0.0, 0.0, 40.0, 20.0]);
        glyph.mode = MODE_ATLAS;
        let mut quads = [rotated, tiled, glyph];
        let before: Vec<[f32; 4]> = quads.iter().map(|q| q.rect).collect();
        snap_sprites(&mut quads, 3.97);
        let after: Vec<[f32; 4]> = quads.iter().map(|q| q.rect).collect();
        assert_eq!(before, after);
    }

    #[test]
    fn whole_pixel_advances_are_the_psp_steps_of_the_best_lap_row() {
        let on = HudStretch {
            whole_advances: true,
            ..HudStretch::default()
        };
        // `0.00.00` at scale 0.6, read off the original's GE list: 10, 4, 10, 10, 4, 10.
        let steps: Vec<f32> = [16.0, 6.0, 16.0, 16.0, 6.0, 16.0]
            .iter()
            .map(|advance| on.advance(advance * 0.6))
            .collect();
        assert_eq!(steps, [10.0, 4.0, 10.0, 10.0, 4.0, 10.0]);
        assert!((HudStretch::default().advance(9.6) - 9.6).abs() < 1e-6);
    }
}
