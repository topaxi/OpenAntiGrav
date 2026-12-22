//! Draws one triangle on `Program::VitaShipPaint` (2048's hull families) with a mid-grey texel and
//! asserts `shade.wesl` lights the target's decoded texel, not the raw one: the race's hull programs
//! square the texel (`docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md`, "The race draws the
//! patch's programs"), which is 2048's decode. On this gamma target a raw texel reads 0.73 of white
//! (`0.5^(1 / 2.2)`), a decoded one about 0.5.
//!
//! The same triangle with the hull's probe row bound (`env_layer` 1, 2048's `(K, reflect, 2, 0)` texel)
//! asserts the specular lobe of the race's `#20` program: its exponent is the circuit's
//! `Ship specular power` read from the row (`ShipSpecularScale2048`), not a literal; it is scaled by
//! the baked `VertexColour1` and by the `occlusionMap` texel (`docs/ghidra/functions/vita-2048-eu-v104/ship-shadows.md`,
//! "Wired"). Dropping the row read, the colour factor or the map turns a case red.
//!
//! Skips when there is no adapter. Runs in `just test`.

use std::sync::Arc;

use oag_mesh::mesh::material::{Material, Surface};
use oag_mesh::mesh::{Bounds, DrawCall, GpuVertex, Model, ModelTexture, Texels, slots};
use oag_mesh_render::mesh_render::{
    self, Anisotropy, SH_PROBE_BYTES, SH_PROBE_ROW, Scene, ShadowMaps, ShadowReceiver,
    UNIFORMS_SIZE,
};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIZE: u32 = 64;
const ENTRY: u32 = 1 << slots::MATERIAL_SHIFT;

/// A device, or `None` (said) where the machine has no adapter.
fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return None;
    };
    Some(
        pollster::block_on(
            adapter.request_device(&mesh_render::device_descriptor("2048 hull", &adapter)),
        )
        .expect("requesting the device"),
    )
}

fn vertex(position: [f32; 3], colour: f32, sun_mask: f32) -> GpuVertex {
    GpuVertex {
        quake: 0.0,
        position,
        normal: [0.0, 0.0, 1.0],
        colour: [colour, colour, colour, 1.0],
        texcoord: [0.5, 0.5],
        lightmap_texcoord: [0.5, 0.5],
        lit: 1.0,
        anim: 0,
        xform: 0,
        sun_mask,
        slots: slots::DEFAULT | ENTRY | slots::NO_AMBIENT,
        specular_exponent: oag_mesh::mesh::DEFAULT_SPECULAR_EXPONENT,
        glow: 0.0,
        texcoord2: [0.0, 0.0],
        tangent: 0,
        depth_bias: 0.0,
    }
}

fn model(grey: u8) -> Model {
    hull(grey, 1.0, 1.0)
}

/// The hull triangle with `VertexColour1` at `colour` (carried as the factor marker when `sun_mask`
/// is `factor_sun_mask`'s).
fn hull(grey: u8, colour: f32, sun_mask: f32) -> Model {
    let vertices = vec![
        vertex([-0.9, -0.9, 0.5], colour, sun_mask),
        vertex([0.9, -0.9, 0.5], colour, sun_mask),
        vertex([0.0, 0.9, 0.5], colour, sun_mask),
    ];
    Model {
        stray_looks: Vec::new(),
        looks: Vec::new(),
        airbrakes: [None, None],
        node_vertex_ranges: Vec::new(),
        pad_bars: Vec::new(),
        lod_groups: Default::default(),
        sun_occlusion_chunks: Vec::new(),
        skin_binds: Vec::new(),
        label: "2048 hull".into(),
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
        textures: vec![Some(Arc::new(ModelTexture {
            label: "grey".into(),
            width: 1,
            height: 1,
            texels: Texels::Rgba8(vec![grey, grey, grey, 255]),
            mip_count: None,
            lod_code: 0.0,
        }))],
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
        sky_reflection: None,
        alpha_test_ref: None,
        centre: [0.0, 0.0, 0.5],
        radius: 2.0,
        mesh_count: 1,
        anim_tracks: Vec::new(),
        anim_nodes: Vec::new(),
        materials: vec![Material::of(Surface::VitaShipPaint {
            shiny: true,
            exponent: 0.0,
            rim: 0.0,
        })],
        vertices,
    }
}

#[test]
fn the_hull_texel_is_decoded_before_the_light() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let at = |grey: u8| {
        let mut scene = Scene::off();
        scene.light.enabled = 1.0;
        scene.light.direction = [0.0, 0.0, 1.0];
        scene.light.sun = [0.8, 0.8, 0.8];
        scene.fog.camera = [0.0, 0.0, 100.5];
        draw(&device, &queue, &model(grey), scene, &Setup::BARE)
    };
    let full = at(255);
    let half = at(128);
    assert!(full[0] > 100, "a lit white hull is bright: {full:?}");
    let ratio = f32::from(half[0]) / f32::from(full[0]);
    assert!(
        ratio < 0.6,
        "a mid-grey texel lights at its decoded value, not its raw 0.5: {half:?} against {full:?}, ratio {ratio}"
    );
}

/// 2048's probe row 0: no cube light, no reflection, `power` as `Ship specular power`,
/// `brightness` as `Ship specular brightness`, and the `(diffuse, reflect, 2, 0)` texel that
/// marks the row as 2048's (`oag_raceplay::sh_probes`).
fn probe_row(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    power: f32,
    brightness: f32,
) -> wgpu::Buffer {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("2048 probe row"),
        size: SH_PROBE_BYTES,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut row = [0.0f32; SH_PROBE_ROW * 4];
    row[6 * 4..6 * 4 + 4].copy_from_slice(&[brightness, power, 0.0, 0.0]);
    row[(SH_PROBE_ROW - 1) * 4..].copy_from_slice(&[1.0, 0.0, 2.0, 0.0]);
    queue.write_buffer(&buffer, 0, bytemuck::cast_slice(&row));
    buffer
}

/// [`probe_row`] with the row's last word at 1: a race that draws no sun-occlusion tile.
fn probe_row_without_maps(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::Buffer {
    let buffer = probe_row(device, queue, 8.0, 1.0);
    let at = (SH_PROBE_ROW * 16 - 4) as u64;
    queue.write_buffer(&buffer, at, bytemuck::cast_slice(&[1.0f32]));
    buffer
}

/// The pixel of `model` under a white sun and its lobe, a full occlusion tile bound, on `table`.
fn under_the_sun(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    model: &Model,
    table: &wgpu::Buffer,
    sun: f32,
) -> [u8; 4] {
    let (occlusion, self_shadow) = occlusion_maps(device, queue, 255);
    let mut scene = Scene::off();
    scene.light.enabled = 1.0;
    scene.light.direction = [0.0, 0.0, 1.0];
    scene.light.sun = [sun; 3];
    scene.light.sun_specular = [sun, sun, sun, 0.0];
    scene.light.specular_scale = 1.0;
    scene.fog.camera = [0.0, 0.0, 100.5];
    let setup = Setup {
        maps: ShadowMaps {
            sh_probes: Some(table),
            occlusion: Some(&occlusion),
            self_shadow: Some(&self_shadow),
            ..ShadowMaps::NONE
        },
        receiver: ShadowReceiver::Mapped,
        sun_occlusion_layer: 1.0,
        env_layer: 1.0,
    };
    draw(device, queue, model, scene, &setup)
}

/// A 2048 Zone race draws no sun-occlusion tile, so its hull takes neither the sun nor its lobe
/// (`docs/ghidra/functions/vita-2048-eu-v104/zone-hull.md`, "The two maps").
#[test]
fn a_hull_whose_race_draws_no_occlusion_tile_takes_no_sun() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let hull = model(255);
    let lit = under_the_sun(
        &device,
        &queue,
        &hull,
        &probe_row(&device, &queue, 8.0, 1.0),
        1.0,
    );
    assert!(lit[0] > 200, "the sun lights the hull: {lit:?}");
    let zone = under_the_sun(
        &device,
        &queue,
        &hull,
        &probe_row_without_maps(&device, &queue),
        1.0,
    );
    assert_eq!(zone[..3], [0; 3], "no tile, no sun: {zone:?}");
}

/// The Zone hull's paint adds its rim to every channel, whatever the picture's colour
/// (`docs/ghidra/functions/vita-2048-eu-v104/zone-hull.md`, "The paint").
#[test]
fn a_paint_with_a_fresnel_base_adds_an_untinted_rim() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let rimmed = |rim: f32| {
        let mut model = model(0);
        model.materials[0] = Material::of(Surface::VitaShipPaint {
            shiny: true,
            exponent: 100.0,
            rim,
        });
        let table = probe_row_without_maps(&device, &queue);
        under_the_sun(&device, &queue, &model, &table, 0.0)
    };
    assert_eq!(rimmed(0.0)[..3], [0; 3], "a black unlit picture is black");
    let rim = rimmed(0.1234);
    // Head on, the rim is the base alone; the gamma target stores its 2.2 encode.
    let want = 0.1234f32.powf(1.0 / 2.2) * 255.0;
    for c in 0..3 {
        assert!(
            (f32::from(rim[c]) - want).abs() < 3.0,
            "channel {c} is the base: {rim:?}, want {want}"
        );
    }
}

/// A one-layer sun-occlusion array holding `value`, and a self-shadow array cleared to the far plane
/// (2048's hull reads the road mask alone).
fn occlusion_maps(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    value: u8,
) -> (wgpu::TextureView, wgpu::TextureView) {
    let array = wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    };
    let occlusion = oag_gpu::texture::upload_2d(
        device,
        queue,
        "occlusion",
        mesh_render::OCCLUSION_FORMAT,
        (1, 1),
        &[value],
    )
    .create_view(&array);
    let depth = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("self shadow far"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: mesh_render::SELF_SHADOW_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("clear far"),
        color_attachments: &[],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &depth.create_view(&Default::default()),
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.0),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    }));
    queue.submit(Some(encoder.finish()));
    (occlusion, depth.create_view(&array))
}

/// The red a hull draws from the sun's specular lobe alone: no sun diffuse, no cube, no reflection.
/// The sun sits 11.5 degrees off the mirror direction (`cos = 0.98`), where `0.98^200` and
/// `0.98^60` are 0.018 and 0.30.
fn lobe(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    model: &Model,
    power: f32,
    occlusion: u8,
) -> u8 {
    lobe_at_brightness(device, queue, model, power, 1.0, occlusion)
}

fn lobe_at_brightness(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    model: &Model,
    power: f32,
    brightness: f32,
    occlusion: u8,
) -> u8 {
    let table = probe_row(device, queue, power, brightness);
    let (occlusion_view, self_shadow) = occlusion_maps(device, queue, occlusion);
    let mut scene = Scene::off();
    scene.light.enabled = 1.0;
    scene.light.direction = [(1.0f32 - 0.98 * 0.98).sqrt(), 0.0, 0.98];
    scene.light.sun = [0.0; 3];
    scene.light.sun_specular = [1.0, 1.0, 1.0, 0.0];
    scene.light.specular_scale = 1.0;
    scene.fog.camera = [0.0, 0.0, 100.5];
    let setup = Setup {
        maps: ShadowMaps {
            sh_probes: Some(&table),
            occlusion: Some(&occlusion_view),
            self_shadow: Some(&self_shadow),
            ..ShadowMaps::NONE
        },
        receiver: ShadowReceiver::Mapped,
        sun_occlusion_layer: 1.0,
        env_layer: 1.0,
    };
    draw(device, queue, model, scene, &setup)[0]
}

#[test]
fn the_hull_specular_takes_the_circuits_power_the_vertex_colour_and_the_occlusion_map() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let factor = oag_mesh::mesh::factor_sun_mask(1.0);
    let bright = hull(255, 1.0, factor);
    let at =
        |model: &Model, power: f32, occlusion: u8| lobe(&device, &queue, model, power, occlusion);

    let (broad, chosen, narrow) = (
        at(&bright, 8.0, 255),
        at(&bright, 60.0, 255),
        at(&bright, 200.0, 255),
    );
    assert!(
        broad > chosen && chosen > narrow,
        "the lobe narrows with the row's `Ship specular power`: {broad} at 8, {chosen} at 60, {narrow} at 200"
    );
    assert!(
        i32::from(chosen) - i32::from(narrow) >= 8,
        "a power of 200 and the old literal 60 draw differently: {chosen} against {narrow}"
    );

    let dim = at(&hull(255, 0.5, factor), 60.0, 255);
    assert!(
        dim < chosen && f32::from(dim) < 0.8 * f32::from(chosen),
        "the lobe is scaled by the baked VertexColour1: {dim} at 0.5 against {chosen} at 1"
    );

    let occluded = at(&bright, 8.0, 0);
    assert_eq!(
        occluded, 0,
        "an occlusion texel of 0 takes the whole lobe: {occluded}"
    );
    let half = at(&bright, 8.0, 128);
    assert!(
        half > 0 && half < broad,
        "the lobe is scaled by the occlusion texel: {half} at 128 against {broad} at 255"
    );
}

/// `bright` as a tech or plastic hull: no reflection, `exponent` as the material's own `SpecScale`.
fn matte(exponent: f32) -> Model {
    let mut model = hull(255, 1.0, oag_mesh::mesh::factor_sun_mask(1.0));
    model.materials[0] = Material::of(Surface::VitaShipPaint {
        shiny: false,
        exponent,
        rim: 0.0,
    });
    model
}

#[test]
fn a_matte_hull_takes_the_lobe_with_its_own_exponent_not_the_circuits() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let at = |model: &Model, power: f32| lobe(&device, &queue, model, power, 255);

    let own = at(&matte(8.0), 200.0);
    assert!(
        own > 20,
        "tech and plastic draw the sun's lobe at the exponent they author, though the circuit's is 200: {own}"
    );
    let shiny_at_eight = at(&hull(255, 1.0, oag_mesh::mesh::factor_sun_mask(1.0)), 8.0);
    assert_eq!(
        own, shiny_at_eight,
        "a matte exponent of 8 draws the lobe the paint draws at a circuit power of 8"
    );
    let broad = at(&matte(5.0), 200.0);
    let narrow = at(&matte(40.0), 200.0);
    assert!(
        broad > narrow,
        "the lobe narrows with the material's exponent, not the row's: {broad} at 5, {narrow} at 40"
    );
    assert_eq!(
        at(&matte(0.0), 8.0),
        0,
        "a matte material that authors no exponent draws no lobe"
    );
}

/// The HD-lineage paint reflects like the circuit's paint and takes its lobe at the exponent it
/// authors; `diffuse_vcol` authors none and draws no lobe whatever the circuit says
/// (`hull-colour.md`, "The HD-lineage hull").
#[test]
fn an_hd_lineage_paint_takes_its_own_exponent_and_its_gloss_from_the_alpha() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let paint = |exponent: f32, alpha: u8| {
        let mut model = hull(255, 1.0, oag_mesh::mesh::factor_sun_mask(1.0));
        model.materials[0] = Material::of(Surface::VitaShipPaint {
            shiny: true,
            exponent,
            rim: 0.0,
        });
        let picture = Arc::get_mut(model.textures[0].as_mut().unwrap()).unwrap();
        picture.texels = Texels::Rgba8(vec![255, 255, 255, alpha]);
        model
    };
    let at = |model: &Model, power: f32| lobe(&device, &queue, model, power, 255);
    let own = at(&paint(8.0, 255), 200.0);
    assert_eq!(
        own,
        at(&paint(0.0, 255), 8.0),
        "the material's 8 under a circuit power of 200 is the circuit's 8"
    );
    assert!(own > at(&paint(0.0, 255), 200.0) + 8);
    let dim = at(&paint(8.0, 64), 200.0);
    assert!(
        dim > 0 && dim < own,
        "the gloss scales the lobe: {dim}, {own}"
    );
    assert_eq!(at(&paint(8.0, 0), 200.0), 0, "no gloss, no lobe");
}

/// What a draw binds beyond the pipeline's own defaults.
struct Setup<'a> {
    maps: ShadowMaps<'a>,
    receiver: ShadowReceiver,
    /// The uniform's sun-occlusion layer plus one, `0.0` for none.
    sun_occlusion_layer: f32,
    /// The uniform's probe row plus one, `0.0` for none.
    env_layer: f32,
}

impl Setup<'_> {
    const BARE: Self = Self {
        maps: ShadowMaps::NONE,
        receiver: ShadowReceiver::Never,
        sun_occlusion_layer: 0.0,
        env_layer: 0.0,
    };
}

/// Identity camera and model, so clip space is model space.
fn uniforms(setup: &Setup<'_>) -> Vec<u8> {
    let identity: [[f32; 4]; 4] = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let mut bytes = Vec::new();
    bytes.extend_from_slice(bytemuck::cast_slice(&identity)); // view_projection
    bytes.extend_from_slice(bytemuck::cast_slice(&identity)); // model
    // The sun-occlusion layer, the clock, the colour and the hull scale, then the environment-probe layer and its padding.
    bytes.extend_from_slice(bytemuck::cast_slice(&[
        setup.sun_occlusion_layer,
        0.0,
        0.0,
        0.0,
        setup.env_layer,
        0.0,
        0.0,
        0.0,
    ]));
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
    setup: &Setup<'_>,
) -> [u8; 4] {
    let built = mesh_render::build(
        device,
        queue,
        model,
        mesh_render::BuildOptions {
            anisotropy: Anisotropy::Off,
            shadow_maps: setup.maps,
            receives_shadow: setup.receiver,
            prepass: true,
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
    queue.write_buffer(&uniform_buffer, 0, &uniforms(setup));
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

#[test]
fn the_hull_lobe_is_scaled_by_the_circuits_ship_specular_brightness() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    for (label, model) in [
        (
            "paint",
            hull(255, 1.0, oag_mesh::mesh::factor_sun_mask(1.0)),
        ),
        ("matte", matte(60.0)),
    ] {
        let at =
            |brightness: f32| lobe_at_brightness(&device, &queue, &model, 60.0, brightness, 255);
        let (one, three) = (at(1.0), at(3.0));
        assert!(
            one > 20 && three >= one + 40,
            "{label}: the sun lobe takes `Ship specular brightness`: {one} at 1, {three} at 3"
        );
    }
}
