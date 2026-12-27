//! [`unfold_capped`]: the three quads cover the one quad, on `psys.wesl`'s piecewise `v`.

use super::*;

/// One capped quad from `(0, 0, 0)` to `(0, 10, 0)`, 2 wide, cell `v` from 0.2 to 0.6, caps a
/// quarter of the length.
fn quad() -> [GpuVertex; 6] {
    let at = |x: f32, y: f32, u: f32, s: f32| GpuVertex {
        position: [x, y, 0.0],
        texcoord: [u, s],
        normal: [CAPPED, 0.2, 0.6],
        lit: 0.25,
        ..bytemuck::Zeroable::zeroed()
    };
    let (a0, a1) = (at(1.0, 0.0, 1.0, 0.0), at(-1.0, 0.0, 0.0, 0.0));
    let (b0, b1) = (at(1.0, 10.0, 1.0, 1.0), at(-1.0, 10.0, 0.0, 1.0));
    [a0, a1, b0, a1, b1, b0]
}

#[test]
fn the_caps_keep_their_length_and_the_body_one_row() {
    let split = unfold_capped(&quad()).expect("capped");
    let rows: Vec<(f32, f32)> = split
        .iter()
        .map(|v| (v.position[1], (v.texcoord[1] * 100.0).round()))
        .collect();
    for row in [(0.0, 20.0), (2.5, 40.0), (7.5, 40.0), (10.0, 60.0)] {
        assert!(rows.contains(&row), "{row:?} in {rows:?}");
    }
    assert!(
        split.iter().all(|v| v.normal[0] == 1.0),
        "sampled, not folded"
    );
    assert!(
        split
            .iter()
            .all(|v| v.position[0].abs() == 1.0 && [0.0, 1.0].contains(&v.texcoord[0]))
    );
}

#[test]
fn a_quad_that_is_not_capped_is_not_split() {
    let mut plain = quad();
    for vertex in &mut plain {
        vertex.normal = [1.0, 0.0, 0.0];
    }
    assert!(unfold_capped(&plain).is_none());
}
