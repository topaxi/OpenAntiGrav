//! [`super::wrap`]: the words a label keeps and the width it keeps them within.

use super::*;

/// Every line fits, and nothing is lost or duplicated in the middle.
#[test]
fn wrapping_fits_every_line_and_keeps_every_word() {
    let atlas = Atlas::build();
    let text = "Actuating the left or right airbrake through a corner turns tighter \
                without shedding speed";
    let lines = wrap(&atlas, text, 1.0, 200.0);
    assert!(lines.len() > 1, "{lines:?}");
    for line in &lines {
        assert!(
            measure(&atlas, line) <= 200.0,
            "{line:?} is {} wide",
            measure(&atlas, line)
        );
    }
    assert_eq!(
        lines.join(" "),
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    );
}

/// A path wider than the column breaks after its separators, and a name too long for a line
/// breaks between its characters; nothing is lost.
#[test]
fn a_path_wider_than_the_column_breaks_at_its_separators() {
    let atlas = Atlas::build();
    let path = "/home/someone/games/roms/psp/a-very-long-disc-image-name-indeed.chd";
    let lines = wrap(&atlas, path, 1.0, 150.0);
    assert!(lines.len() > 1, "{lines:?}");
    for line in &lines {
        assert!(measure(&atlas, line) <= 150.0, "{line:?}");
    }
    assert_eq!(lines.concat(), path);
}

/// A word that cannot fit is left over-long rather than cut in half or
/// dropped.
#[test]
fn a_word_wider_than_the_column_is_kept_whole() {
    let atlas = Atlas::build();
    let lines = wrap(&atlas, "antigravitational", 1.0, 10.0);
    assert_eq!(lines, ["antigravitational"]);
}

/// A snapped pen steps up to a whole unit before each glyph, so a line is wider than its fractional
/// advance sum says: at 0.7 the five glyphs of `aa bb` measure 21 and draw 23.5 wide. A limit
/// between the two keeps the line whole by the first measure and breaks it by the second.
#[test]
fn a_snapped_pen_breaks_a_line_the_fractional_one_keeps() {
    let atlas = Atlas::build();
    assert_eq!(wrap(&atlas, "aa bb", 0.7, 22.0), ["aa bb"]);
    assert_eq!(
        wrap_pens(&atlas, "aa bb", 0.7, 22.0, Pens::Advance),
        ["aa bb"]
    );
    assert_eq!(
        wrap_pens(&atlas, "aa bb", 0.7, 22.0, Pens::Snapped),
        ["aa", "bb"]
    );
}

/// Pure's glyph is a PSP sprite: it starts at the pen rounded up and is the box's size at the scale
/// rounded down, so a `Stats` glyph (box 7 by 14 texels) at 0.8 is 5 by 11 pixels from x 249 and
/// the next pen (256.4) starts the next quad at 257. The run's ink edge is the last quad's right.
#[test]
fn a_snapped_glyph_is_a_whole_pixel_quad_from_the_pen_and_the_run_ends_at_its_right() {
    let atlas = Atlas::build();
    let cell = Cell {
        width: 7,
        height: 14,
        advance: 9.0,
        bearing: 1.0,
        ..atlas.cell('A').expect("a glyph")
    };
    assert_eq!(
        snapped_quad(&cell, 0.8, 249.0),
        SnappedQuad {
            left: 249.0,
            width: 5.0,
            height: 11.0,
            u_span: 8.0 * 5.0 / 5.6,
            v_span: 15.0 * 11.0 / 11.2,
        }
    );
    assert_eq!(snapped_quad(&cell, 0.8, 256.4).left, 257.0);
    let one = atlas.cell('A').expect("a glyph");
    let quad = snapped_quad(&one, 0.8, 0.0);
    assert_eq!(
        snapped_run(&atlas, "A", 0.8).ink_right,
        quad.left + quad.width
    );
}

/// A box with ink is never narrower than a pixel: a one-texel glyph at a scale under 1 would floor to
/// nothing, and a zero-width quad inside a clip window divides 0 by 0.
#[test]
fn a_one_texel_glyph_keeps_a_pixel_and_an_empty_box_none() {
    let atlas = Atlas::build();
    let one = Cell {
        width: 1,
        height: 1,
        ..atlas.cell('A').expect("a glyph")
    };
    let quad = snapped_quad(&one, 0.8, 10.0);
    assert_eq!((quad.width, quad.height), (1.0, 1.0));
    let none = Cell { width: 0, ..one };
    assert_eq!(snapped_quad(&none, 0.8, 10.0).width, 0.0);
}

/// The sprite samples `texels + 1` texels over the fractional size it was built with and keeps
/// whole pixels of it: at 1.5 the menu face's 12 by 15 box is 18 by 22 pixels (22.5 high) and
/// samples 13 by 16 texels spread over 18 by 22.5, so the vertical slope is 16 / 22.5 a pixel.
#[test]
fn a_snapped_quad_samples_one_texel_more_than_its_box_over_the_fractional_size() {
    let atlas = Atlas::build();
    let cell = Cell {
        width: 12,
        height: 15,
        ..atlas.cell('A').expect("a glyph")
    };
    let quad = snapped_quad(&cell, 1.5, 100.0);
    assert_eq!((quad.width, quad.height), (18.0, 22.0));
    assert_eq!(quad.u_span, 13.0);
    assert!((quad.v_span - 16.0 * 22.0 / 22.5).abs() < 1e-5);
    let none = Cell { width: 0, ..cell };
    assert_eq!(snapped_quad(&none, 1.5, 100.0).u_span, 0.0);
}

#[test]
fn a_line_break_starts_a_line_and_a_newline_is_a_blank() {
    let atlas = Atlas::build();
    assert_eq!(
        wrap(&atlas, "one two.\u{2028}three?", 1.0, 500.0),
        ["one two.", "three?"]
    );
    assert_eq!(
        wrap(&atlas, "one two.\nthree?", 1.0, 500.0),
        ["one two. three?"]
    );
}

/// A line's width is carried from word to word, not measured anew: it is the whole line's own
/// measure to the bit, on every pen, wherever the line is cut.
#[test]
fn a_run_that_grows_is_as_wide_as_the_text_measured_whole() {
    let atlas = Atlas::build();
    let text = "Actuating the left/right airbrake, 100% \u{1F600} through (a) corner";
    for pens in [Pens::Advance, Pens::Snapped, Pens::Bearing] {
        for scale in [0.7, 1.0, 1.3] {
            let mut run = Run::new(&atlas, scale, pens);
            let mut whole = String::new();
            for part in text.split_inclusive(' ') {
                run = run.with(part);
                whole.push_str(part);
                assert_eq!(
                    run.width().to_bits(),
                    run_width(&atlas, &whole, scale, pens).to_bits(),
                    "{whole:?} on {pens:?} at {scale}"
                );
            }
        }
    }
}
