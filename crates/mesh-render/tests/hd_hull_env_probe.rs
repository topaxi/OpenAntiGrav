//! Draws one hull triangle through the mesh pipeline with the environment-probe array bound
//! and asserts what the probe does to the picture: Wipeout HD's hull is lit from
//! `4 * probe[n]` where it names a craft, and adds `4 * probe(reflect(-V, N)) * alpha *
//! reflectivity` where its material is tagged.
//!
//! Dropping any of the wiring turns a case red: the array not bound, the layer index not
//! `2 * craft`, the uniform field not read, the reflection's glow-table tag ignored.
//! Skips when there is no adapter, like `hd_emissive_lit_path.rs`. Needs no game content.

use std::sync::Arc;

use oag_mesh::mesh::material::{Material, Reflection, Surface};
use oag_mesh::mesh::{Bounds, DrawCall, GpuVertex, Model, ModelTexture, Texels, slots};
use oag_mesh_render::mesh_render::{
    self, Anisotropy, ENV_PROBE_FORMAT, ENV_PROBE_LAYERS, ENV_PROBE_SIZE, Light, SH_PROBE_BYTES,
    SH_PROBE_ROW, Scene, ShadowMaps, UNIFORMS_SIZE,
};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIZE: u32 = 64;

fn vertex(position: [f32; 3], slots: u32, normal: [f32; 3]) -> GpuVertex {
    GpuVertex {
        quake: 0.0,
        position,
        normal,
        colour: [1.0, 1.0, 1.0, 1.0],
        texcoord: [0.0, 0.0],
        lightmap_texcoord: [0.0, 0.0],
        lit: 1.0,
        anim: 0,
        xform: 0,
        sun_mask: 1.0,
        slots,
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
fn model(slots: u32, materials: Vec<Material>, normal: [f32; 3]) -> Model {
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
        label: "hd hull environment probe triangle".into(),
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
        materials,
        vertices: vec![
            vertex([-0.9, -0.9, 0.5], slots, normal),
            vertex([0.9, -0.9, 0.5], slots, normal),
            vertex([0.0, 0.9, 0.5], slots, normal),
        ],
    }
}

/// An authored rig with no sun and a dim constant ambient: what a hull draws without a
/// probe is that ambient alone.
fn rig() -> Scene {
    let mut scene = Scene::off();
    scene.light = Light::authored([0.0, 0.0, 1.0], [0.0; 3], [0.1; 3], [1.0; 3], [1.0; 3], 0.0);
    scene.fog.camera = [0.0, 0.0, 100.5];
    scene
}

/// The array with `fill(layer)` written into every layer.
fn array(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    fill: impl Fn(u32, u32, u32) -> [u8; 4],
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("environment probes"),
        size: wgpu::Extent3d {
            width: ENV_PROBE_SIZE.0,
            height: ENV_PROBE_SIZE.1,
            depth_or_array_layers: ENV_PROBE_LAYERS,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: ENV_PROBE_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for layer in 0..ENV_PROBE_LAYERS {
        let texels: Vec<u8> = (0..ENV_PROBE_SIZE.0 * ENV_PROBE_SIZE.1)
            .flat_map(|at| fill(layer, at % ENV_PROBE_SIZE.0, at / ENV_PROBE_SIZE.0))
            .collect();
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: layer,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &texels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(ENV_PROBE_SIZE.0 * 4),
                rows_per_image: Some(ENV_PROBE_SIZE.1),
            },
            wgpu::Extent3d {
                width: ENV_PROBE_SIZE.0,
                height: ENV_PROBE_SIZE.1,
                depth_or_array_layers: 1,
            },
        );
    }
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

pub(crate) fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return None;
    };
    Some(
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device"),
    )
}

/// What the probe arrays hold. Craft 0's irradiance (layer 0) lives in the top-left 64x32
/// corner, as the engine writes it: a dim blue-grey over its top half, a dim brown over its
/// bottom half, and a loud red everywhere outside the corner, which a hull must never see. Its
/// reflection (layer 1) is a dim red throughout. Craft 1's two layers are black. The bytes are
/// stored sRGB-encoded, as the original's sampler word (gamma nibble 7) decodes them.
fn fill(layer: u32, x: u32, y: u32) -> [u8; 4] {
    match layer {
        0 if x >= 64 || y >= 32 => [200, 0, 0, 255],
        0 if y < 16 => [64, 84, 104, 255],
        0 => [104, 84, 64, 255],
        1 => [128, 0, 0, 255],
        _ => [0, 0, 0, 255],
    }
}

fn reflective() -> Vec<Material> {
    vec![probed(0.0)]
}

/// A hull reflecting the craft's probe at 0.5, with Fresnel base `base`.
fn probed(base: f32) -> Material {
    Material::of(Surface::Lit).reflecting(Reflection::HullProbe {
        reflectivity: 0.5,
        fresnel_base: base,
    })
}

const UP: [f32; 3] = [0.0, 1.0, 0.0];
const DOWN: [f32; 3] = [0.0, -1.0, 0.0];

#[test]
fn a_hull_is_lit_from_its_crafts_probe_and_reflects_where_tagged() {
    let Some((device, queue)) = gpu() else { return };
    let plain = |normal| model(slots::DEFAULT, Vec::new(), normal);
    let tagged = model(
        slots::DEFAULT | (1 << slots::MATERIAL_SHIFT),
        reflective(),
        UP,
    );
    let view = array(&device, &queue, fill);
    let maps = ShadowMaps {
        env_probes: Some(&view),
        ..ShadowMaps::NONE
    };

    // No craft named: the constant ambient, 0.1 of every channel, and nothing of the probe.
    let constant = draw(&device, &queue, &plain(UP), rig(), maps, 0.0);
    assert!(
        constant[0] > 0 && constant[0] == constant[1],
        "{constant:?}"
    );

    // Craft 0, facing up: the paraboloid's top row, `4 * srgb(64, 84, 104)` of the blue-grey
    // half, so the hull takes its hue and is brighter than the ambient it replaces. A shader
    // that addressed the corner without halving its coordinate would read the loud red.
    let lit = draw(&device, &queue, &plain(UP), rig(), maps, 1.0);
    assert!(
        lit[2] > lit[1] && lit[1] > lit[0],
        "the probe's hue: {lit:?}"
    );
    assert!(lit[1] > constant[1], "{lit:?} against {constant:?}");

    // Facing down: the bottom row, the brown half. The normal's `y` is the vertical of the
    // map, so this is the `v = 0.5 - 0.5 n.y` law, and a flipped one swaps the two.
    let down = draw(&device, &queue, &plain(DOWN), rig(), maps, 1.0);
    assert!(
        down[0] > down[1] && down[1] > down[2],
        "the lower half's hue: {down:?}"
    );

    // Craft 1 owns layers 2 and 3, which are black: a hull that read craft 0's layer instead
    // would not go dark.
    let other = draw(&device, &queue, &plain(UP), rig(), maps, 2.0);
    assert_eq!((other[0], other[1], other[2]), (0, 0, 0), "{other:?}");

    // A tagged material adds the craft's reflection layer, red, weighted by the texel's alpha
    // and its reflectivity: red rises and the other channels stay where they were.
    let shiny = draw(&device, &queue, &tagged, rig(), maps, 1.0);
    assert!(shiny[0] > lit[0] + 40, "{shiny:?} against {lit:?}");
    assert_eq!(
        (shiny[1], shiny[2]),
        (lit[1], lit[2]),
        "only red is reflected"
    );

    // Tagged, but no craft named: no reflection either.
    let off = draw(&device, &queue, &tagged, rig(), maps, 0.0);
    assert_eq!(off, constant);
}

/// The spherical-harmonic table with `rows[craft]` written as `(coefficients, K, Ks)`: nine rgb
/// coefficients, then the `(K, Ks, 1, 0)` texel, a `vec4` each.
fn sh_table(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    rows: &[(usize, [[f32; 3]; 9], f32, f32)],
) -> wgpu::Buffer {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("spherical-harmonic probes"),
        size: SH_PROBE_BYTES,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    for (craft, sh, k, ks) in rows {
        let mut row = [0.0f32; SH_PROBE_ROW * 4];
        for (texel, rgb) in row.as_chunks_mut::<4>().0.iter_mut().zip(sh) {
            texel[..3].copy_from_slice(rgb);
        }
        row[(SH_PROBE_ROW - 1) * 4..].copy_from_slice(&[*k, *ks, 1.0, 0.0]);
        queue.write_buffer(
            &buffer,
            (craft * SH_PROBE_ROW * 16) as u64,
            bytemuck::cast_slice(&row),
        );
    }
    buffer
}

/// Omega's hull ambient is `(Ks + (K - Ks) * shadow) * max(0.01, SH9(n))` from the craft's row:
/// the hull takes its row (not the rig's constant ambient, and not the HD probe array), `K`
/// scales it linearly, the basis puts coefficient 2 on the normal's `y`, and a craft with no
/// flagged row keeps what it had. Dropping the binding, the row index, `K` or the basis turns a
/// case red.
#[test]
fn an_omega_hull_is_lit_from_its_crafts_spherical_harmonic_row() {
    let Some((device, queue)) = gpu() else { return };
    let plain = |normal| model(slots::DEFAULT, Vec::new(), normal);
    let mut flat = [[0.0f32; 3]; 9];
    flat[0] = [1.0, 0.8, 0.6];
    let at = |k: f32| sh_table(&device, &queue, &[(0, flat, k, k)]);
    let tint = (1.0, [1.0, 0.0]);
    let light = |table: &wgpu::Buffer, tint| {
        let maps = ShadowMaps {
            sh_probes: Some(table),
            ..ShadowMaps::NONE
        };
        draw_tinted(&device, &queue, &plain(UP), rig(), maps, tint)
    };

    // The row, not the rig's flat 0.1: red above green above blue.
    let (low, high) = (light(&at(0.2), tint), light(&at(0.8), tint));
    assert!(
        low[0] > low[1] && low[1] > low[2] && low[2] > 0,
        "the row's hue: {low:?}"
    );
    // `K` scales the share linearly: four times the weight, four times the light (the target
    // holds sRGB-encoded bytes, so the ratio is of the decoded values).
    let linear = |byte: u8| {
        let v = f32::from(byte) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    for c in 0..3 {
        let ratio = linear(high[c]) / linear(low[c]);
        assert!(
            (ratio - 4.0).abs() < 0.3,
            "channel {c}: {low:?} -> {high:?}"
        );
    }

    // The basis: coefficient 2 is the normal's `y` (`sh[2] n.y`), so facing up adds it and
    // facing down takes it away.
    let mut tilted = flat;
    tilted[2] = [0.5, 0.5, 0.5];
    let table = sh_table(&device, &queue, &[(0, tilted, 0.2, 0.2)]);
    let maps = ShadowMaps {
        sh_probes: Some(&table),
        ..ShadowMaps::NONE
    };
    let up = draw_tinted(&device, &queue, &plain(UP), rig(), maps, tint);
    let down = draw_tinted(&device, &queue, &plain(DOWN), rig(), maps, tint);
    assert!(
        linear(up[0]) > 2.0 * linear(down[0]),
        "up {up:?}, down {down:?}"
    );

    // The floor: `max(0.01, SH)` keeps a hull whose probe sums to nothing off black.
    let zero = sh_table(&device, &queue, &[(0, [[0.0; 3]; 9], 1.0, 1.0)]);
    let dark = light(&zero, tint);
    assert!(dark[0] >= 2, "0.01 of the weight: {dark:?}");

    // Another craft's row: craft 1's row is unflagged, so its hull falls back to the rig's
    // constant ambient (no probe array bound either), as every hull without a row does.
    let other = light(&at(0.4), (2.0, [1.0, 0.0]));
    let constant = draw_tinted(
        &device,
        &queue,
        &plain(UP),
        rig(),
        ShadowMaps::NONE,
        (0.0, [1.0, 0.0]),
    );
    assert_ne!(other, high, "craft 1 did not read craft 0's row");
    assert_eq!(
        other,
        [0, 0, 0, other[3]],
        "an unflagged row with no HD array reads black, not the rig: {other:?} (rig {constant:?})"
    );
}

/// Identity camera and model, so clip space is model space.
fn uniforms(env_layer: f32, tint: [f32; 2]) -> Vec<u8> {
    let identity: [[f32; 4]; 4] = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let mut bytes = Vec::new();
    bytes.extend_from_slice(bytemuck::cast_slice(&identity)); // view_projection
    bytes.extend_from_slice(bytemuck::cast_slice(&identity)); // model
    bytes.extend_from_slice(&[0u8; 16]); // sun-occlusion layer, clock, colour, hull scale
    bytes.extend_from_slice(bytemuck::cast_slice(&[env_layer, tint[0], tint[1], 0.0]));
    bytes.extend_from_slice(&[0u8; 32]); // hull point lights
    bytes.extend_from_slice(bytemuck::cast_slice(&identity)); // prev_mvp
    assert_eq!(bytes.len() as u64, UNIFORMS_SIZE);
    bytes
}

/// [`draw_tinted`] with the engine's probe tint outside Zone mode, `(4, 4, 4, 0)`.
fn draw(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    model: &Model,
    scene: Scene,
    maps: ShadowMaps<'_>,
    env_layer: f32,
) -> [u8; 4] {
    draw_tinted(device, queue, model, scene, maps, (env_layer, [4.0, 0.0]))
}

/// Draws the model once into a `SIZE`x`SIZE` target and reads the centre back.
fn draw_tinted(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    model: &Model,
    scene: Scene,
    maps: ShadowMaps<'_>,
    (env_layer, tint): (f32, [f32; 2]),
) -> [u8; 4] {
    let built = mesh_render::build(
        device,
        queue,
        model,
        mesh_render::BuildOptions {
            anisotropy: Anisotropy::Off,
            shadow_maps: maps,
            receives_shadow: mesh_render::ShadowReceiver::Never,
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
    queue.write_buffer(&uniform_buffer, 0, &uniforms(env_layer, tint));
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

/// A Zone race writes the probe tint `(0.698, 0.698, 0.698, 1)`: the probe's light is its
/// own luma, grey, at a fifth of the strength `(4, 4, 4, 0)` gives it (read live on RPCS3).
#[test]
fn a_zone_race_tints_the_probe_grey_and_dim() {
    let Some((device, queue)) = gpu() else { return };
    let plain = model(slots::DEFAULT, Vec::new(), UP);
    let view = array(&device, &queue, fill);
    let maps = ShadowMaps {
        env_probes: Some(&view),
        ..ShadowMaps::NONE
    };
    let engine = draw(&device, &queue, &plain, rig(), maps, 1.0);
    let zone = draw_tinted(
        &device,
        &queue,
        &plain,
        rig(),
        maps,
        (1.0, [178.0 / 255.0, 1.0]),
    );
    assert!(
        engine[2] > engine[1] && engine[1] > engine[0],
        "coloured: {engine:?}"
    );
    assert_eq!((zone[0], zone[1]), (zone[1], zone[2]), "grey: {zone:?}");
    assert!(
        zone[1] > 0 && zone[1] < engine[2] / 2,
        "{zone:?} against {engine:?}"
    );
}

/// The probe maps are decoded as sRGB on fetch: the original's units 4 and 5 carry the gamma
/// nibble `7` (`0x60730303`, read off the live draw), so a stored byte of 128 is the linear
/// light `0.2159`, and the engine's tint of 4 makes it `0.8636`, which encodes to byte 238. Read
/// raw it would be `4 * 0.502`, saturated at 255 - the pale, washed hull this replaced.
#[test]
fn the_probe_maps_are_decoded_as_srgb() {
    let Some((device, queue)) = gpu() else { return };
    let plain = model(slots::DEFAULT, Vec::new(), UP);
    let view = array(&device, &queue, |layer, x, y| match layer {
        0 if x < 64 && y < 32 => [128, 128, 128, 255],
        _ => [0, 0, 0, 255],
    });
    let maps = ShadowMaps {
        env_probes: Some(&view),
        ..ShadowMaps::NONE
    };
    let lit = draw(&device, &queue, &plain, rig(), maps, 1.0);
    for channel in &lit[..3] {
        assert!((236..=240).contains(channel), "{lit:?}");
    }
}

/// A hull material tagged with a `fresnelBase` adds `base + (1 - base) * (1 - N.V)^5` to every
/// channel alike, whatever the probe holds: `zoneship01`'s `IBL` program
/// (`docs/ghidra/functions/ps3-hdfury-eu/zone-hull-light.md`, "The rim term"). Craft 1's probe
/// layers are black, so the picture is the rim alone and its bytes are `(k * rim)^(1 / 2.2)`:
/// a ratio of two draws raised to 2.2 is the ratio of their rims. Dropping the base, the
/// grazing term or its fifth power turns a case red.
#[test]
fn a_fresnel_base_adds_an_untinted_rim_to_the_hull() {
    let Some((device, queue)) = gpu() else { return };
    let view = array(&device, &queue, fill);
    let maps = ShadowMaps {
        env_probes: Some(&view),
        ..ShadowMaps::NONE
    };
    let rimmed = |base: f32, normal| {
        let table = vec![probed(base)];
        let hull = model(slots::DEFAULT | (1 << slots::MATERIAL_SHIFT), table, normal);
        draw(&device, &queue, &hull, rig(), maps, 2.0)
    };
    let linear = |px: [u8; 4]| (f32::from(px[0]) / 255.0).powf(2.2);
    const FACING: [f32; 3] = [0.0, 0.0, 1.0];
    // `N.V` 0.3 from the camera on `+z`: the grazing term is `0.7^5`.
    const TILTED: [f32; 3] = [0.0, 0.953_939_2, 0.3];

    // No base declared: the black probe and nothing else.
    let none = rimmed(0.0, TILTED);
    assert_eq!((none[0], none[1], none[2]), (0, 0, 0), "{none:?}");

    // Facing the camera the term is the base: grey, and linear in the base.
    let low = rimmed(0.1234, FACING);
    let high = rimmed(0.4936, FACING);
    assert!(
        low[0] > 0 && low[0] == low[1] && low[1] == low[2],
        "{low:?}"
    );
    let floors = linear(high) / linear(low);
    assert!(
        (floors - 4.0).abs() < 0.25,
        "{floors}: {high:?} over {low:?}"
    );

    // Tilted, `0.1234 + 0.8766 * 0.7^5 = 0.2707`: 2.194 times the base. A third power would
    // give 3.44, no grazing term 1.
    let tilted = rimmed(0.1234, TILTED);
    assert_eq!((tilted[0], tilted[1]), (tilted[1], tilted[2]), "{tilted:?}");
    let grazing = linear(tilted) / linear(low);
    assert!(
        (grazing - 2.194).abs() < 0.15,
        "{grazing}: {tilted:?} over {low:?}"
    );
}

/// A hull panel tagged with the iridescent overlay adds `2 * Colour * picture * ramp` to its lit
/// colour, untinted, where the ramp is the second binding read at the facing term:
/// `detonator_ship_dg_iridescent`'s `IBL` block (`docs/ghidra/functions/ps3-hdfury-eu/detonator-look.md`,
/// "The hull's paint"). The added light is linear in `Colour`, and a black ramp adds nothing.
/// Dropping the tag's read, the weight or the ramp's fetch turns a case red.
#[test]
fn a_tagged_hull_panel_adds_twice_colour_times_picture_times_its_ramp() {
    let Some((device, queue)) = gpu() else { return };
    let panel = |colour: f32, ramp: u8| {
        let table = vec![Material::of(Surface::HullOverlay { colour })];
        let mut hull = model(
            slots::DEFAULT | (1 << slots::MATERIAL_SHIFT),
            table,
            [0.0, 0.0, 1.0],
        );
        hull.lightmaps = vec![Some(texture("facing ramp", [ramp, ramp, ramp, 255]))];
        draw(&device, &queue, &hull, rig(), ShadowMaps::NONE, 0.0)
    };
    let linear = |px: [u8; 4]| (f32::from(px[0]) / 255.0).powf(2.2);

    let none = panel(0.0, 200);
    let low = panel(0.05, 200);
    let high = panel(0.10, 200);
    assert!(
        linear(low) > linear(none),
        "an overlay adds light: {low:?} over {none:?}"
    );
    assert!(
        low[0] == low[1] && low[1] == low[2],
        "the overlay is untinted: {low:?}"
    );
    let doubled = (linear(high) - linear(none)) / (linear(low) - linear(none));
    assert!(
        (doubled - 2.0).abs() < 0.15,
        "twice the Colour adds twice the light, got {doubled}: {high:?} over {low:?} over {none:?}"
    );
    assert_eq!(panel(0.10, 0), none, "a black ramp adds nothing");
}
