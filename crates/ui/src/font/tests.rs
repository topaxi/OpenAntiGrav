use super::*;

#[test]
fn every_glyph_is_five_by_seven() {
    for (ch, rows) in GLYPHS {
        for (row, art) in rows.iter().enumerate() {
            assert_eq!(
                art.len(),
                GLYPH_WIDTH as usize,
                "glyph {ch:?} row {row} is {:?}",
                art
            );
            assert!(
                art.bytes().all(|b| b == b' ' || b == b'#'),
                "glyph {ch:?} row {row} has something other than space and hash"
            );
        }
    }
}

#[test]
fn no_glyph_is_defined_twice() {
    let mut seen: Vec<char> = GLYPHS.iter().map(|(c, _)| *c).collect();
    let before = seen.len();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), before);
}

#[test]
fn the_atlas_has_a_cell_for_every_glyph_and_one_solid_texel() {
    let atlas = Atlas::build();
    assert_eq!(atlas.width, (GLYPHS.len() as u32 + 1) * CELL);
    for (ch, _) in GLYPHS {
        assert!(atlas.cell(*ch).is_some(), "no cell for {ch:?}");
    }
    let at = (atlas.solid.y * atlas.width + atlas.solid.x) as usize;
    assert_eq!(atlas.coverage[at], 0xff);
}

#[test]
fn lowercase_folds_to_uppercase() {
    let atlas = Atlas::build();
    assert_eq!(atlas.cell('a'), atlas.cell('A'));
}

/// This test used to assert the opposite, and the opposite was the bug: a
/// cedilla with no glyph took its `c` with it, so `Français` measured one
/// glyph short and drew as `FRANAIS`.
#[test]
fn a_missing_glyph_never_costs_a_whole_letter() {
    let atlas = Atlas::build();
    assert!(atlas.cell('\u{e7}').is_some(), "c-cedilla must resolve");
    assert_eq!(
        measure(&atlas, "Francais"),
        measure(&atlas, "Français"),
        "the accented and unaccented spellings occupy the same width"
    );
}

/// Characters genuinely outside a Latin alphabet are still skipped. There is
/// no sensible base letter for them and inventing a placeholder box would be
/// worse than a gap.
#[test]
fn characters_outside_latin_are_still_skipped() {
    let atlas = Atlas::build();
    for ch in ['\u{3042}', '\u{4e2d}', '\u{444}'] {
        assert_eq!(atlas.cell(ch), None, "{ch:?} has no base letter");
    }
}

#[test]
fn measuring_counts_advance_not_ink() {
    let atlas = Atlas::build();
    assert_eq!(measure(&atlas, ""), 0.0);
    assert_eq!(measure(&atlas, "AB"), 12.0);
}

fn face() -> oag_texture::fnt::Font {
    oag_texture::fnt::Font {
        kerning: Vec::new(),
        line_height: 12,
        unknown: 0,
        width: 16,
        height: 8,
        palette: vec![[0, 0, 0, 0], [200, 200, 200, 255], [40, 40, 40, 255]],
        indices: vec![0; 16 * 8],
        glyphs: vec![oag_texture::fnt::Glyph {
            codepoint: u16::from(b'A'),
            width: 4,
            height: 4,
            u0: 2,
            u1: 6,
            v0: 1,
            v1: 5,
            advance: 5,
            bearing: 0,
        }],
    }
}

fn picture(width: u32, height: u32, grey: impl Fn(u32, u32) -> u8) -> oag_texture::replacer::Image {
    oag_texture::replacer::Image {
        width,
        height,
        rgba: (0..width * height)
            .flat_map(|at| {
                let (x, y) = (at % width, at / width);
                [
                    grey(x, y),
                    grey(x, y),
                    grey(x, y),
                    if x == 9 && y == 5 { 255 } else { 0 },
                ]
            })
            .collect(),
    }
}

#[test]
fn a_pack_picture_keeps_every_glyph_its_size_and_gains_texels() {
    let atlas = Atlas::from_replaced_font(&face(), &picture(64, 32, |_, _| 255)).unwrap();
    assert_eq!(
        (atlas.width, atlas.height),
        (64, 32 + 2),
        "the picture and the solid rows"
    );
    assert_eq!(atlas.texel_scale, 0.25);
    assert_eq!(atlas.line_height, 12.0, "grid units, unchanged");
    let cell = atlas.cell('A').unwrap();
    assert_eq!((cell.x, cell.y, cell.width, cell.height), (8, 4, 16, 16));
    assert_eq!(cell.advance, 20.0);
    assert_eq!(
        measure(&atlas, "A"),
        5.0,
        "the pen moves as far as the disc's face does"
    );
    assert_eq!(
        atlas.coverage[5 * 64 + 9],
        255,
        "coverage is the picture's alpha"
    );
    assert_eq!(atlas.coverage[5 * 64 + 10], 0);
    assert!(
        !atlas.is_outlined(),
        "a picture of one grey has no outline to mix in"
    );
}

#[test]
fn a_picture_with_two_greys_under_ink_is_outlined() {
    let two = |x: u32, _| if x < 9 { 40 } else { 255 };
    let mut picture = picture(32, 16, two);
    picture.rgba[(5 * 32 + 8) * 4 + 3] = 255;
    let atlas = Atlas::from_replaced_font(&face(), &picture).unwrap();
    assert!(atlas.is_outlined());
    assert_eq!(atlas.luma[5 * 32 + 8], 40);
}

#[test]
fn a_rounded_edge_grey_is_not_an_outline_and_transparent_texels_carry_no_body() {
    let mut picture = picture(32, 16, |_, _| 255);
    let edge = (5 * 32 + 8) * 4;
    picture.rgba[edge] = 254;
    picture.rgba[edge + 3] = 254;
    let atlas = Atlas::from_replaced_font(&face(), &picture).unwrap();
    assert!(
        !atlas.is_outlined(),
        "red 254 under alpha 254 is the upscaler's rounding, not a second grey"
    );
    assert_eq!(atlas.luma[5 * 32 + 8], 254);
    assert_eq!(atlas.luma[5 * 32 + 9], 255, "opaque ink keeps its grey");
    assert_eq!(
        atlas.luma[0], 0,
        "a white texel under zero alpha is no body"
    );
}

#[test]
fn a_picture_that_is_not_a_whole_multiple_is_refused() {
    let face = face();
    for (width, height) in [(33, 16), (32, 17), (32, 8 * 3)] {
        assert!(
            Atlas::from_replaced_font(&face, &picture(width, height, |_, _| 255)).is_err(),
            "{width}x{height} is not one factor on both axes"
        );
    }
    // The size is read before any pixel is, so a picture too big for a texture is refused
    // without allocating it.
    let huge = oag_texture::replacer::Image {
        width: 16 * 1024,
        height: 8 * 1024,
        rgba: Vec::new(),
    };
    assert!(Atlas::from_replaced_font(&face, &huge).is_err());
}

#[test]
fn a_space_is_a_real_glyph_so_it_takes_width() {
    let atlas = Atlas::build();
    assert!(atlas.cell(' ').is_some());
    assert_eq!(measure(&atlas, "A B"), 18.0);
}

/// The run of a string is the pen steps of [`pen_step`] and ends at the last glyph's quad ([`snapped_quad`]).
#[test]
fn a_snapped_run_ends_on_the_last_glyphs_snapped_ink() {
    let atlas = Atlas::build();
    let cell = atlas.cell('A').expect("a glyph");
    let run = snapped_run(&atlas, "AAA", 0.7);
    let (mut x, mut right) = (0.0, 0.0);
    for _ in 0..3 {
        let quad = snapped_quad(&cell, 0.7, x);
        right = quad.left + quad.width;
        x = pen_step(&cell, 0.7, x, true).1;
    }
    assert_eq!((run.end, run.ink_right), (x, right));
    assert_eq!(run_width(&atlas, "AAA", 0.7, Pens::Snapped), run.ink_right);
    assert_eq!(run_width(&atlas, "AAA", 0.7, Pens::Advance), 18.0 * 0.7);
    assert_eq!(snapped_run(&atlas, "", 0.7).ink_right, 0.0);
}

/// Pure's `Stats` glyphs: advance 9, left bearing 1, drawn at 0.8. The pen steps 8 whole
/// pixels a glyph from a whole-pixel origin, where the unsnapped pen steps 7.2.
#[test]
fn a_snapped_pen_steps_up_to_whole_pixels_and_an_unsnapped_one_does_not() {
    let cell = Cell {
        advance: 9.0,
        bearing: 1.0,
        ..Atlas::build().cell('A').expect("a glyph")
    };
    let walk = |snap: bool| {
        let mut x = 249.0;
        (0..4)
            .map(|_| {
                let (left, next) = pen_step(&cell, 0.8, x, snap);
                x = next;
                left
            })
            .collect::<Vec<f32>>()
    };
    assert_eq!(walk(true), [250.0, 258.0, 266.0, 274.0]);
    let loose = walk(false);
    assert!(
        loose[1] - loose[0] < 7.3 && loose[1] - loose[0] > 7.1,
        "{loose:?}"
    );
}
