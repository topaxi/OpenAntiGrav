use super::*;
use crate::mesh::material::{Glow, Material, Surface};

const DOWN: [f32; 3] = [0.0, -1.0, 0.0];

/// A level square of half-width `half` about `(x, y, 0)`, facing up.
fn slab(x: f32, y: f32, half: f32) -> Occluder {
    let corners = [
        [x - half, y, -half],
        [x - half, y, half],
        [x + half, y, half],
        [x + half, y, -half],
    ];
    Occluder::from_triangles(&corners, &[[0, 1, 2], [0, 2, 3]]).expect("a square has two faces")
}

fn shadow(hulls: Vec<Occluder>) -> TrackShadow {
    TrackShadow {
        light: oag_vex::track_shadow::ShadowLight {
            direction: DOWN,
            darkness: 0.34,
        },
        hulls,
        moving: 0,
        unread: 0,
    }
}

/// A white floor 20 units square at `y = 0`, in `layer`, stencilled with `glow`.
fn floor(layer: u32, glow: u8) -> Model {
    let corner = |x: f32, z: f32| GpuVertex {
        position: [x, 0.0, z],
        normal: [0.0, 1.0, 0.0],
        colour: [1.0, 1.0, 1.0, 0.5],
        texcoord: [x, z],
        ..bytemuck::Zeroable::zeroed()
    };
    let vertices = vec![
        corner(-10.0, -10.0),
        corner(-10.0, 10.0),
        corner(10.0, 10.0),
        corner(10.0, -10.0),
    ];
    let mut model = Model::from_draws(
        "floor",
        vertices,
        vec![0, 1, 2, 0, 2, 3],
        Vec::new(),
        [0.0; 3],
        15.0,
        1,
    );
    let look = Look::of(
        &mut model.looks,
        Material::of(Surface::Lit).glowing(Glow::Constant(f32::from(glow) / 255.0)),
        0..4,
    );
    model.draws = vec![DrawCall {
        range: 0..6,
        texture: None,
        bounds: Bounds {
            centre: [0.0; 3],
            radius: 15.0,
        },
        moving: false,
        culled: false,
        blend: None,
        blend_state: None,
        layer,
        depth_point: None,
        alpha_test_ref: None,
        writes_depth: false,
        look,
        node: None,
        chunk: None,
    }];
    model
}

/// The area of the model's first draw drawn at `red`.
fn area(model: &Model, red: f32) -> f32 {
    let range = &model.draws[0].range;
    model.indices[range.start as usize..range.end as usize]
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| t.map(|i| model.vertices[i as usize]))
        .filter(|t| t.iter().all(|v| (v.colour[0] - red).abs() < 1e-5))
        .map(|[a, b, c]| {
            let n = cross(sub(b.position, a.position), sub(c.position, a.position));
            assert!(n[1] > 0.0, "a piece keeps its triangle's winding");
            dot(n, n).sqrt() / 2.0
        })
        .sum()
}

const DARK: f32 = 169.0 / 255.0;

#[test]
fn a_hull_darkens_the_floor_under_it_and_nothing_else() {
    let mut model = floor(vex::LAYER_SCENE, glow::BASE);
    let report = darken(&mut model, &shadow(vec![slab(3.0, 10.0, 2.0)]));
    assert_eq!((report.draws, report.shadowed), (1, 2));
    assert!((area(&model, DARK) - 16.0).abs() < 1e-2);
    assert!((area(&model, 1.0) - 384.0).abs() < 1e-2);
    let look = &model.draws[0].look;
    for &i in &model.indices[model.draws[0].range.start as usize..] {
        assert!(look.vertices.contains(&i), "the look covers every vertex");
        let v = &model.vertices[i as usize];
        assert!((v.texcoord[0] - v.position[0]).abs() < 1e-4);
        assert!((v.colour[3] - 0.5).abs() < 1e-6, "alpha is not light");
    }
}

#[test]
fn two_hulls_over_one_place_darken_it_once() {
    let mut model = floor(vex::LAYER_SCENE, glow::BASE);
    darken(
        &mut model,
        &shadow(vec![slab(0.0, 10.0, 2.0), slab(1.0, 20.0, 2.0)]),
    );
    assert!((area(&model, DARK) - 20.0).abs() < 1e-2);
}

#[test]
fn what_is_drawn_after_the_quad_or_glows_keeps_its_light() {
    for (layer, glow) in [(vex::LAYER_DEFAULT, glow::BASE), (vex::LAYER_SCENE, 0x5c)] {
        let mut model = floor(layer, glow);
        let report = darken(&mut model, &shadow(vec![slab(0.0, 10.0, 2.0)]));
        assert_eq!(report, Report::default());
        assert_eq!(model.vertices.len(), 4);
    }
}

#[test]
fn a_hull_below_the_floor_or_out_of_reach_casts_nothing_on_it() {
    for y in [-5.0, REACH + 5.0] {
        let mut model = floor(vex::LAYER_SCENE, glow::BASE);
        let report = darken(&mut model, &shadow(vec![slab(0.0, y, 2.0)]));
        assert_eq!(report.shadowed, 0, "hull at {y}");
    }
}

/// The extra pass redraws the batch's triangles, so it follows them to where they were rebuilt.
#[test]
fn a_shadowed_batch_takes_its_extra_pass_along() {
    let mut model = floor(vex::LAYER_SCENE, 4);
    model.shine_draws = vec![model.draws[0].clone()];
    darken(&mut model, &shadow(vec![slab(0.0, 5.0, 2.0)]));
    assert_ne!(model.draws[0].range, 0..6, "rebuilt");
    assert_eq!(model.shine_draws[0].range, model.draws[0].range);
}
