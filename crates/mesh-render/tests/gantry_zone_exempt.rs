//! The Zone grade exemption of a served billboard quad (`oag_mesh::gantry`), against the
//! row the renderer makes of it.

use oag_mesh::gantry::exempt_served_placeholders_from_zone;
use oag_mesh::mesh::{Bounds, DrawCall, GpuVertex, Model, ModelTexture, Texels, slots};
use oag_mesh_render::mesh_render::encode::{ZONE_EXEMPT_RATE, row};

fn textured_draws(placeholder_label: &str) -> Model {
    let vertex = || GpuVertex {
        quake: 0.0,
        position: [0.0; 3],
        normal: [0.0, 0.0, 1.0],
        colour: [1.0; 4],
        texcoord: [0.0; 2],
        lit: 0.0,
        anim: 0,
        lightmap_texcoord: [0.0; 2],
        xform: 0,
        sun_mask: 1.0,
        slots: 0,
        specular_exponent: oag_mesh::mesh::DEFAULT_SPECULAR_EXPONENT,
        glow: 0.0,
        texcoord2: [0.0, 0.0],
        tangent: 0,
        depth_bias: 0.0,
    };
    let mut model = Model::none("placeholder + art");
    model.vertices = vec![vertex(), vertex(), vertex(), vertex(), vertex(), vertex()];
    model.indices = vec![0, 1, 2, 3, 4, 5];
    let texture = |label: &str| {
        Some(std::sync::Arc::new(ModelTexture {
            label: label.to_string(),
            width: 8,
            height: 8,
            texels: Texels::Rgba8(vec![0; 8 * 8 * 4]),
            mip_count: None,
            lod_code: 0.0,
        }))
    };
    model.textures = vec![
        texture(placeholder_label),
        texture("factory_floor_01_rp.tga"),
    ];
    let draw = |range: std::ops::Range<u32>, texture: usize| DrawCall {
        look: Default::default(),
        writes_depth: false,
        range,
        texture: Some(texture),
        bounds: Bounds {
            centre: [0.0; 3],
            radius: 0.0,
        },
        moving: false,
        culled: false,
        blend: None,
        blend_state: None,
        depth_point: None,
        layer: 0,
        node: Some(74),
        chunk: None,
        alpha_test_ref: None,
    };
    model.draws = vec![draw(0..3, 0), draw(3..6, 1)];
    model
}

/// The Zone grade is switched off for the served card's own vertices and for
/// nothing else, through one glow-table entry carrying the exemption rate.
#[test]
fn a_served_card_quad_is_exempted_from_the_zone_grade_and_nothing_else_is() {
    let mut model = textured_draws("billboard8.tga");
    assert_eq!(
        exempt_served_placeholders_from_zone(&mut model, &[7]),
        (0, 0),
        "a slot with no card stays graded"
    );
    assert!(model.materials.is_empty());

    assert_eq!(
        exempt_served_placeholders_from_zone(&mut model, &[8]),
        (3, 0)
    );
    assert_eq!(model.materials.len(), 1);
    assert_eq!(row(&model.materials[0]).rate, ZONE_EXEMPT_RATE);
    let index = |v: usize| slots::material_index(model.vertices[v].slots);
    assert_eq!([index(0), index(1), index(2)], [1, 1, 1]);
    assert_eq!(
        [index(3), index(4), index(5)],
        [0, 0, 0],
        "the art is graded"
    );
}

/// A vertex that already names a glow entry keeps it, and is counted rather than
/// silently left graded.
#[test]
fn a_quad_vertex_with_its_own_glow_entry_is_reported_not_overwritten() {
    let mut model = textured_draws("billboard8.tga");
    model.vertices[1].slots = 5 << slots::MATERIAL_SHIFT;
    assert_eq!(
        exempt_served_placeholders_from_zone(&mut model, &[8]),
        (2, 1)
    );
    assert_eq!(slots::material_index(model.vertices[1].slots), 5);
}
