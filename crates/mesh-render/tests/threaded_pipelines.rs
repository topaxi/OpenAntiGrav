//! A frame drawn with pipelines a `BuildCacheScope` compiled on worker threads is the frame drawn
//! with the ones it created inline, pixel for pixel (`docs/architecture/load-time.md`,
//! "Fourteenth round"). Runs on a real device, needs no game content.

use oag_mesh::mesh::{Bounds, DrawCall, GpuVertex, Model};
use oag_mesh_render::mesh_render::{Anisotropy, BuildCacheScope};
use oag_vex::vex;

/// A two-sided quad in the X=0 plane, which the capture camera at `(distance, 0, 0)` faces.
fn quad() -> Model {
    let corner = |y: f32, z: f32| GpuVertex {
        quake: 0.0,
        position: [0.0, y, z],
        normal: [1.0, 0.0, 0.0],
        colour: [1.0, 0.5, 0.25, 1.0],
        texcoord: [0.0, 0.0],
        lit: 0.0,
        anim: 0,
        lightmap_texcoord: [0.0, 0.0],
        xform: 0,
        sun_mask: 1.0,
        slots: oag_mesh::mesh::slots::DEFAULT,
        specular_exponent: oag_mesh::mesh::DEFAULT_SPECULAR_EXPONENT,
        glow: 0.0,
        texcoord2: [0.0, 0.0],
        tangent: 0,
        depth_bias: 0.0,
    };
    Model {
        stray_looks: Vec::new(),
        clamp_textures: false,
        looks: Vec::new(),
        label: "threaded pipelines quad".to_string(),
        vertices: vec![
            corner(-1.0, -1.0),
            corner(1.0, -1.0),
            corner(1.0, 1.0),
            corner(-1.0, 1.0),
        ],
        indices: vec![0, 1, 2, 0, 2, 3, 2, 1, 0, 3, 2, 0],
        draws: vec![DrawCall {
            look: Default::default(),
            writes_depth: false,
            range: 0..12,
            texture: None,
            bounds: Bounds {
                centre: [0.0; 3],
                radius: 4.0,
            },
            moving: false,
            culled: false,
            blend: None,
            blend_state: None,
            depth_point: None,
            layer: vex::LAYER_DEFAULT,
            node: None,
            chunk: None,
            alpha_test_ref: None,
        }],
        alpha_tested_draws: Vec::new(),
        transparent_draws: Vec::new(),
        textures: Vec::new(),
        centre: [0.0; 3],
        radius: 3.0,
        mesh_count: 1,
        airbrakes: [None, None],
        anim_tracks: Vec::new(),
        lightmaps: Vec::new(),
        pad_masks: Vec::new(),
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
        node_vertex_ranges: Vec::new(),
        pad_bars: Vec::new(),
        lod_groups: Default::default(),
        sun_occlusion_chunks: Vec::new(),
        skin_binds: Vec::new(),
        materials: Vec::new(),
        anim_nodes: Vec::new(),
    }
}

#[test]
fn a_frame_drawn_with_pipelines_from_workers_is_the_inline_frame() {
    let model = quad();
    let draw = |workers: usize| {
        let scope = BuildCacheScope::open();
        scope.compile_on_workers(workers);
        let pixels = oag_mesh_render::mesh_render::capture_pixels_from(
            &model,
            64,
            64,
            0.3,
            0.2,
            Anisotropy::Off,
            0.0,
        )
        .ok()?;
        let (on_workers, _) = scope.finish_compiles();
        Some((pixels, on_workers, scope.pipeline_counts().2))
    };
    let Some((inline, inline_workers, _)) = draw(0) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (threaded, on_workers, built) = draw(2).expect("the adapter went away");
    assert_eq!(inline_workers, 0);
    assert!(
        built > 1 && on_workers as usize == built,
        "every pipeline of the threaded frame came from a worker ({on_workers} of {built})"
    );
    assert!(
        inline.chunks(4).any(|p| p != &inline[..4]),
        "the frame should show the quad, not only the clear colour"
    );
    assert!(threaded == inline, "the same frame, pixel for pixel");
}
