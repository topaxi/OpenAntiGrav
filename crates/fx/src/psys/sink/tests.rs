//! [`Quad::lay`]: a port's triangles are the desktop's, and a capped bar's three quads cover the
//! one on `psys.wesl`'s piecewise `v`.

use super::*;

/// One capped bar from `(0, 0, 0)` to `(0, 10, 0)`, 2 wide, cell `v` from 0.2 to 0.6, caps a
/// quarter of the length.
fn bar() -> Quad {
    Quad {
        at: [
            Vec3::X,
            Vec3::NEG_X,
            Vec3::new(1.0, 10.0, 0.0),
            Vec3::new(-1.0, 10.0, 0.0),
        ],
        uv: [[1.0, 0.0], [0.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        colour: [0.1, 0.2, 0.3, 0.4],
        normal: [CAPPED, 0.2, 0.6],
        lit: 0.25,
        shift: [Vec3::ZERO; 4],
    }
}

/// A corner's place and texture coordinate.
type Corner = ([f32; 3], [f32; 2]);

/// What a port is handed: how many quads, and the corners.
fn laid(quad: &Quad, kept: Kept) -> (u8, Vec<Corner>) {
    let mut out = Vec::new();
    let parts = quad.lay(kept, None, &mut out, |at, uv| (at.to_array(), uv));
    (parts, out)
}

#[test]
fn the_caps_keep_their_length_and_the_body_one_row() {
    let (parts, split) = laid(&bar(), Kept::Both);
    assert_eq!((parts, split.len()), (3, 18));
    let rows: Vec<(f32, f32)> = split
        .iter()
        .map(|(at, uv)| (at[1], (uv[1] * 100.0).round()))
        .collect();
    for row in [(0.0, 20.0), (2.5, 40.0), (7.5, 40.0), (10.0, 60.0)] {
        assert!(rows.contains(&row), "{row:?} in {rows:?}");
    }
    assert!(
        split
            .iter()
            .all(|(at, uv)| at[0].abs() == 1.0 && [0.0, 1.0].contains(&uv[0]))
    );
}

#[test]
fn a_quad_that_is_not_capped_is_laid_as_the_desktops_two_triangles() {
    let mut plain = bar();
    plain.map_to_cell([0.5, 0.25, 0.75, 0.5]);
    for kept in [Kept::Both, Kept::First, Kept::Second] {
        let desktop: Vec<_> = plain
            .triangles(kept)
            .iter()
            .map(|v| (v.position, v.texcoord))
            .collect();
        assert_eq!(laid(&plain, kept), (1, desktop));
    }
}
