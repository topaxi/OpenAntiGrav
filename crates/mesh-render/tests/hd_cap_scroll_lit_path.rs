//! Draws one `cf_laserrail_cap` surface through the mesh pipeline and asserts `shade.wesl` runs
//! the program (`mesh::rcs::cap_scroll`), on a fixture needing no game content: the third binding
//! is read at `uv2 + (0, rate * time)`, gated by the diffuse alpha
//! (`docs/formats/rcsmaterial.md`, "The laser-rail caps").
//!
//! `hd_vertex_scroll_ground_truth` checks the real caps build the entry from the programs.
//!
//! The other two uses of the same pictures are 2048's (`mesh::rcs::psp2`, `pair_scroll` and
//! `fragment_clock`): the two-pair signs' vertex tint and `mr_waterfall`'s clocks.
//!
//! Skips when there is no adapter. Runs in `just test`.

use std::sync::Arc;

use oag_mesh::mesh::material::{Material, Surface};
use oag_mesh::mesh::{Bounds, DrawCall, GpuVertex, Model, ModelTexture, Texels, slots};
use oag_mesh_render::mesh_render::{self, Anisotropy, Scene, UNIFORMS_SIZE};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIZE: u32 = 64;
const ENTRY: u32 = 1 << slots::MATERIAL_SHIFT;

fn vertex(position: [f32; 3]) -> GpuVertex {
    GpuVertex {
        quake: 0.0,
        position,
        normal: [0.0, 0.0, 1.0],
        colour: [1.0, 1.0, 1.0, 1.0],
        // The glow ignores the first set: this is the diffuse's coordinate alone.
        texcoord: [0.5, 0.875],
        lightmap_texcoord: [0.5, 0.875],
        lit: 1.0,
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

/// A black diffuse of alpha `alpha`, so what is left of the frame is the glow's.
fn model(program: bool, alpha: u8) -> Model {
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
        textures: vec![picture("black diffuse", &[[0, 0, 0, alpha]])],
        lightmaps: Vec::new(),
        pad_masks: vec![picture(
            "glow rows",
            &[
                [0, 0, 0, 255],
                [255, 0, 0, 255],
                [0, 255, 0, 255],
                [0, 0, 255, 255],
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
            Surface::CapScroll {
                rate: [0.0, 1.0],
                weight: oag_mesh::mesh::material::GlowWeight::DiffuseAlpha,
                tint: [1.0; 3],
            }
        } else {
            Surface::Constants {
                tint: [1.0; 3],
                offset: 0.0,
                scale: 1.0,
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
fn the_glow_is_read_at_the_second_set_scrolled_by_the_clock_through_the_alpha() {
    let Some(draw) = drawer() else {
        return;
    };
    let at = |model: &Model, seconds: f32, zone: bool| {
        let mut scene = Scene::off();
        scene.light.enabled = 1.0;
        scene.light.direction = [0.0, 0.0, 1.0];
        scene.fog.camera = [0.0, 0.0, 100.5];
        scene.time = [seconds; 4];
        if zone {
            scene.zone.enabled = 1.0;
            // The arena shape keeps the surface's own picture under the grade.
            scene.zone.shape[0] = 1.0;
        }
        draw(model, scene)
    };
    // Filtering at a row centre may bleed a little of a neighbouring row in.
    let dominates = |c: [u8; 4], channel: usize| {
        c[channel] > 128 && (0..3).all(|n| n == channel || c[n] < c[channel] / 3)
    };

    let cap = model(true, 255);
    let start = at(&cap, 0.0, false);
    assert!(dominates(start, 0), "the second set's row, red: {start:?}");
    // A quarter second at rate 1 moves `v` one row down.
    let later = at(&cap, 0.25, false);
    assert!(dominates(later, 1), "the clock scrolls uv2.y: {later:?}");

    let dark = |c: [u8; 4]| c[..3].iter().all(|&v| v < 8);
    let still = at(&model(false, 255), 0.25, false);
    assert!(
        dark(still),
        "without the mode the entry is inert: {still:?}"
    );
    let masked = at(&model(true, 0), 0.25, false);
    assert!(dark(masked), "the diffuse alpha gates the glow: {masked:?}");
    assert_eq!(
        at(&cap, 0.25, true),
        at(&model(false, 255), 0.25, true),
        "a Zone frame draws the surface as if the entry had no mode"
    );
}

/// `animhexlights` (mode 50): `D * E * glow` with `E` read at the second set moved along `u`; a
/// black base tint leaves only that term.
#[test]
fn the_hex_glow_is_read_at_the_second_set_scrolled_along_u() {
    let Some(draw) = drawer() else {
        return;
    };
    let mut m = model(true, 255);
    m.textures = vec![picture("white diffuse", &[[255, 255, 255, 255]])];
    m.pad_masks = vec![Some(Arc::new(ModelTexture {
        label: "glow columns".into(),
        width: 4,
        height: 1,
        texels: Texels::Rgba8(
            [
                [0, 0, 0, 255],
                [255, 0, 0, 255],
                [0, 255, 0, 255],
                [0, 0, 255, 255],
            ]
            .concat(),
        ),
        mip_count: Some(1),
        lod_code: 0.0,
    }))];
    m.materials = vec![
        Material::of(Surface::HexLights {
            tint: [0.0; 3],
            speed: 1.0,
        }),
        Material::of(Surface::HexGlow { tint: [1.0; 3] }),
    ];
    // The centre of the second column.
    for v in &mut m.vertices {
        v.texcoord2 = [0.375, 0.5];
    }
    let dominates = |c: [u8; 4], channel: usize| {
        c[channel] > 128 && (0..3).all(|n| n == channel || c[n] < c[channel] / 3)
    };
    let start = draw(&m, lit_at(0.0));
    assert!(dominates(start, 0), "the second column, red: {start:?}");
    let later = draw(&m, lit_at(0.25));
    assert!(dominates(later, 1), "the clock scrolls uv2.x: {later:?}");
}

/// `animlights` (mode 43 on an `EmissiveAdd::GradientCell` entry): `D * G` with `G` read at the
/// second set moved along `u`; a white `D` leaves the gradient's columns.
#[test]
fn the_light_strips_gradient_is_read_at_the_second_set_scrolled_along_u() {
    let Some(draw) = drawer() else {
        return;
    };
    let mut m = model(true, 255);
    m.textures = vec![picture("white strip", &[[255, 255, 255, 255]])];
    m.pad_masks = vec![Some(Arc::new(ModelTexture {
        label: "gradient columns".into(),
        width: 4,
        height: 1,
        texels: Texels::Rgba8(
            [
                [0, 0, 0, 255],
                [255, 0, 0, 255],
                [0, 255, 0, 255],
                [0, 0, 255, 255],
            ]
            .concat(),
        ),
        mip_count: Some(1),
        lod_code: 0.0,
    }))];
    m.materials = vec![Material::of(Surface::EmissiveAdd {
        kind: oag_mesh::mesh::material::AddKind::GradientCell,
        tint: [1.0; 3],
        scroll: 1.0,
    })];
    for v in &mut m.vertices {
        v.texcoord2 = [0.375, 0.5];
    }
    let dominates = |c: [u8; 4], channel: usize| {
        (0..3).all(|n| n == channel || c[n] < c[channel] / 3) && c[channel] > 32
    };
    let start = draw(&m, lit_at(0.0));
    assert!(dominates(start, 0), "the second column, red: {start:?}");
    let later = draw(&m, lit_at(0.25));
    assert!(dominates(later, 1), "the clock scrolls uv2.x: {later:?}");
}

/// `cf_waterfall` (mode 51): the foam falls in `v` with the clock, and where the spray's alpha is
/// zero nothing draws.
#[test]
fn the_waterfalls_foam_falls_and_takes_the_sprays_alpha() {
    let Some(draw) = drawer() else {
        return;
    };
    let rows = |alpha: u8| {
        Some(Arc::new(ModelTexture {
            label: "foam rows".into(),
            width: 1,
            height: 4,
            texels: Texels::Rgba8(
                [
                    [0, 0, 0, alpha],
                    [255, 0, 0, alpha],
                    [0, 255, 0, alpha],
                    [0, 0, 255, alpha],
                ]
                .concat(),
            ),
            mip_count: Some(1),
            lod_code: 0.0,
        }))
    };
    let mut m = model(true, 255);
    m.textures = vec![rows(255)];
    m.transparent_draws[0].blend = Some(oag_vex::vex::BlendClass::AlphaOver);
    m.pad_masks = vec![picture("opaque spray", &[[0, 0, 0, 255]])];
    m.materials = vec![Material::of(Surface::TwoScroll {
        first: [0.0, 1.0],
        second: [0.0, 0.5],
        sum: false,
    })];
    for v in &mut m.vertices {
        v.texcoord = [0.5, 0.375];
    }
    let dominates = |c: [u8; 4], channel: usize| {
        (0..3).all(|n| n == channel || c[n] < c[channel] / 3) && c[channel] > 32
    };
    let start = draw(&m, lit_at(0.0));
    assert!(dominates(start, 0), "the second row, red: {start:?}");
    let later = draw(&m, lit_at(0.25));
    assert!(dominates(later, 1), "the foam fell a row: {later:?}");
    m.pad_masks = vec![picture("clear spray", &[[0, 0, 0, 0]])];
    let none = draw(&m, lit_at(0.0));
    assert!(none[0] < 32, "no spray alpha, no foam: {none:?}");
}

/// `and_waterfall` (mode 54): the two taps multiply under the light, the third's alpha is added
/// after it, and the alpha is the two taps' times the gain, moved by the clock.
#[test]
fn the_bubble_fall_multiplies_two_taps_and_takes_their_alpha() {
    let Some(draw) = drawer() else {
        return;
    };
    let mut m = model(true, 255);
    // The first column is read by the two taps, the second (no alpha) by the added term at
    // three times their coordinate: red row, green row.
    m.textures = vec![Some(Arc::new(ModelTexture {
        label: "bubble rows".into(),
        width: 2,
        height: 2,
        texels: Texels::Rgba8(
            [
                [255, 0, 0, 255],
                [0, 0, 0, 0],
                [0, 255, 0, 255],
                [0, 0, 0, 0],
            ]
            .concat(),
        ),
        mip_count: Some(1),
        lod_code: 0.0,
    }))];
    m.transparent_draws[0].blend = Some(oag_vex::vex::BlendClass::AlphaOver);
    let fall = |gain| {
        Material::of(Surface::BubbleFall {
            rate: [0.0, 1.0],
            second_rate: 1.0,
            scale: 3.0,
            gain,
        })
    };
    m.materials = vec![fall(1.0)];
    for v in &mut m.vertices {
        v.texcoord = [0.25, 0.25];
    }
    let start = draw(&m, lit_at(0.0));
    let later = draw(&m, lit_at(0.5));
    assert!(start[0] > 64 && start[1] < 32, "red squared: {start:?}");
    assert!(later[1] > 64 && later[0] < 32, "both taps moved: {later:?}");
    m.materials = vec![fall(0.0)];
    let none = draw(&m, lit_at(0.0));
    assert!(
        none[0] < 32 && none[1] < 32,
        "no alpha, nothing drawn: {none:?}"
    );
}

/// Mode 48's alpha is its fourth picture's, not the diffuse's.
#[test]
fn the_waterfalls_alpha_is_the_fourth_pictures() {
    let Some(draw) = drawer() else {
        return;
    };
    let mut m = model(true, 255);
    m.textures = vec![picture("white diffuse", &[[255, 255, 255, 255]])];
    m.pad_masks = vec![picture("no highlight", &[[0, 0, 0, 0]])];
    m.transparent_draws[0].blend = Some(oag_vex::vex::BlendClass::AlphaOver);
    m.materials = vec![Material::of(Surface::Waterfall {
        emissive: [0.0; 2],
        alpha: [0.0; 2],
    })];
    let mut at = |alpha: u8| {
        m.wave_maps = vec![picture("alpha", &[[0, 0, 0, alpha]])];
        draw(&m, lit_at(0.0))
    };
    let opaque = at(255);
    let clear = at(0);
    assert!(opaque[0] > 128, "{opaque:?}");
    assert!(clear[0] < 32, "{clear:?}");
}

/// `dc_hologramwithstatic2` (mode 51, summed): the two pictures add, the first scrolled in `u`,
/// the second in `v`.
#[test]
fn the_two_scroll_sum_moves_each_picture_along_its_own_axis() {
    let Some(draw) = drawer() else {
        return;
    };
    let strip = |width: u32, texels: [[u8; 4]; 2]| {
        Some(Arc::new(ModelTexture {
            label: "two texels".into(),
            width,
            height: 3 - width,
            texels: Texels::Rgba8(texels.concat()),
            mip_count: Some(1),
            lod_code: 0.0,
        }))
    };
    let mut m = model(true, 255);
    // Red then black along `u`, black then green along `v`.
    m.textures = vec![strip(2, [[255, 0, 0, 255], [0, 0, 0, 255]])];
    m.pad_masks = vec![strip(1, [[0, 0, 0, 255], [0, 255, 0, 255]])];
    m.materials = vec![Material::of(Surface::TwoScroll {
        first: [1.0, 0.0],
        second: [0.0, 2.0],
        sum: true,
    })];
    for v in &mut m.vertices {
        v.texcoord = [0.25, 0.25];
    }
    let start = draw(&m, lit_at(0.0));
    assert!(start[0] > 128 && start[1] < 32, "red alone: {start:?}");
    let green = draw(&m, lit_at(0.25));
    assert!(green[1] > 128, "the second moved in v: {green:?}");
    let later = draw(&m, lit_at(0.5));
    assert!(
        later[0] < 32 && later[1] < 32,
        "the first moved in u: {later:?}"
    );
}

/// A draw of a model under a scene on the test adapter, or `None` where there is none.
fn drawer() -> Option<impl Fn(&Model, Scene) -> [u8; 4]> {
    let frame = frame_drawer()?;
    Some(move |model: &Model, scene| {
        let pixels = frame(model, scene);
        // Dead centre of the triangle.
        let at = (((SIZE / 2) * SIZE + SIZE / 2) * 4) as usize;
        [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
    })
}

/// The whole frame of `model` under `scene`, `RGBA8`; `None` with no adapter.
pub(crate) fn frame_drawer() -> Option<impl Fn(&Model, Scene) -> Vec<u8>> {
    frame_drawer_on(mesh_render::ShadowReceiver::Never)
}

/// [`frame_drawer`] through the pipeline of `receiver`: a circuit's track is `Both`.
fn frame_drawer_on(
    receiver: mesh_render::ShadowReceiver,
) -> Option<impl Fn(&Model, Scene) -> Vec<u8>> {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return None;
    };
    let (device, queue) = pollster::block_on(
        adapter.request_device(&mesh_render::device_descriptor("cap scroll", &adapter)),
    )
    .expect("requesting the device");
    Some(move |model: &Model, scene| draw(&device, &queue, model, scene, receiver))
}

fn lit_at(seconds: f32) -> Scene {
    let mut scene = Scene::off();
    scene.light.enabled = 1.0;
    scene.light.direction = [0.0, 0.0, 1.0];
    scene.light.sun = [0.6; 3];
    scene.light.ambient = [0.4; 3];
    scene.fog.camera = [0.0, 0.0, 100.5];
    scene.time = [seconds; 4];
    scene
}

/// 2048's `GlowTint` multiplies the moving picture: a green tint drops the red row.
#[test]
fn the_entrys_tint_multiplies_the_moving_picture() {
    let Some(draw) = drawer() else {
        return;
    };
    let tinted = |tint: [f32; 3]| {
        let mut m = model(true, 255);
        m.materials = vec![Material::of(Surface::CapScroll {
            rate: [0.0, 1.0],
            weight: oag_mesh::mesh::material::GlowWeight::DiffuseAlpha,
            tint,
        })];
        draw(&m, lit_at(0.0))
    };
    let red = tinted([1.0; 3]);
    let cut = tinted([0.0, 1.0, 1.0]);
    assert!(red[0] > 128, "{red:?}");
    assert!(cut[0] < 8, "{cut:?}");
}

#[test]
fn a_two_pair_signs_vertex_colour_tints_its_moving_picture_and_not_its_base() {
    let Some(draw) = drawer() else {
        return;
    };
    let sign = |diffuse: [u8; 4], tint: [f32; 3]| {
        let mut m = model(true, 255);
        m.textures = vec![picture("base", &[diffuse])];
        m.materials = vec![Material::of(Surface::CapScroll {
            rate: [0.0, 1.0],
            weight: oag_mesh::mesh::material::GlowWeight::VertexColour,
            tint: [1.0; 3],
        })];
        for v in &mut m.vertices {
            v.colour = [tint[0], tint[1], tint[2], 1.0];
        }
        m
    };
    let at = |m: &Model, seconds| draw(m, lit_at(seconds));

    // The glow's row is red at 0 s and green a quarter second on; a green tint keeps the second.
    let green = sign([0, 0, 0, 255], [0.0, 1.0, 0.0]);
    let start = at(&green, 0.0);
    assert!(start[..3].iter().all(|&c| c < 8), "{start:?}");
    let later = at(&green, 0.25);
    assert!(later[1] > 128 && later[0] < 64, "{later:?}");

    // The base takes no vertex colour: a black tint leaves it as a white one does.
    let base = [128, 128, 128, 255];
    let black = at(&sign(base, [0.0; 3]), 0.0);
    assert!(black[2] > 32, "{black:?}");
    assert_eq!(black[2], at(&sign(base, [1.0; 3]), 0.0)[2]);
}

/// On HD the colour lane is the per-vertex light (`Model::vertex_colour_is_light`), but on a
/// two-pair sign it holds `VertexColour1`: the base picture is lit as if the vertex had none.
#[test]
fn an_hd_signs_vertex_colour_is_not_added_to_its_base_as_vertex_light() {
    let Some(draw) = drawer() else {
        return;
    };
    let surface = |program: bool, lane: f32| {
        let mut m = model(program, 255);
        m.vertex_colour_is_light = true;
        m.textures = vec![picture("base", &[[128, 128, 128, 255]])];
        if program {
            m.materials = vec![Material::of(Surface::CapScroll {
                rate: [0.0, 1.0],
                weight: oag_mesh::mesh::material::GlowWeight::VertexColour,
                tint: [1.0; 3],
            })];
        }
        for v in &mut m.vertices {
            v.colour = [lane, lane, lane, 1.0];
        }
        draw(&m, lit_at(0.0))
    };
    // The glow's row at 0 s is red, so green and blue are the base's alone.
    let sign = surface(true, 1.0);
    let unlit_lane = surface(false, 0.0);
    assert_eq!(sign[1..3], unlit_lane[1..3], "{sign:?} {unlit_lane:?}");
    assert!(surface(false, 1.0)[2] > unlit_lane[2] + 16);
}

#[test]
fn a_nova_signs_tint_rides_the_specular_lane_and_its_light_stays() {
    let Some(draw) = drawer() else {
        return;
    };
    let sign = |diffuse: [u8; 4], tint: u32, light: f32| {
        let mut m = model(true, 255);
        m.textures = vec![picture("base", &[diffuse])];
        m.materials = vec![Material::of(Surface::CapScroll {
            rate: [0.0, 1.0],
            weight: oag_mesh::mesh::material::GlowWeight::VertexColour,
            tint: [1.0; 3],
        })];
        for v in &mut m.vertices {
            v.colour = [light, light, light, 1.0];
            v.sun_mask = 2.0;
            v.specular_exponent = tint as f32;
        }
        m
    };
    let at = |m: &Model, seconds| draw(m, lit_at(seconds));

    let green = sign([0, 0, 0, 255], 0x00_ff_00, 0.0);
    let later = at(&green, 0.25);
    assert!(later[1] > 128 && later[0] < 64, "{later:?}");
    let base = [96, 96, 96, 255];
    let dim = at(&sign(base, 0, 0.0), 0.0);
    let lit = at(&sign(base, 0, 0.5), 0.0);
    assert!(
        lit[2] > dim[2] + 16,
        "the NOVA light still adds: {dim:?} {lit:?}"
    );
}

#[test]
fn a_waterfall_adds_its_emissive_alpha_and_takes_the_decals_alpha_each_at_its_own_rate() {
    let Some(draw) = drawer() else {
        return;
    };
    let mut m = model(true, 255);
    m.textures = vec![picture("black diffuse", &[[0, 0, 0, 255]])];
    m.pad_masks = vec![picture(
        "emissive rows",
        &[[0, 0, 0, 0], [0, 0, 0, 255], [0, 0, 0, 0], [0, 0, 0, 0]],
    )];
    m.wave_maps = vec![picture(
        "decal rows",
        &[[0, 0, 0, 255], [0, 0, 0, 0], [0, 0, 0, 255], [0, 0, 0, 255]],
    )];
    m.materials = vec![Material::of(Surface::Waterfall {
        emissive: [0.0, 0.5],
        alpha: [0.0, -0.5],
    })];
    let at = |seconds| draw(&m, lit_at(seconds));

    let start = at(0.0);
    assert!(
        start[..3].iter().all(|&c| c > 128),
        "row 1's alpha: {start:?}"
    );
    // The emissive has moved on a row, the decal (still opaque) not onto its clear one.
    let moved = at(0.5);
    assert!(moved[..3].iter().all(|&c| c < 32), "{moved:?}");
    // A second on the decal reads its clear row, and nothing is drawn.
    let gone = at(1.0);
    assert!(gone[..3].iter().all(|&c| c < 8), "{gone:?}");
}

/// Identity camera and model, so clip space is model space.
fn uniforms() -> Vec<u8> {
    let identity: [[f32; 4]; 4] = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let mut bytes = Vec::new();
    bytes.extend_from_slice(bytemuck::cast_slice(&identity)); // view_projection
    bytes.extend_from_slice(bytemuck::cast_slice(&identity)); // model
    bytes.extend_from_slice(&[0u8; 32]); // the four pad floats, then the environment-probe layer and its padding
    bytes.extend_from_slice(&[0u8; 32]); // hull point lights
    bytes.extend_from_slice(bytemuck::cast_slice(&identity)); // prev_mvp
    assert_eq!(bytes.len() as u64, UNIFORMS_SIZE);
    bytes
}

/// Draws the model once into a `SIZE`x`SIZE` target and reads the centre back.
fn draw(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    model: &Model,
    scene: Scene,
    receiver: mesh_render::ShadowReceiver,
) -> Vec<u8> {
    let built = mesh_render::build(
        device,
        queue,
        model,
        mesh_render::BuildOptions {
            anisotropy: Anisotropy::Off,
            receives_shadow: receiver,
            ..mesh_render::BuildOptions::new(FORMAT)
        },
    )
    .expect("building the mesh pipeline");
    queue.write_buffer(&built.fog_buffer, 0, bytemuck::bytes_of(&scene));

    let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("glow uniforms"),
        size: UNIFORMS_SIZE,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&uniform_buffer, 0, &uniforms());
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("glow uniforms"),
        layout: &built.pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: uniform_buffer.as_entire_binding(),
        }],
    });

    let extent = wgpu::Extent3d {
        width: SIZE,
        height: SIZE,
        depth_or_array_layers: 1,
    };
    let make = |label, format, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    let colour = make(
        "colour",
        FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let depth = make(
        "depth",
        mesh_render::DEPTH_FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    );
    let colour_view = colour.create_view(&Default::default());
    let depth_view = depth.create_view(&Default::default());

    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("glow"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &colour_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&built.blend_pipeline[0]);
        pass.set_bind_group(0, &bind_group, &[0]);
        // Slot 1: the model's own textures. Slot 0 is `build`'s white 1x1.
        pass.set_bind_group(1, &built.texture_binds[1], &[]);
        pass.set_bind_group(2, &built.fog_bind, &[0]);
        pass.set_bind_group(3, &built.anim_bind, &[]);
        pass.set_vertex_buffer(0, built.geometry.sole().slice(..));
        pass.set_index_buffer(built.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..u32::try_from(model.indices.len()).expect("few"), 0, 0..1);
    }

    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("glow readback"),
        size: u64::from(SIZE * SIZE * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        colour.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIZE * 4),
                rows_per_image: None,
            },
        },
        extent,
    );
    queue.submit(Some(encoder.finish()));
    readback.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("draining the queue");
    let mapped = readback.slice(..).get_mapped_range().expect("mapping");
    mapped.to_vec()
}

/// The one-pair sign: a program fed no light whose `VertexColour1` multiplies the picture.
#[test]
fn an_emissive_factor_surface_is_its_picture_times_the_vertex_colour() {
    let Some(circuit) = frame_drawer_on(mesh_render::ShadowReceiver::Both) else {
        return;
    };
    let mut m = model(false, 255);
    m.vertex_colour_is_light = true;
    m.textures = vec![picture("white", &[[255, 255, 255, 255]])];
    m.materials = vec![
        Material::of(Surface::Lit).lit_by(oag_mesh::mesh::material::Lighting {
            ambient: false,
            sun: false,
            colour_factor: true,
        }),
    ];
    for v in &mut m.vertices {
        v.colour = [0.0, 1.0, 1.0, 1.0];
        v.sun_mask = oag_mesh::mesh::factor_sun_mask(1.0);
        v.slots |= slots::NO_AMBIENT | slots::NO_SUN;
    }
    let mut scene = Scene::off();
    scene.light.enabled = 1.0;
    scene.fog.camera = [0.0, 0.0, 100.5];
    let frame = circuit(&m, scene);
    let at = (((SIZE / 2) * SIZE + SIZE / 2) * 4) as usize;
    let pixel = &frame[at..at + 3];
    assert!(
        pixel[0] < 8 && pixel[1] > 128 && pixel[2] > 128,
        "cyan: {pixel:?}"
    );
}
