//! Draws one `videoscreen_*` surface through the mesh pipeline and asserts `shade.wesl` runs the
//! 2048 screen law (`Emissive::program` mode 43): the picture is the movie texel times the cell,
//! the cell read at the second coordinate set scrolled by `-time * scale`
//! (`docs/formats/2048-material-params.md`, "The video screens' cell overlay" and "The scrolling
//! variant"). Fixture needing no game content.
//!
//! `psp2_decal_lerp_ground_truth` checks the real screens build the entry from the files.
//!
//! Skips when there is no adapter. Runs in `just test`.

use std::sync::Arc;

use crate::hd_holo_billboard_lit_path::draw;
use crate::hd_hull_env_probe::gpu;
use oag_mesh::mesh::material::{AddKind, Material, Surface};
use oag_mesh::mesh::{Bounds, DrawCall, GpuVertex, Model, ModelTexture, Texels, slots};
use oag_mesh_render::mesh_render::Scene;

const ENTRY: u32 = 1 << slots::MATERIAL_SHIFT;

fn vertex(position: [f32; 3]) -> GpuVertex {
    GpuVertex {
        quake: 0.0,
        position,
        normal: [0.0, 0.0, 1.0],
        colour: [1.0, 1.0, 1.0, 1.0],
        texcoord: [0.5, 0.5],
        lightmap_texcoord: [0.5, 0.875],
        // Prelit: no stand-in light multiplies the picture.
        lit: 0.0,
        anim: 0,
        xform: 0,
        sun_mask: 1.0,
        slots: slots::DEFAULT | ENTRY,
        specular_exponent: oag_mesh::mesh::DEFAULT_SPECULAR_EXPONENT,
        glow: 0.0,
        // The centre of the second row of a four-row picture.
        texcoord2: [0.5, 0.375],
        tangent: 0,
        depth_bias: 0.0,
    }
}

fn picture(label: &str, rows: &[[u8; 4]]) -> Option<Arc<ModelTexture>> {
    Some(Arc::new(ModelTexture {
        label: label.into(),
        width: 1,
        height: u32::try_from(rows.len()).expect("a few rows"),
        texels: Texels::Rgba8(rows.concat()),
        mip_count: Some(1),
        lod_code: 0.0,
    }))
}

/// A grey movie cell over a two-texel overlay: red on the first row of four, white on the
/// others. `scale` is the scroll rate.
fn model(program: bool, scale: f32) -> Model {
    Model {
        stray_looks: Vec::new(),
        clamp_textures: false,
        looks: Vec::new(),
        airbrakes: [None, None],
        node_vertex_ranges: Vec::new(),
        pad_bars: Vec::new(),
        lod_groups: Default::default(),
        sun_occlusion_chunks: Vec::new(),
        skin_binds: Vec::new(),
        label: "cap quad".into(),
        indices: vec![0, 1, 2],
        draws: Vec::new(),
        transparent_draws: vec![DrawCall {
            look: Default::default(),
            writes_depth: false,
            moving: false,
            blend: None,
            blend_state: None,
            depth_point: None,
            layer: oag_vex::vex::LAYER_DEFAULT,
            culled: false,
            range: 0..3,
            texture: Some(0),
            bounds: Bounds {
                centre: [0.0, 0.0, 0.5],
                radius: 1.5,
            },
            node: None,
            chunk: None,
            alpha_test_ref: None,
        }],
        alpha_tested_draws: Vec::new(),
        textures: vec![picture("movie", &[[128, 128, 128, 255]])],
        lightmaps: Vec::new(),
        pad_masks: vec![picture(
            "cell rows",
            &[
                [255, 0, 0, 255],
                [255, 255, 255, 255],
                [255, 255, 255, 255],
                [255, 255, 255, 255],
            ],
        )],
        wave_maps: Vec::new(),
        fifth_maps: Vec::new(),
        sixth_maps: Vec::new(),
        material_slots: Vec::new(),
        material_specular_exponent: Vec::new(),
        material_flip_v: Vec::new(),
        material_quake: Vec::new(),
        light_bounds: Vec::new(),
        spot_lights: None,
        material_tangent: Vec::new(),
        material_variants: Vec::new(),
        material_anim: Vec::new(),
        shine_draws: Vec::new(),
        caustic: oag_mesh::mesh::caustic_pass::Caustic::default(),
        vertex_colour_is_light: false,
        stamps_glow: false,
        glow_by_texel: false,
        glow_from_program: false,
        flame: None,
        absorb_shell: false,
        shield_shell: false,
        shield_lit: false,
        own_shield: false,
        material_lod_bias: 0.0,
        material_state: Vec::new(),
        per_batch_cull: false,
        viewer_floor: false,
        sky_reflection: None,
        alpha_test_ref: None,
        centre: [0.0, 0.0, 0.5],
        radius: 2.0,
        mesh_count: 1,
        anim_tracks: Vec::new(),
        anim_nodes: Vec::new(),
        materials: vec![Material::of(if program {
            Surface::EmissiveAdd {
                kind: AddKind::ScreenCell,
                tint: [1.0; 3],
                scroll: scale,
            }
        } else {
            Surface::Constants {
                tint: [1.0; 3],
                offset: 0.0,
                scale,
            }
        })],
        vertices: vec![
            vertex([-0.9, -0.9, 0.5]),
            vertex([0.9, -0.9, 0.5]),
            vertex([0.0, 0.9, 0.5]),
        ],
    }
}

#[test]
fn the_screen_is_the_picture_times_the_scrolled_cell() {
    let Some((device, queue)) = gpu() else { return };
    let at = |model: &Model, seconds: f32| {
        let mut scene = Scene::off();
        scene.fog.camera = [0.0, 0.0, 100.5];
        scene.time = [seconds; 4];
        draw(&device, &queue, model, scene)
    };
    let near = |c: u8, v: i32| (i32::from(c) - v).abs() <= 3;

    let still = at(&model(true, 0.0), 0.25);
    assert!(near(still[0], 128) && near(still[1], 128), "{still:?}");

    // A quarter second at rate 1 moves the cell's `v` one row up, onto the red row.
    let scrolling = model(true, 1.0);
    let start = at(&scrolling, 0.0);
    assert!(near(start[1], 128), "the second row is white: {start:?}");
    let later = at(&scrolling, 0.25);
    assert!(near(later[0], 128) && later[1] < 8, "{later:?}");

    let generic = at(&model(false, 1.0), 0.25);
    assert!(
        near(generic[1], 128),
        "without the mode no cell is laid: {generic:?}"
    );
}
