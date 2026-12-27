use oag_core::math::Vec3;
use oag_mesh::mesh::GpuVertex;

use super::ViewCone;

fn view() -> ViewCone {
    ViewCone::new(Vec3::ZERO, Vec3::X, Vec3::Y, -Vec3::Z, [1.0, 1.0])
}

/// A square of half width `half` at `depth`, offset by `x`, at `alpha`.
fn square(half: f32, depth: f32, x: f32, alpha: f32) -> Vec<GpuVertex> {
    let corner = |dx: f32, dy: f32| GpuVertex {
        position: [x + dx * half, dy * half, -depth],
        colour: [1.0, 1.0, 1.0, alpha],
        ..bytemuck::Zeroable::zeroed()
    };
    let [a, b, c, d] = [
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
    ];
    vec![a, b, c, a, c, d]
}

#[test]
fn a_square_that_fills_the_view_is_one_screen() {
    let screens = view().screens(&square(2.0, 2.0, 0.0, 1.0));
    assert!((screens - 1.0).abs() < 1.0e-6, "{screens}");
    assert!((view().screens(&square(1.0, 2.0, 0.0, 1.0)) - 0.25).abs() < 1.0e-6);
}

#[test]
fn the_faintest_quad_goes_first_and_the_rest_keep_their_order() {
    let mut list = [
        square(2.0, 2.0, 0.0, 0.5),
        square(2.0, 2.0, 0.0, 0.1),
        square(2.0, 2.0, 0.0, 0.9),
    ]
    .concat();
    assert_eq!(view().keep_within(&mut [&mut list], 2.0), 1);
    let alphas: Vec<f32> = list.chunks(6).map(|q| q[0].colour[3]).collect();
    assert_eq!(alphas, [0.5, 0.9]);
}

#[test]
fn lists_within_the_budget_are_left_alone() {
    let mut list = square(1.0, 2.0, 0.0, 0.1);
    assert_eq!(view().keep_within(&mut [&mut list], 1.0), 0);
    assert_eq!(list.len(), 6);
}
