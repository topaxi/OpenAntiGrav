use oag_texture::fnt::{Font, Glyph};
use oag_title::hud::RasterText;

use crate::font::Atlas;
use crate::frontend::Align;
use crate::prompt::Substitution;
use crate::quads::{Faces, GlyphSlot, HudStretch, Line, Quad};

const FIFTY: RasterText = RasterText {
    raster: [512, 512],
    grid: [640, 448],
};
const SIXTY: RasterText = RasterText {
    raster: [640, 448],
    grid: [640, 448],
};

/// One 4x4 glyph `a` at texel (8, 8), a 9-texel advance and a bearing of 1, pad 2.
fn atlas() -> Atlas {
    Atlas::from_font(&Font {
        kerning: Vec::new(),
        line_height: 10,
        unknown: 0,
        width: 24,
        height: 24,
        palette: vec![[255, 255, 255, 255]; 16],
        indices: vec![1; 24 * 24],
        glyphs: vec![Glyph {
            codepoint: u16::from(b'a'),
            width: 4,
            height: 4,
            u0: 8,
            u1: 12,
            v0: 8,
            v1: 12,
            advance: 9,
            bearing: 1,
        }],
    })
    .with_border_extend(2)
}

fn quads(raster: RasterText, x: f32, y: f32, scale: f32, align: Align) -> Vec<Quad> {
    let (atlas, substitution) = (atlas(), Substitution::default());
    let mut quads = Vec::new();
    Faces {
        atlas: &atlas,
        face_atlas: None,
        face_role: None,
        buttons_atlas: None,
        buttons_role: "Buttons",
        substitution: &substitution,
        hud: HudStretch {
            raster_text: Some(raster),
            one_pass: true,
            ..HudStretch::default()
        },
    }
    .push_text(
        &mut quads,
        Line {
            slot: GlyphSlot::Primary,
            x,
            y,
            scale,
            color: [1.0, 0.5, 0.25, 0.75],
            border: [0.0, 0.0, 0.0, 0.25],
            align,
            text: "aaa",
        },
        None,
    );
    quads
}

/// Each quad's ink edge in pixels: its left past the pad and the half pixel.
fn inks(raster: RasterText, scale: f32, quads: &[Quad]) -> Vec<f32> {
    let across = raster.pixels_per_unit()[0];
    quads
        .iter()
        .map(|quad| quad.rect[0] * across + 0.5 + 2.0 * scale * across)
        .map(|pixel| (pixel * 1000.0).round() / 1000.0)
        .collect()
}

#[test]
fn every_ink_edge_is_rounded_up_to_a_pixel_of_the_50_hz_raster() {
    // x 23 is pixel 18.4, cut to 18. A 9-texel advance is 7.2 pixels: 8 apart once rounded up.
    let drawn = quads(FIFTY, 23.0, 0.0, 1.0, Align::Left);
    assert_eq!(inks(FIFTY, 1.0, &drawn), [18.0, 26.0, 34.0]);
    // At 60 Hz a pixel is a unit and a whole scale has nothing to round.
    let drawn = quads(SIXTY, 23.0, 0.0, 1.0, Align::Left);
    assert_eq!(inks(SIXTY, 1.0, &drawn), [23.0, 32.0, 41.0]);
}

#[test]
fn a_right_aligned_line_ends_its_measure_on_the_last_ink() {
    // The measure leaves the last glyph unrounded: 8 + 7.2 + 3.2 pixels back from pixel 461.
    let drawn = quads(FIFTY, 577.5, 0.0, 1.0, Align::Right);
    assert_eq!(drawn.len(), 3);
    assert_eq!(inks(FIFTY, 1.0, &drawn)[0], 443.0);
}

#[test]
fn the_quad_is_the_padded_cell_grown_half_a_pixel_and_half_a_texel() {
    let quad = quads(FIFTY, 0.0, 14.0, 1.0, Align::Left)[0];
    assert_eq!(quad.uv, [5.5, 5.5, 9.0, 9.0]);
    let [across, down] = FIFTY.pixels_per_unit();
    // Eight texels of 0.8 by 8/7 pixels, and one pixel; the top is y 14, pixel 16.
    assert!((quad.rect[2] * across - (8.0 * 0.8 + 1.0)).abs() < 1e-4);
    assert!((quad.rect[3] * down - (8.0 * 8.0 / 7.0 + 1.0)).abs() < 1e-4);
    assert!((quad.rect[1] * down - (16.0 - 2.0 * 8.0 / 7.0 - 0.5)).abs() < 1e-4);
}

#[test]
fn the_border_colour_is_ignored_for_black_at_the_texts_alpha() {
    let quad = quads(SIXTY, 0.0, 0.0, 1.0, Align::Left)[0];
    assert_eq!(quad.border, [0.0, 0.0, 0.0, 0.75]);
}
