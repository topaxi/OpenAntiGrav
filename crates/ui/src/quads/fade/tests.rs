use super::*;

/// A line of `glyphs` quads, each 10 wide with 10 texels, from `x`.
fn line(x: f32, glyphs: usize) -> Vec<Quad> {
    (0..glyphs)
        .map(|i| {
            let mut quad = Quad::solid_triangle(&[[0.0; 2]; 3], [1.0; 4], [0.0; 2]);
            quad.rect = [x + 10.0 * i as f32, 0.0, 10.0, 10.0];
            quad.uv = [10.0 * i as f32, 0.0, 10.0, 10.0];
            quad.color = [1.0; 4];
            quad.border = [1.0; 4];
            quad
        })
        .collect()
}

/// The alpha drawn at `x`, `None` where nothing is.
fn alpha_at(quads: &[Quad], x: f32) -> Option<f32> {
    quads
        .iter()
        .find(|q| q.rect[0] <= x && x < q.rect[0] + q.rect[2])
        .map(|q| q.color[3])
}

#[test]
fn only_the_edge_the_text_runs_past_fades() {
    // At rest: the line starts at the left edge and ends 50 past the right one.
    let mut quads = line(0.0, 20);
    cut_and_fade(&mut quads, 0, (0.0, 150.0));
    assert_eq!(
        alpha_at(&quads, 0.5),
        Some(1.0),
        "nothing hidden on the left"
    );
    assert_eq!(alpha_at(&quads, 100.0), Some(1.0));
    let (near, edge) = (alpha_at(&quads, 141.0), alpha_at(&quads, 149.5));
    assert!(near.unwrap() < 1.0 && edge < near, "{near:?} {edge:?}");
    assert!(edge.unwrap() < 0.1, "{edge:?}");
    assert_eq!(alpha_at(&quads, 151.0), None);
}

#[test]
fn a_line_sliding_through_fades_at_both_edges() {
    let mut quads = line(-30.0, 20);
    cut_and_fade(&mut quads, 0, (0.0, 150.0));
    assert!(alpha_at(&quads, 0.5).unwrap() < 0.1);
    assert!(alpha_at(&quads, 149.5).unwrap() < 0.1);
    assert_eq!(alpha_at(&quads, 75.0), Some(1.0));
}

#[test]
fn a_line_that_fits_is_left_as_it_was() {
    let mut quads = line(0.0, 10);
    cut_and_fade(&mut quads, 0, (0.0, 150.0));
    assert!(
        quads
            .iter()
            .all(|q| q.color[3] == 1.0 && q.border[3] == 1.0)
    );
    assert_eq!(quads.len(), 10);
}

/// The strips of a glyph sample the glyph's own texels, not a stretched copy of them.
#[test]
fn a_strip_keeps_its_texels() {
    let mut quads = line(0.0, 20);
    cut_and_fade(&mut quads, 0, (0.0, 150.0));
    assert!(
        quads
            .iter()
            .all(|q| (q.rect[0] - q.uv[0]).abs() < 1e-3 && (q.rect[2] - q.uv[2]).abs() < 1e-3)
    );
}
