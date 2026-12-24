//! Draws one surface of each part of HD's Detonator bomb through the mesh pipeline and holds the
//! pixel to the part's own program (`oag_mesh::mesh::rcs::bomb_tint`), worked out here by hand, on
//! a fixture needing no game content.
//!
//! Skips when there is no adapter. Runs in `just test`.

use oag_mesh::mesh::Model;
use oag_mesh::mesh::material::{BombPart, Material, Surface};
use oag_mesh_render::mesh_render::Scene;

use crate::hd_twin_blend_lit_path::{drawer, model, texture};

/// Stage 1's outer colour.
const OUTER: [f32; 3] = [1.0, 112.0 / 255.0, 25.0 / 255.0];

fn part(part: BombPart, colour: [f32; 3], value: f32) -> Model {
    let mut quad = model(0, 0, true);
    quad.materials = vec![Material::of(Surface::BombTint {
        colour,
        value,
        part,
    })];
    quad.textures = vec![texture("first", [64, 188, 255, 255])];
    quad.lightmaps = vec![texture("second", [188, 255, 137, 255])];
    // A flat normal map.
    quad.pad_masks = vec![texture("normal", [128, 128, 255, 255])];
    quad
}

fn near(got: [u8; 4], want: [f32; 3], what: &str) {
    for (got, want) in got.iter().zip(want) {
        let want = want.clamp(0.0, 1.0) * 255.0;
        assert!(
            (f32::from(*got) - want).abs() < 3.0,
            "{what}: {got} against {want}"
        );
    }
}

fn decode(v: u8) -> f32 {
    let v = f32::from(v) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn overlay(x: f32, y: f32) -> f32 {
    if x < 0.5 {
        2.0 * x * y
    } else {
        1.0 - 2.0 * (1.0 - x) * (1.0 - y)
    }
}

/// A plate at rest whose facing term is `b`.
fn plate(b: f32) -> [f32; 3] {
    OUTER.map(|c| overlay((1.0 - (0.2 * c - b).abs()).powf(1.8), 0.9 * c))
}

/// Tilts every normal of `quad` 60 degrees off the eye at length `size`, the tangent in the plane
/// of the tilt: what the vertex stage hands over for an object drawn at `size`, whose normal
/// carries the scale. The tangent stays a unit one, a packed attribute, so the pull is the
/// normal's alone.
fn tilt(quad: &mut Model, size: f32) {
    let (sin, cos) = 60.0_f32.to_radians().sin_cos();
    let byte = |v: f32| ((v * 0.5 + 0.5) * 255.0).round() as u8;
    for vertex in &mut quad.vertices {
        vertex.normal = [size * sin, 0.0, size * cos];
        vertex.tangent = u32::from_le_bytes([byte(cos), byte(0.0), byte(-sin), 255]);
    }
}

fn seen(size: f32) -> f32 {
    let (sin, cos) = 60.0_f32.to_radians().sin_cos();
    0.919_922 * size * cos / (sin * sin + size * size * cos * cos).sqrt()
}

#[test]
fn a_plate_turns_from_gold_to_dark_as_it_faces_the_eye_in_its_scaled_frame() {
    let Some(draw) = drawer() else {
        return;
    };
    let at = |size: f32| {
        let mut quad = part(BombPart::Equalisers, OUTER, 0.8);
        tilt(&mut quad, size);
        let mut scene = Scene::off();
        scene.fog.camera = [0.0, 0.0, 1000.5];
        draw(&quad, scene)
    };
    let (small, large) = (seen(1.0), seen(3.0));
    assert!((small - 0.46).abs() < 0.01 && (large - 0.797).abs() < 0.01);
    near(at(1.0), plate(small), "a plate at the models' own size");
    near(at(3.0), plate(large), "a plate three times that");
}

#[test]
fn the_body_is_the_vivid_blend_times_its_brightness() {
    let Some(draw) = drawer() else {
        return;
    };
    let inner = [1.0, 128.0 / 255.0, 65.0 / 255.0];
    let mut quad = part(BombPart::Body, inner, 0.2);
    tilt(&mut quad, 1.0);
    let mut scene = Scene::off();
    scene.fog.camera = [0.0, 0.0, 1000.5];
    let b = seen(1.0);
    let want = inner.map(|c| {
        let x = (1.0 - (1.0 - 0.2 * c) / (2.0 * b)).max(0.0).powf(4.2);
        0.2 * overlay(x, 0.9 * c)
    });
    near(draw(&quad, scene), want, "the body at rest");
    // Facing the eye the blend dodges, and red shows: a dark red core, never a lit one.
    for vertex in &mut quad.vertices {
        vertex.normal = [0.0, 0.0, 1.0];
        vertex.tangent = u32::from_le_bytes([255, 128, 128, 255]);
    }
    let core = draw(&quad, scene);
    assert!(core[0] > 40 && core[0] < 90 && core[1] < 15, "{core:?}");
}

#[test]
fn a_hits_flash_whitens_a_plate_through_the_environment_picture() {
    let Some(draw) = drawer() else {
        return;
    };
    let mut quad = part(BombPart::Equalisers, OUTER, 0.8 + 2.0 * 0.5);
    tilt(&mut quad, 1.0);
    let mut scene = Scene::off();
    scene.fog.camera = [0.0, 0.0, 1000.5];
    let hit = draw(&quad, scene);
    assert_eq!(&hit[..3], &[255; 3], "a flash of one half: {hit:?}");
}

#[test]
fn the_rays_and_the_lamps_are_their_colour_by_their_brightness() {
    let Some(draw) = drawer() else {
        return;
    };
    let scene = Scene::off();
    let streak = [64, 188, 255].map(decode);
    let want = [0, 1, 2].map(|k| 0.874 * OUTER[k] * streak[k]);
    near(
        draw(&part(BombPart::Rays, OUTER, 0.874), scene),
        want,
        "a ray",
    );
    let dim = [0.2, 0.1, 0.05];
    near(
        draw(&part(BombPart::Lamps, dim, 0.75), scene),
        dim.map(|c| 4.0 * c),
        "a lamp",
    );
}

#[test]
fn the_ring_dims_by_its_offset_and_by_its_vertex_fade() {
    let Some(draw) = drawer() else {
        return;
    };
    let at = |offset: f32, fade: f32| {
        let mut quad = part(BombPart::GlowEdges, OUTER, offset);
        for vertex in &mut quad.vertices {
            vertex.sun_mask = fade;
        }
        draw(&quad, Scene::off())
    };
    let picture = [188, 255, 137].map(decode);
    let want = |scale: f32| [0, 1, 2].map(|k| scale * OUTER[k] * picture[k]);
    near(at(0.25, 1.0), want(0.75), "the ring at a quarter");
    near(at(0.25, 0.5), want(0.375), "its edge");
    near(at(1.5, 1.0), [0.0; 3], "an offset past one");
}
