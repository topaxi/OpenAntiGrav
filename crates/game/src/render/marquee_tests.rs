//! The cut edge of a marquee's text fades, through the real [`super::Renderer`].

use super::glow_tests::frame_clipped;
use oag_ui::frontend::{Align, Draw};

/// The brightest red of any pixel in the columns `from..to` of a 480-wide frame.
fn brightest(pixels: &[u8], from: usize, to: usize) -> u8 {
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .filter(|(at, _)| (from..to).contains(&(at % 480)))
        .map(|(_, rgba)| rgba[0])
        .max()
        .unwrap_or(0)
}

/// A long line clipped to `40..200`: full ink in the middle, faded against the edge it runs past.
#[test]
fn the_renderer_fades_the_edge_a_clipped_line_runs_past() {
    let line = Draw::Text {
        x: 40.0,
        y: 100.0,
        scale: 1.0,
        color: [1.0; 4],
        border: None,
        align: Align::Left,
        text: "HHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHH".to_string(),
        wrap_width: None,
    };
    let Some(pixels) = frame_clipped(std::slice::from_ref(&line), vec![(0, 40.0, 200.0)]) else {
        eprintln!("skipped: no GPU adapter");
        return;
    };
    let (start, middle, edge) = (
        brightest(&pixels, 40, 60),
        brightest(&pixels, 100, 140),
        brightest(&pixels, 197, 200),
    );
    assert!(middle > 200 && start > 200, "{start} {middle}");
    assert!(edge < middle / 2, "{edge} against {middle}");
    assert_eq!(brightest(&pixels, 201, 480), 0, "nothing past the clip");
}
