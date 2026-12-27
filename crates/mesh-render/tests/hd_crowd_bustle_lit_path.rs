//! Draws one `nr_crowd_bustle` surface through the mesh pipeline and asserts `shade.wesl`
//! runs the program (`mesh::rcs::crowd_bustle`), on a fixture needing no game content: the
//! sprite is read at `uv + n * s`, `n` the decoded green of the third binding at
//! `uv * k + rate * time` (`docs/formats/rcsmaterial.md`, "The crowd").
//!
//! `hd_vertex_scroll_ground_truth` checks the real crowd slots build the entry from the
//! programs' literals and the materials' parameters.
//!
//! Skips when there is no adapter. Runs in `just test`.

use std::sync::Arc;

use oag_mesh::mesh::material::{Material, Surface};
use oag_mesh::mesh::{Bounds, DrawCall, GpuVertex, Model, ModelTexture, Texels, slots};
use oag_mesh_render::mesh_render::{self, Scene};

use crate::hd_plasma_ribbon_lit_path::{Pass, draw};

const ENTRY: u32 = 1 << slots::MATERIAL_SHIFT;

fn vertex(position: [f32; 3]) -> GpuVertex {
    GpuVertex {
        quake: 0.0,
        position,
        normal: [0.0, 0.0, 1.0],
        colour: [1.0, 1.0, 1.0, 1.0],
        // The centre of the sprite's first texel.
        texcoord: [0.125, 0.5],
        lightmap_texcoord: [0.5, 0.5],
        lit: 1.0,
        anim: 0,
        xform: 0,
        sun_mask: 1.0,
        // The real crowd's slot word: coverage from alpha, no ambient.
        slots: slots::alpha_channel(3) | slots::NO_AMBIENT | ENTRY,
        specular_exponent: oag_mesh::mesh::DEFAULT_SPECULAR_EXPONENT,
        glow: 0.0,
        texcoord2: [0.5, 0.5],
        tangent: 0,
        depth_bias: 0.0,
    }
}

fn row(label: &str, texels: &[[u8; 4]]) -> Option<Arc<ModelTexture>> {
    Some(Arc::new(ModelTexture {
        label: label.into(),
        width: u32::try_from(texels.len()).expect("a short row"),
        height: 1,
        texels: Texels::Rgba8(texels.concat()),
        mip_count: Some(1),
        lod_code: 0.0,
    }))
}

/// Four sprite texels, red, green, blue, white; the third's alpha is `third_alpha`. The noise
/// is two texels, green 0 then green 188 (half after the sRGB decode, 0.737 stored).
fn model(program: bool, third_alpha: u8) -> Model {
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
        label: "crowd quad".into(),
        indices: vec![0, 1, 2],
        draws: vec![DrawCall {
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
        transparent_draws: Vec::new(),
        alpha_tested_draws: Vec::new(),
        textures: vec![row(
            "sprites",
            &[
                [255, 0, 0, 255],
                [0, 255, 0, 255],
                [0, 0, 255, third_alpha],
                [255, 255, 255, 255],
            ],
        )],
        lightmaps: Vec::new(),
        pad_masks: vec![row("noise", &[[0, 0, 0, 255], [0, 188, 0, 255]])],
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
        // HD's crowd cuts out at `GL_GREATER` 0.5 (`docs/formats/rcsmodel.md`).
        alpha_test_ref: Some(0.5),
        centre: [0.0, 0.0, 0.5],
        radius: 2.0,
        mesh_count: 1,
        anim_tracks: Vec::new(),
        anim_nodes: Vec::new(),
        // `k` 2 puts the noise read on its first texel at time 0; `rate` 0.05, `s` 1.
        materials: vec![Material::of(if program {
            Surface::CrowdBustle {
                uv_scale: 2.0,
                rate: 0.05,
                strength: 1.0,
                noise_fifth: false,
            }
        } else {
            Surface::Constants {
                tint: [0.0; 3],
                offset: 2.0,
                scale: 0.05,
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
fn the_sprite_is_shifted_by_the_noise_scrolled_by_the_clock() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) = pollster::block_on(
        adapter.request_device(&mesh_render::device_descriptor("crowd bustle", &adapter)),
    )
    .expect("requesting the device");
    let at = |model: &Model, seconds: f32, zone: bool, through: Pass| {
        let mut scene = Scene::off();
        scene.light.enabled = 1.0;
        scene.light.direction = [0.0, 0.0, 1.0];
        scene.light.sun = [1.0; 3];
        scene.fog.camera = [0.0, 0.0, 100.5];
        scene.time = [seconds; 4];
        if zone {
            scene.zone.enabled = 1.0;
            // The arena shape keeps the surface's own picture under the grade.
            scene.zone.shape[0] = 1.0;
        }
        draw(&device, &queue, model, scene, through)
    };
    let red = |c: [u8; 4]| c[0] > 128 && c[1] < c[0] / 3 && c[2] < c[0] / 3;
    let blue = |c: [u8; 4]| c[2] > 128 && c[0] < c[2] / 2 && c[1] < c[2] / 2;
    let crowd = model(true, 255);

    // Without the mode the entry is inert, whatever the clock says.
    for seconds in [0.0, 10.0] {
        let plain = at(&model(false, 255), seconds, false, Pass::Opaque);
        assert!(red(plain), "not the mode, {seconds} s: {plain:?}");
    }
    // The noise reads zero at time 0.
    let start = at(&crowd, 0.0, false, Pass::Opaque);
    assert!(red(start), "no shift where the noise is dark: {start:?}");
    // Ten seconds at 0.05 moves the noise read half a texture: the sprite is read half a
    // texture over, the decoded green (an undecoded 0.737 would reach the white texel).
    let later = at(&crowd, 10.0, false, Pass::Opaque);
    assert!(blue(later), "the clock scrolls the noise: {later:?}");
    // The noise repeats every twenty seconds.
    assert_eq!(at(&crowd, 20.0, false, Pass::Opaque), start, "one period");

    // The shifted texel's alpha is the cutout's too: a hole there discards.
    // The pipelines are specialised off the lists the draws sit in.
    let mut holed = model(true, 0);
    holed.alpha_tested_draws = std::mem::take(&mut holed.draws);
    assert!(red(at(&holed, 0.0, false, Pass::AlphaTest)));
    assert_eq!(
        at(&holed, 10.0, false, Pass::AlphaTest),
        [0; 4],
        "the cutout moves with the sprite"
    );

    // The Zone variants run the same two taps, so a Zone frame bustles too.
    assert_ne!(
        at(&crowd, 0.0, true, Pass::Opaque),
        at(&crowd, 10.0, true, Pass::Opaque),
        "a Zone frame moves the sprite"
    );
}
