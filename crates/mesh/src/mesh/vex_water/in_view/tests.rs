use super::*;
use crate::mesh::vex_water::enhanced;
use crate::mesh::{Bounds, GpuVertex, ModelTexture, Texels, slots};
use oag_core::math::camera;
use std::sync::Arc;

/// A level sheet of water over `[0, 200]` on `x` and `z` at height 0.
fn sheet() -> Model {
    let corner = |x: f32, z: f32| GpuVertex {
        quake: 0.0,
        position: [x, 0.0, z],
        normal: [0.0, 1.0, 0.0],
        colour: [1.0; 4],
        texcoord: [x / 200.0, z / 200.0],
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
    };
    let mut model = Model::none("water in view");
    model.vertices = vec![
        corner(0.0, 0.0),
        corner(200.0, 0.0),
        corner(200.0, 200.0),
        corner(0.0, 200.0),
    ];
    model.indices = vec![0, 1, 2, 0, 2, 3];
    model.draws = vec![DrawCall {
        look: Default::default(),
        writes_depth: true,
        moving: false,
        blend: None,
        blend_state: None,
        depth_point: None,
        layer: oag_vex::vex::LAYER_DEFAULT,
        culled: false,
        range: 0..6,
        texture: Some(0),
        bounds: Bounds {
            centre: [100.0, 0.0, 100.0],
            radius: 150.0,
        },
        node: None,
        chunk: None,
        alpha_test_ref: None,
    }];
    model.textures = vec![Some(Arc::new(ModelTexture {
        label: "sea.tga".to_string(),
        width: 1,
        height: 1,
        texels: Texels::Rgba8(vec![64; 4]),
        mip_count: None,
        lod_code: 0.0,
    }))];
    let report = enhanced(&mut model, &["sea"]);
    assert_eq!(report.slots, 1, "the sheet is water");
    model
}

/// An eye at `eye` looking along `-z`, 90 degrees wide and square.
fn view(eye: Vec3, forward: Vec3) -> Mat4 {
    let projection = camera::perspective(core::f32::consts::FRAC_PI_2, 1.0, 1.0, 1000.0);
    projection * camera::look_at(eye, eye + forward, Vec3::Y)
}

fn seen(model: &Model, matrix: Mat4) -> bool {
    let frustum = Frustum::from_view_projection(matrix);
    WaterBounds::of(model).in_view(model, None, None, None, Some(&frustum), matrix)
}

#[test]
fn water_ahead_is_seen_and_water_behind_is_not() {
    let model = sheet();
    let eye = Vec3::new(100.0, 50.0, 300.0);
    assert!(seen(&model, view(eye, Vec3::NEG_Z)));
    assert!(!seen(&model, view(eye, Vec3::Z)));
}

/// The sheet's far edge is 500 ahead, where a 90 degree view reaches 500 to the side of the
/// eye: the right edge at `x = 200` is in while the eye is within 700, out beyond (505 with the
/// margin). The draw's sphere still meets the frustum out there, so the boxes decide it.
#[test]
fn water_beside_the_frustum_edge_is_decided_by_its_boxes() {
    let model = sheet();
    let at = |x: f32| view(Vec3::new(x, 50.0, 500.0), Vec3::NEG_Z);
    assert!(seen(&model, at(690.0)), "inside the edge");
    assert!(seen(&model, at(703.0)), "within the jitter margin");
    let frustum = Frustum::from_view_projection(at(710.0));
    assert!(frustum.intersects_sphere(Vec3::new(100.0, 0.0, 100.0), 150.0));
    assert!(!seen(&model, at(710.0)), "beyond the edge");
}

#[test]
fn water_in_a_section_the_view_hides_is_not_seen() {
    let model = sheet();
    let matrix = view(Vec3::new(100.0, 50.0, 300.0), Vec3::NEG_Z);
    let sections = DrawSections {
        opaque: vec![1 << 3],
        ..DrawSections::default()
    };
    let bounds = WaterBounds::of(&model);
    let set = |mask| VisibleSet::of_mask(mask);
    let ask =
        |set: VisibleSet| bounds.in_view(&model, Some(&sections), Some(&set), None, None, matrix);
    assert!(ask(set(1 << 3)));
    assert!(!ask(set(1 << 2)));
}

/// A draw that moves after load has no load-time box, so only the main view's own test is
/// asked: the section still hides it, the eye's direction does not.
#[test]
fn a_moving_water_draw_is_judged_by_the_main_view_s_test_alone() {
    let mut model = sheet();
    for draw in model.draws.iter_mut() {
        draw.moving = true;
    }
    let away = view(Vec3::new(100.0, 50.0, 300.0), Vec3::Z);
    assert!(seen(&model, away));
}

#[test]
fn a_model_without_water_is_never_seen() {
    let mut model = sheet();
    for v in &mut model.vertices {
        v.slots = slots::DEFAULT;
    }
    assert!(!seen(
        &model,
        view(Vec3::new(100.0, 50.0, 300.0), Vec3::NEG_Z)
    ));
}
