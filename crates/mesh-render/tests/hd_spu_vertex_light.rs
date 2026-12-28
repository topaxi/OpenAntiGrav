//! Draws one lit surface through the mesh pipeline with Wipeout HD's SPU
//! vertex-light list bound, and asserts what `spu_light_sum` leaves.
//!
//! The formula under test is `EdgeGeom`'s, read off the SPU job
//! (`docs/ghidra/functions/ps3-hdfury-eu/renderer.md`, "`EdgeGeom`'s light
//! path is read"): per light within range, `max(0, 1 - |d| / D)^w *
//! max(0, N . L) * colour`, summed per vertex and added to the pre-albedo
//! diffuse sum. Rather than pin one encoded pixel, which would also pin the
//! target's transfer curve, this asserts the properties that distinguish the
//! formula from its neighbours: no list draws black under a zeroed rig; a
//! light in front of the surface draws its own hue, red over green over blue;
//! a light at `D` contributes nothing at all (the falloff is a hard zero, not
//! a tail); a light behind the surface is cut by `N . L`; a longer range is
//! brighter and a higher exponent dimmer; and the array is read to `count`,
//! not to its end.
//!
//! Skips when there is no adapter, like `hd_emissive_lit_path.rs`. Needs no
//! game content, so it runs in `just test`.

use std::sync::Arc;

use oag_mesh::mesh::{Bounds, DrawCall, GpuVertex, Model, ModelTexture, Texels, slots};
use oag_mesh_render::mesh_render::{
    self, Anisotropy, Light, Scene, SpuLight, SpuLights, UNIFORMS_SIZE,
};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIZE: u32 = 64;

/// A Fury engine at rest, scaled down so the sum stays inside the target:
/// the `1 : 0.25 : 0.1` ratio is the literal's own.
const COLOUR: [f32; 3] = [0.4, 0.1, 0.04];

fn vertex(position: [f32; 3]) -> GpuVertex {
    GpuVertex {
        quake: 0.0,
        position,
        // Facing the camera, which is what a light on `+Z` shines on.
        normal: [0.0, 0.0, 1.0],
        colour: [1.0, 1.0, 1.0, 1.0],
        texcoord: [0.0, 0.0],
        lightmap_texcoord: [0.0, 0.0],
        // The authored path - every HD track chunk.
        lit: 1.0,
        anim: 0,
        xform: 0,
        sun_mask: 1.0,
        // `NO_AMBIENT`, so the constant ambient does not join the sum and a
        // black rig leaves the SPU term alone; not `NO_SUN`, so the chunk is
        // not `EMISSIVE`, which would replace the sum with `1.0` outright.
        slots: slots::DEFAULT | slots::NO_AMBIENT,
        specular_exponent: oag_mesh::mesh::DEFAULT_SPECULAR_EXPONENT,
        glow: 0.0,
        texcoord2: [0.0, 0.0],
        tangent: 0,
        depth_bias: 0.0,
    }
}

fn texture(label: &str, rgba: [u8; 4]) -> Arc<ModelTexture> {
    Arc::new(ModelTexture {
        label: label.into(),
        width: 1,
        height: 1,
        texels: Texels::Rgba8(rgba.to_vec()),
        mip_count: None,
        lod_code: 0.0,
    })
}

/// One triangle at `z = 0.5`, a white albedo, no second texture.
fn model() -> Model {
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
        label: "hd spu vertex light quad".into(),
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
        alpha_tested_draws: Vec::new(),
        transparent_draws: Vec::new(),
        textures: vec![Some(texture("white albedo", [255, 255, 255, 255]))],
        lightmaps: vec![None],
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
        centre: [0.0, 0.0, 0.5],
        radius: 2.0,
        mesh_count: 1,
        anim_tracks: Vec::new(),
        anim_nodes: Vec::new(),
        materials: Vec::new(),
        vertices: vec![
            vertex([-0.9, -0.9, 0.5]),
            vertex([0.9, -0.9, 0.5]),
            vertex([0.0, 0.9, 0.5]),
        ],
    }
}

/// A black authored rig: no sun, no ambient, the prelit curve at the
/// identity over a black placeholder. Everything the pixel shows is the SPU
/// term.
fn black_rig() -> Scene {
    let mut scene = Scene::off();
    scene.light = Light::authored([0.0, 0.0, 1.0], [0.0; 3], [0.0; 3], [1.0; 3], [1.0; 3], 0.0);
    // Dead in front and far away, so the eye-dependent terms vanish - see
    // `zone_recolour.rs` for what `Fog::off`'s origin does to a quad at
    // `z = 0.5` otherwise.
    scene.fog.camera = [0.0, 0.0, 100.5];
    scene
}

fn light(position: [f32; 3], range: f32) -> SpuLight {
    SpuLight {
        position: [position[0], position[1], position[2], 1.0],
        colour: [COLOUR[0], COLOUR[1], COLOUR[2], range],
    }
}

#[test]
fn the_spu_light_sum_is_edgegeoms_formula() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let model = model();

    // No list: a black rig draws black.
    let none = draw(&device, &queue, &model, black_rig());
    assert_eq!(
        (none[0], none[1], none[2]),
        (0, 0, 0),
        "no lights, black rig"
    );

    // One light half a range in front of the surface: its own hue arrives,
    // `1 : 0.25 : 0.1` in linear light - red over green over blue, none of
    // them black. Per vertex, as the original: the three corners each see
    // their own distance and `N . L`, and the centre pixel is their blend.
    let mut lit = black_rig();
    lit.spu_lights = SpuLights::from_slice(&[light([0.0, 0.0, 1.5], 2.0)]);
    let front = draw(&device, &queue, &model, lit);
    assert!(
        front[0] > front[1] && front[1] > front[2] && front[2] > 0,
        "a light in front should draw its hue, red over green over blue: {front:?}"
    );

    // The same light exactly `D` away: the falloff is a hard zero.
    let mut edge = black_rig();
    edge.spu_lights = SpuLights::from_slice(&[light([0.0, 0.0, 2.5], 2.0)]);
    let at_range = draw(&device, &queue, &model, edge);
    assert_eq!(
        (at_range[0], at_range[1], at_range[2]),
        (0, 0, 0),
        "a light at its own range contributes nothing"
    );

    // Behind the surface: cut by `N . L`.
    let mut behind = black_rig();
    behind.spu_lights = SpuLights::from_slice(&[light([0.0, 0.0, -0.5], 2.0)]);
    let back = draw(&device, &queue, &model, behind);
    assert_eq!(
        (back[0], back[1], back[2]),
        (0, 0, 0),
        "a light behind the surface is cut by N.L"
    );

    // A longer range is brighter: `1 - |d| / D` grows with `D`.
    let mut wide = black_rig();
    wide.spu_lights = SpuLights::from_slice(&[light([0.0, 0.0, 1.5], 4.0)]);
    let wider = draw(&device, &queue, &model, wide);
    assert!(
        wider[0] > front[0],
        "twice the range should be brighter: {wider:?} vs {front:?}"
    );

    // A higher exponent is dimmer: `att < 1`, so `att^2 < att`.
    let mut steep = black_rig();
    let mut record = light([0.0, 0.0, 1.5], 2.0);
    record.position[3] = 2.0;
    steep.spu_lights = SpuLights::from_slice(&[record]);
    let steeper = draw(&device, &queue, &model, steep);
    assert!(
        steeper[0] < front[0] && steeper[0] > 0,
        "w = 2 should be dimmer than w = 1 and still lit: {steeper:?} vs {front:?}"
    );

    // Only `count` records are read: a second record past the count is
    // ignored even though it sits in the array.
    let mut counted = black_rig();
    counted.spu_lights = SpuLights::from_slice(&[light([0.0, 0.0, 2.5], 2.0)]);
    counted.spu_lights.lights[1] = light([0.0, 0.0, 1.5], 2.0);
    let bounded = draw(&device, &queue, &model, counted);
    assert_eq!(
        (bounded[0], bounded[1], bounded[2]),
        (0, 0, 0),
        "a record past `count` must not be summed"
    );
}

/// A road draw's lights are the first six of the frame's list whose sphere reaches its bound
/// (`docs/ghidra/functions/vita-2048-eu-v104/engine-light.md`, "The per-draw selection measured in
/// a scratch build"): eight lights all reaching the triangle, the last two strong, draw as the
/// first six alone, and as all eight where the vertex names no bound.
#[test]
fn a_draw_keeps_the_first_six_of_eight_lights_that_reach_its_bound() {
    use oag_mesh::mesh::Overlap;
    use oag_mesh::mesh::{LightBound, UNLIT_BOUND, pack_quake};
    use oag_mesh_render::mesh_render::light_select::{ORIGINAL_CAP, TABLE_BYTES, table};
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let mut bounded = model();
    bounded.light_bounds = vec![LightBound {
        lo: [-0.9, -0.9, 0.5],
        hi: [0.9, 0.9, 0.5],
    }];
    for v in &mut bounded.vertices {
        v.quake = pack_quake(false, Some(0));
    }
    let unbounded = model();
    let eight: Vec<SpuLight> = (0..8)
        .map(|i| {
            let mut l = light([0.0, 0.0, 1.5], 2.0);
            let gain = if i < 6 { 0.1 } else { 0.6 };
            for c in &mut l.colour[..3] {
                *c *= gain;
            }
            l
        })
        .collect();
    let lit = |lights: &[SpuLight]| {
        let mut scene = black_rig();
        scene.spu_lights = SpuLights::from_slice(lights);
        scene
    };
    let order: Vec<usize> = (0..8).collect();
    let words = table(
        &bounded.light_bounds,
        &eight,
        &order,
        (ORIGINAL_CAP, Overlap::SphereAgainstBox),
    );
    let select = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("light select"),
        size: TABLE_BYTES,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&select, 0, bytemuck::cast_slice(&words));

    let all = draw_selected(&device, &queue, &unbounded, lit(&eight), Some(&select));
    let first_six = draw(&device, &queue, &unbounded, lit(&eight[..6]));
    let selected = draw_selected(&device, &queue, &bounded, lit(&eight), Some(&select));
    let no_table = draw(&device, &queue, &bounded, lit(&eight));
    assert!(
        all[0] > first_six[0],
        "the last two lights are strong: {all:?} against {first_six:?}"
    );
    assert_eq!(
        selected, first_six,
        "a draw whose bound eight lights reach takes the first six"
    );
    assert_eq!(
        no_table, all,
        "a zeroed table keeps every light, as a title with no cap draws"
    );
    // A node-bound or skinned circuit draw names no light at all, table or none.
    let mut excluded = model();
    for v in &mut excluded.vertices {
        v.quake = pack_quake(false, Some(UNLIT_BOUND));
    }
    let none = draw(&device, &queue, &excluded, lit(&[]));
    for select in [None, Some(&select)] {
        let drawn = draw_selected(&device, &queue, &excluded, lit(&eight), select);
        assert_eq!(drawn, none, "an excluded draw takes no vertex light");
    }
}

/// HD's authored spot lights (`docs/rendering/hd-spot-lights.md`): a chunk that lists one is lit
/// by it, one that lists none is not, and the authored radius does not dim it, since the program
/// measures the length of the normalised direction.
#[test]
fn a_listed_spot_light_lights_the_surface_whatever_its_distance() {
    use oag_mesh::mesh::{pack_quake, spot_bound};
    use oag_mesh_render::mesh_render::spot_table::{self, SpotEntry};
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let mut listed = model();
    for v in &mut listed.vertices {
        v.quake = pack_quake(false, spot_bound([Some(0), None]));
    }
    // 100 units in front, far past the light's own 40, with a cookie the matrix samples at its
    // middle wherever the point is.
    let entry = SpotEntry {
        position: [0.0, 0.0, 100.0],
        outer: 40.0,
        inverse_range: 1.0 / 15.0,
        colour: COLOUR,
        specular_scale: 0.0,
        proj: [[0.0; 4], [0.0; 4], [0.0; 4], [0.5, 0.5, 0.0, 1.0]],
    };
    let words = spot_table::words(&[entry], &[255; spot_table::COOKIE_SIZE.pow(2)]);
    let maps = |table| mesh_render::ShadowMaps {
        spot_table: table,
        ..mesh_render::ShadowMaps::NONE
    };
    let lit = draw_with(
        &device,
        &queue,
        &listed,
        black_rig(),
        maps(Some(&words[..])),
    );
    assert!(
        lit[0] > lit[1] && lit[1] > lit[2] && lit[2] > 0,
        "a listed light should draw its hue: {lit:?}"
    );
    let unbound = draw_with(&device, &queue, &listed, black_rig(), maps(None));
    assert_eq!(
        (unbound[0], unbound[1], unbound[2]),
        (0, 0, 0),
        "no table, no light"
    );
    let unlisted = draw_with(
        &device,
        &queue,
        &model(),
        black_rig(),
        maps(Some(&words[..])),
    );
    assert_eq!(
        (unlisted[0], unlisted[1], unlisted[2]),
        (0, 0, 0),
        "a chunk that lists no light takes none"
    );
    let mut hidden = words.clone();
    hidden[spot_table::VISIBILITY_OFFSET as usize / 4] = 0;
    let culled = draw_with(
        &device,
        &queue,
        &listed,
        black_rig(),
        maps(Some(&hidden[..])),
    );
    assert_eq!(
        (culled[0], culled[1], culled[2]),
        (0, 0, 0),
        "a light outside the view lights nothing"
    );
    // The original decodes the cookie from sRGB, so a texel of 148 throws 0.2961 of the
    // colour, not 148/255 of it.
    let through = |cookie: u8, scale: f32| {
        let entry = SpotEntry {
            colour: COLOUR.map(|c| c * scale),
            ..entry
        };
        let words = spot_table::words(&[entry], &[cookie; spot_table::COOKIE_SIZE.pow(2)]);
        let maps = mesh_render::ShadowMaps {
            spot_table: Some(&words[..]),
            ..mesh_render::ShadowMaps::NONE
        };
        draw_with(&device, &queue, &listed, black_rig(), maps)
    };
    let (grey, decoded) = (through(148, 1.0), through(255, 0.2961));
    assert!(
        grey[..3]
            .iter()
            .zip(&decoded[..3])
            .all(|(a, b)| a.abs_diff(*b) <= 1),
        "a cookie texel of 148 drew {grey:?}, its linear value {decoded:?}"
    );
}

/// A three-layer depth array of `size`, everything at the far plane but the square of `rank` on
/// the lamp layer, which holds `depth`.
fn lamp_maps(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    size: u32,
    rank: usize,
    depth: f32,
) -> wgpu::TextureView {
    use oag_mesh_render::mesh_render::SHADOW_DEPTH_FORMAT;
    use oag_mesh_render::mesh_render::spot_table::{LAMP_LAYER, lamp_square};
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("lamp maps"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: LAMP_LAYER + 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: SHADOW_DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("fill"),
        source: wgpu::ShaderSource::Wgsl(
            "@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
                let xy = vec2<f32>(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0);
                return vec4<f32>(xy, 0.0, 1.0);
            }"
            .into(),
        ),
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("fill"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: None,
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: SHADOW_DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    let layer = texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2),
        base_array_layer: LAMP_LAYER,
        array_layer_count: Some(1),
        ..Default::default()
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &layer,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.0),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        ..Default::default()
    });
    let (x, side) = lamp_square(rank, size);
    pass.set_viewport(x as f32, 0.0, side as f32, side as f32, depth, 1.0);
    pass.set_scissor_rect(x, 0, side, side);
    pass.set_pipeline(&pipeline);
    pass.draw(0..3, 0..1);
    drop(pass);
    queue.submit([encoder.finish()]);
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

/// A lamp's own depth map takes its light away where something nearer the lamp is in it, reading
/// the square of the rank the table names and no other
/// (`docs/ghidra/functions/ps3-hdfury-eu/spot-shadow-maps.md`, "The compare").
#[test]
fn a_spot_lights_map_shadows_what_is_behind_its_texels() {
    use oag_mesh::mesh::{pack_quake, spot_bound};
    use oag_mesh_render::mesh_render::spot_table::{self, SpotEntry};
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let mut listed = model();
    for v in &mut listed.vertices {
        v.quake = pack_quake(false, spot_bound([None, Some(9)]));
    }
    // Every point is 20 units down the lamp's axis: of its 1 to 40, a depth of 0.974.
    let entry = SpotEntry {
        position: [0.0, 0.0, 100.0],
        outer: 40.0,
        inverse_range: 1.0 / 15.0,
        colour: COLOUR,
        specular_scale: 0.0,
        proj: [[0.0; 4], [0.0; 4], [0.0; 4], [10.0, 10.0, 0.0, 20.0]],
    };
    let table = |ranked: &[u8]| {
        let mut words = spot_table::words(&[entry; 10], &[255; spot_table::COOKIE_SIZE.pow(2)]);
        let at = spot_table::MAPS_OFFSET as usize / 4;
        words[at..at + 4].copy_from_slice(&spot_table::pack_maps(ranked));
        words
    };
    let red = |words: &[u32], depth: &wgpu::TextureView| {
        let maps = mesh_render::ShadowMaps {
            spot_table: Some(words),
            depth: Some(depth),
            ..mesh_render::ShadowMaps::NONE
        };
        draw_with(&device, &queue, &listed, black_rig(), maps)[0]
    };
    // Light 9, listed second, behind as many other lamps' ranks as each case needs.
    let nearer = lamp_maps(&device, &queue, 256, 0, 0.96);
    assert!(red(&table(&[]), &nearer) > 0, "a lamp with no map is lit");
    for rank in [0, 3, 6] {
        let mut ranked: Vec<u8> = (0..rank as u8).collect();
        ranked.push(9);
        let nearer = lamp_maps(&device, &queue, 256, rank, 0.96);
        assert_eq!(red(&table(&ranked), &nearer), 0, "rank {rank}: shadowed");
        let farther = lamp_maps(&device, &queue, 256, rank, 0.98);
        assert!(red(&table(&ranked), &farther) > 0, "rank {rank}: in front");
        let other = (rank + 1) % spot_table::LAMP_MAPS;
        let elsewhere = lamp_maps(&device, &queue, 256, other, 0.96);
        assert!(
            red(&table(&ranked), &elsewhere) > 0,
            "rank {rank}: its own square"
        );
    }
}

/// A craft's hull takes the two lights its table's header names, multiplied by its vertex colour
/// as its sun is, with the highlight at its material's own exponent; the track ignores that word
/// and keeps the exponent its programs hold (`docs/rendering/hd-spot-lights.md`, "The craft's
/// hull").
#[test]
fn a_hull_takes_the_spot_lights_its_draw_names() {
    use mesh_render::ShadowReceiver::{Both, Mapped};
    use oag_mesh::mesh::{factor_sun_mask, pack_quake, spot_bound};
    use oag_mesh_render::mesh_render::spot_table::{self, SpotEntry};
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    // Sixty degrees off the normal, so the half vector is thirty off it.
    let entry = SpotEntry {
        position: [173.2, 0.0, 100.5],
        outer: 400.0,
        inverse_range: 1.0,
        colour: [0.8; 3],
        specular_scale: 1.0,
        proj: [[0.0; 4], [0.0; 4], [0.0; 4], [0.5, 0.5, 0.0, 1.0]],
    };
    let mut words = spot_table::words(&[entry], &[255; spot_table::COOKIE_SIZE.pow(2)]);
    words[spot_table::HULL_OFFSET as usize / 4] = 1;
    let red = |exponent: f32, colour: f32, listed: bool, receiver| {
        let mut surface = model();
        for v in &mut surface.vertices {
            v.specular_exponent = exponent;
            v.colour = [colour, colour, colour, 1.0];
            v.sun_mask = factor_sun_mask(1.0);
            v.quake = pack_quake(false, listed.then_some(()).and(spot_bound([Some(0), None])));
        }
        let maps = mesh_render::ShadowMaps {
            spot_table: Some(&words[..]),
            ..mesh_render::ShadowMaps::NONE
        };
        draw_as((&device, &queue), &surface, black_rig(), maps, receiver)[0]
    };
    let [sharp, wide] = [160.0, 4.0].map(|exponent| red(exponent, 1.0, false, Mapped));
    assert!(sharp > 0, "the hull is lit");
    assert!(
        wide > sharp + 20,
        "the material's exponent: {wide}, {sharp}"
    );
    let tinted = red(4.0, 0.5, false, Mapped);
    assert!(
        tinted < wide,
        "the vertex colour is a factor: {tinted}, {wide}"
    );
    assert_eq!(red(4.0, 1.0, false, Both), 0, "the track lists its own");
    assert_eq!(red(4.0, 1.0, true, Both), red(160.0, 1.0, true, Both));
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
fn draw(device: &wgpu::Device, queue: &wgpu::Queue, model: &Model, scene: Scene) -> [u8; 4] {
    draw_selected(device, queue, model, scene, None)
}

/// [`draw`], with `select` bound as the per-draw light mask table.
fn draw_selected(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    model: &Model,
    scene: Scene,
    select: Option<&wgpu::Buffer>,
) -> [u8; 4] {
    let maps = mesh_render::ShadowMaps {
        light_select: select,
        ..mesh_render::ShadowMaps::NONE
    };
    draw_with(device, queue, model, scene, maps)
}

/// [`draw`], with the scene group's buffers as given.
fn draw_with(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    model: &Model,
    scene: Scene,
    shadow_maps: mesh_render::ShadowMaps<'_>,
) -> [u8; 4] {
    let never = mesh_render::ShadowReceiver::Never;
    draw_as((device, queue), model, scene, shadow_maps, never)
}

/// [`draw_with`], as a surface that receives what `receives_shadow` says: `Both` is the track.
fn draw_as(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    model: &Model,
    scene: Scene,
    shadow_maps: mesh_render::ShadowMaps<'_>,
    receives_shadow: mesh_render::ShadowReceiver,
) -> [u8; 4] {
    let built = mesh_render::build(
        device,
        queue,
        model,
        mesh_render::BuildOptions {
            anisotropy: Anisotropy::Off,
            receives_shadow,
            shadow_maps,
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
        pass.set_pipeline(&built.pipeline);
        pass.set_bind_group(0, &bind_group, &[0]);
        // Slot 1: the model's own textures. Slot 0 is `build`'s white 1x1.
        pass.set_bind_group(1, &built.texture_binds[1], &[]);
        pass.set_bind_group(2, &built.fog_bind, &[0]);
        pass.set_bind_group(3, &built.anim_bind, &[]);
        pass.set_vertex_buffer(0, built.geometry.sole().slice(..));
        pass.set_index_buffer(built.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..3, 0, 0..1);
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
    // Dead centre of the triangle.
    let at = (((SIZE / 2) * SIZE + SIZE / 2) * 4) as usize;
    [mapped[at], mapped[at + 1], mapped[at + 2], mapped[at + 3]]
}
