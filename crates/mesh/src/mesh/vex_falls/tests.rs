use std::sync::Arc;

use super::*;
use crate::mesh::{Bounds, GpuVertex, Texels, slots};

fn vertex(position: [f32; 3]) -> GpuVertex {
    GpuVertex {
        quake: 0.0,
        position,
        normal: [0.0, 0.0, 1.0],
        colour: [1.0; 4],
        texcoord: [position[0] / 10.0, -position[1] / 10.0],
        lightmap_texcoord: [0.0; 2],
        lit: 1.0,
        anim: 0,
        xform: 0,
        sun_mask: 1.0,
        slots: slots::DEFAULT,
        specular_exponent: crate::mesh::DEFAULT_SPECULAR_EXPONENT,
        glow: 0.0,
        texcoord2: [0.0; 2],
        tangent: 0,
        depth_bias: 0.0,
    }
}

fn draw(range: std::ops::Range<u32>, texture: usize) -> DrawCall {
    DrawCall {
        look: Default::default(),
        writes_depth: true,
        moving: false,
        blend: None,
        blend_state: None,
        depth_point: None,
        layer: oag_vex::vex::LAYER_DEFAULT,
        culled: false,
        range,
        texture: Some(texture),
        bounds: Bounds {
            centre: [0.0; 3],
            radius: 1.0,
        },
        node: None,
        chunk: None,
        alpha_test_ref: None,
    }
}

/// A draw's texture, corners and triangles.
type Spec<'a> = (&'a str, &'a [[f32; 3]], &'a [u32]);

/// A model of one opaque draw per entry: its texture's file name, its corners and triangles.
fn model(draws: &[Spec]) -> Model {
    let mut model = Model::none("falls");
    for (at, &(label, corners, triangles)) in draws.iter().enumerate() {
        let base = model.vertices.len() as u32;
        let start = model.indices.len() as u32;
        model.vertices.extend(corners.iter().map(|&p| vertex(p)));
        model.indices.extend(triangles.iter().map(|i| base + i));
        model
            .draws
            .push(draw(start..model.indices.len() as u32, at));
        model.textures.push(Some(Arc::new(ModelTexture {
            label: label.to_string(),
            width: 1,
            height: 1,
            texels: Texels::Rgba8(vec![128, 128, 128, 255]),
            mip_count: None,
            lod_code: 0.0,
        })));
    }
    model
}

/// A ribbon hanging from `x`: three rows of two corners, leaning out as it falls.
const RIBBON: [[f32; 3]; 6] = [
    [0.0, 60.0, 0.0],
    [8.0, 60.0, 0.0],
    [0.0, 40.0, 6.0],
    [8.0, 40.0, 6.0],
    [0.0, 0.0, 9.0],
    [8.0, 0.0, 9.0],
];
const RIBBON_TRIANGLES: [u32; 12] = [0, 1, 2, 2, 1, 3, 2, 3, 4, 4, 3, 5];
/// A flat wall too wide to be a plume.
const WALL: [[f32; 3]; 4] = [
    [0.0, 50.0, 0.0],
    [120.0, 50.0, 0.0],
    [0.0, 0.0, 0.0],
    [120.0, 0.0, 0.0],
];
const QUAD: [u32; 6] = [0, 1, 2, 2, 1, 3];

fn kinds(falls: &Falls, kind: f32) -> usize {
    falls.vertices.iter().filter(|v| v.kind == kind).count()
}

#[test]
fn only_the_named_textures_become_falls() {
    let names = ["Waterfall_Ani"];
    let mut plain = model(&[("Rock.tga", &RIBBON, &RIBBON_TRIANGLES)]);
    assert_eq!(take(&mut plain, &names), None);
    assert_eq!(plain.draws.len(), 1);

    let beside = WALL.map(|[x, y, z]| [x + 500.0, y, z]);
    let mut mixed = model(&[
        ("data\\x\\waterfall_ani.TGA", &RIBBON, &RIBBON_TRIANGLES),
        ("Waterfall_Ani_Rock.tga", &beside, &QUAD),
    ]);
    let falls = take(&mut mixed, &names).expect("one named draw");
    assert!(falls.sheets.iter().all(|s| s.sources.len() == 1));
    assert!(falls.vertices.iter().all(|v| v.position[0] < 200.0));
}

#[test]
fn a_jet_replaces_its_ribbon() {
    let mut model = model(&[("fall.tga", &RIBBON, &RIBBON_TRIANGLES)]);
    let falls = take(&mut model, &["fall"]).expect("a fall");
    assert!(kinds(&falls, pipe::TUBE) > 0);
    assert!(kinds(&falls, live::DROP) > 0);
    assert!(model.draws.is_empty(), "the tube stands in for the ribbon");
    assert!(falls.sheets.iter().all(|sheet| !sheet.range.is_empty()));
}

#[test]
fn a_wall_gets_a_live_mesh_and_keeps_its_draw() {
    let mut model = model(&[("fall.tga", &WALL, &QUAD)]);
    let falls = take(&mut model, &["fall"]).expect("a fall");
    assert!(kinds(&falls, live::SHEET) > WALL.len());
    assert_eq!(kinds(&falls, pipe::TUBE), 0);
    assert_eq!(model.draws.len(), 1);
    assert!(falls.sheets.iter().all(|sheet| !sheet.range.is_empty()));
}

/// A ribbon of one row has nothing to build a tube between: the circuit keeps drawing it.
#[test]
fn a_ribbon_with_one_row_keeps_the_circuit_s_draw() {
    let flat = [[0.0, 10.0, 0.0], [8.0, 10.0, 0.0], [4.0, 10.0, 6.0]];
    let mut model = model(&[("fall.tga", &flat, &[0, 1, 2])]);
    let falls = take(&mut model, &["fall"]);
    assert_eq!(model.draws.len(), 1);
    assert!(falls.is_none_or(|f| kinds(&f, pipe::TUBE) == 0));
}

#[test]
fn odd_geometry_is_refused_without_a_panic() {
    let point = [[1.0, 2.0, 3.0]; 3];
    let line = [[0.0, 0.0, 0.0], [0.0, 5.0, 0.0], [0.0, 10.0, 0.0]];
    for corners in [point, line] {
        let mut model = model(&[("fall.tga", &corners, &[0, 1, 2])]);
        let falls = take(&mut model, &["fall"]);
        if let Some(falls) = falls {
            assert!(falls.vertices.iter().all(|v| {
                v.position
                    .iter()
                    .chain(&v.normal)
                    .chain(&v.frame)
                    .all(|x| x.is_finite())
            }));
        }
    }

    let broken = [[0.0, f32::NAN, 0.0], [8.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for (corners, triangles) in [(broken, [0, 1, 2]), (line, [0, 1, 7])] {
        let mut model = model(&[("fall.tga", &corners, &triangles)]);
        assert_eq!(take(&mut model, &["fall"]), None);
        assert_eq!(model.draws.len(), 1);
    }

    let mut empty = model(&[("fall.tga", &RIBBON, &[])]);
    assert_eq!(take(&mut empty, &["fall"]), None);
    let mut beyond = model(&[("fall.tga", &RIBBON, &RIBBON_TRIANGLES)]);
    beyond.draws[0].range = 6..600;
    assert_eq!(take(&mut beyond, &["fall"]), None);
}
