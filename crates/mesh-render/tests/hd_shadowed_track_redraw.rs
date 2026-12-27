//! Draws one lit surface through the mesh pipeline under Wipeout HD's shadow
//! map and asserts what a covered texel shows.
//!
//! **The law under test** is the original's own composite, read off
//! `Shadow_CompileShadowedTrackRedraw` (`0x004053e0`,
//! `docs/ghidra/functions/ps3-hdfury-eu/shadow-track-redraw.md`): the redraw
//! asks for the `ShadowToAlpha` permutation with no `Sun` bit - the same road
//! lit by ambient alone - and blends it in by `1 - shadowMapTex` under
//! `SRC_ALPHA / ONE_MINUS_SRC_ALPHA`. So a fully covered texel shows exactly
//! what the surface draws with the sun switched off, a half-covered one the
//! midway colour, and an uncovered one is untouched. **Not** the colour times a
//! constant: the `MAP_STRENGTH` multiply this replaces would put a covered texel
//! at half the sunlit value whatever the sun was, which this test tells apart
//! by lighting the surface with a sun far brighter than its ambient.
//!
//! Skips when there is no adapter, like `hd_spu_vertex_light.rs`. Needs no game
//! content, so it runs in `just test`.

use oag_mesh::mesh::material::{Material, Reflection, Surface};
use std::sync::Arc;

use oag_core::math::{Mat4, Vec3};
use oag_mesh::mesh::{Bounds, DrawCall, GpuVertex, Model, ModelTexture, Texels, slots};
use oag_mesh_render::mesh_render::{
    self, Anisotropy, CraftShadow, Light, Scene, ShadowMap, ShadowMaps, ShadowReceiver,
    UNIFORMS_SIZE,
};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIZE: u32 = 64;

/// The sun and the ambient the rig is lit with: a sun well over twice the
/// ambient, so "half the sunlit colour" and "the ambient alone" are far apart.
const SUN: [f32; 3] = [0.6, 0.5, 0.4];
const AMBIENT: [f32; 3] = [0.08, 0.1, 0.14];

fn vertex(position: [f32; 3], slot_bits: u32) -> GpuVertex {
    GpuVertex {
        quake: 0.0,
        position,
        // Facing the sun, which sits on `+Z` with the camera.
        normal: [0.0, 0.0, 1.0],
        colour: [1.0, 1.0, 1.0, 1.0],
        texcoord: [0.0, 0.0],
        lightmap_texcoord: [0.0, 0.0],
        lit: 1.0,
        anim: 0,
        xform: 0,
        sun_mask: 1.0,
        // Neither `NO_AMBIENT` nor `NO_SUN`: the track's own ordinary lit path.
        slots: slot_bits,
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
fn model(slot_bits: u32) -> Model {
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
        label: "hd shadowed track redraw".into(),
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
            vertex([-0.9, -0.9, 0.5], slot_bits),
            vertex([0.9, -0.9, 0.5], slot_bits),
            vertex([0.0, 0.9, 0.5], slot_bits),
        ],
    }
}

/// An authored rig: the sun on `+Z`, an ambient, no specular and no prelit.
fn rig(sun: [f32; 3]) -> Scene {
    let mut scene = Scene::off();
    scene.light = Light::authored([0.0, 0.0, 1.0], sun, AMBIENT, [1.0; 3], [1.0; 3], 0.0);
    scene.fog.camera = [0.0, 0.0, 100.5];
    scene
}

/// The shadow block and one craft's map record: an identity projection over the
/// whole map, so the triangle's own `x`/`y` pick the texel and its `z = 0.5`
/// sits at the craft map's own centre depth, inside the receiver's slab.
fn shadowed(mut scene: Scene, strength: f32) -> Scene {
    scene.shadow.strength = strength;
    scene.shadow.mode = ShadowMap::COVERAGE;
    scene.craft_shadow[0] = CraftShadow {
        matrix: Mat4::IDENTITY.to_cols_array_2d(),
        rect: [0.0, 0.0, 1.0, 1.0],
        centre: [0.0, 0.0, 0.0, 1.0e6],
    };
    scene
}

#[test]
fn a_covered_texel_shows_the_road_lit_without_its_sun() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let model = model(slots::DEFAULT);

    let sunlit = draw(&device, &queue, &model, rig(SUN), None);
    let ambient_only = draw(&device, &queue, &model, rig([0.0; 3]), None);
    assert!(
        sunlit[0] > ambient_only[0] + 40 && sunlit[2] > ambient_only[2] + 40,
        "the sun must matter for this test to mean anything: {sunlit:?} vs {ambient_only:?}"
    );

    // Fully covered: the sun is taken back out, whatever `strength` says.
    for strength in [0.5, 1.0] {
        let covered = draw(
            &device,
            &queue,
            &model,
            shadowed(rig(SUN), strength),
            Some(255),
        );
        for channel in 0..3 {
            assert!(
                covered[channel].abs_diff(ambient_only[channel]) <= 2,
                "channel {channel} at strength {strength}: a covered texel is the ambient-only \
                 colour {ambient_only:?}, got {covered:?} (sunlit {sunlit:?})"
            );
        }
        // And is not the multiply it replaced.
        let halved = sunlit[0] / 2;
        assert!(
            covered[0].abs_diff(halved) > 10,
            "a covered texel is not half the sunlit colour: {covered:?} vs {sunlit:?}"
        );
    }

    // No coverage: untouched.
    let mut scene = rig(SUN);
    scene = shadowed(scene, 0.5);
    let clear = draw(&device, &queue, &model, scene, Some(0));
    for channel in 0..3 {
        assert!(
            clear[channel].abs_diff(sunlit[channel]) <= 1,
            "an uncovered texel is the sunlit colour: {clear:?} vs {sunlit:?}"
        );
    }

    // Half coverage lands midway between them: the blend is by alpha.
    let mut scene = rig(SUN);
    scene = shadowed(scene, 0.5);
    let half = draw(&device, &queue, &model, scene, Some(128));
    for channel in 0..3 {
        let mid = (u16::from(sunlit[channel]) + u16::from(ambient_only[channel])) / 2;
        assert!(
            half[channel].abs_diff(mid as u8) <= 3,
            "channel {channel}: half coverage is midway between {ambient_only:?} and {sunlit:?}, \
             got {half:?}"
        );
    }
}

/// The scene with each of `matrices` bound as one craft's whole-map record, the
/// first in slot 0.
fn with_crafts(mut scene: Scene, matrices: &[Mat4]) -> Scene {
    scene = shadowed(scene, 0.5);
    for (slot, matrix) in matrices.iter().enumerate() {
        scene.craft_shadow[slot] = CraftShadow {
            matrix: matrix.to_cols_array_2d(),
            rect: [0.0, 0.0, 1.0, 1.0],
            centre: [0.0, 0.0, 0.0, 1.0e6],
        };
    }
    scene
}

/// How far from the sunlit colour towards the ambient-only one `got` is, `0.0`
/// to `1.0`, on the red channel.
fn covered_fraction(got: [u8; 4], sunlit: [u8; 4], ambient_only: [u8; 4]) -> f32 {
    (f32::from(sunlit[0]) - f32::from(got[0])) / (f32::from(sunlit[0]) - f32::from(ambient_only[0]))
}

/// Each craft's map is its own redraw: the original blends the shadowed road in
/// once per ship, so two craft covering the same texel at half coverage leave
/// `1 - (1 - 0.5) * (1 - 0.5)` of the way to the shadowed colour - not the
/// maximum (half) and not the sum (all of it). And a craft's box is a slab: a
/// road on the sun's side of the craft, past the 50 units the original redraws
/// within, or outside its square is not its shadow's to take.
#[test]
fn craft_maps_combine_as_the_originals_redraws_do_and_keep_to_their_box() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let model = model(slots::DEFAULT);
    let sunlit = draw(&device, &queue, &model, rig(SUN), None);
    let ambient_only = draw(&device, &queue, &model, rig([0.0; 3]), None);
    let fraction = |matrices: &[Mat4]| {
        let got = draw(
            &device,
            &queue,
            &model,
            with_crafts(rig(SUN), matrices),
            Some(128),
        );
        covered_fraction(got, sunlit, ambient_only)
    };

    let one = fraction(&[Mat4::IDENTITY]);
    assert!(
        (one - 0.5).abs() < 0.04,
        "one craft at half coverage: {one}"
    );
    let two = fraction(&[Mat4::IDENTITY, Mat4::IDENTITY]);
    assert!(
        (two - 0.75).abs() < 0.04,
        "two craft at half coverage each leave a quarter of the sunlit colour: {two}"
    );

    // The triangle sits at depth 0.5 of the identity box. Moving the box along
    // the sun puts the road on either side of the craft: `0.3` is on the sun's
    // side of it, `0.6` just past it, `0.9` past the 50 units (`0.857`).
    let shifted = |depth: f32| Mat4::from_translation(Vec3::new(0.0, 0.0, depth - 0.5));
    assert!(
        fraction(&[shifted(0.6)]) > 0.45,
        "just past the craft is shadowed"
    );
    assert!(
        fraction(&[shifted(0.3)]).abs() < 0.04,
        "a road nearer the sun than the craft is lit"
    );
    assert!(
        fraction(&[shifted(0.9)]).abs() < 0.04,
        "a road past the 50-unit redraw radius is lit"
    );
    // And outside the craft's square on the map.
    assert!(
        fraction(&[Mat4::from_translation(Vec3::new(1.5, 0.0, 0.0))]).abs() < 0.04,
        "outside the box is lit"
    );
    // And outside the craft's cull sphere, which is checked before the box.
    let mut far = with_crafts(rig(SUN), &[Mat4::IDENTITY]);
    far.craft_shadow[0].centre = [100.0, 0.0, 0.0, 50.0 * 50.0];
    let got = draw(&device, &queue, &model, far, Some(255));
    assert!(
        covered_fraction(got, sunlit, ambient_only).abs() < 0.04,
        "a point outside the cull sphere is lit"
    );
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
    coverage: Option<u8>,
) -> [u8; 4] {
    draw_with_sky(device, queue, model, scene, coverage, None)
}

/// [`draw`], with the circuit's sky reflection map bound.
fn draw_with_sky(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    model: &Model,
    scene: Scene,
    coverage: Option<u8>,
    sky_probe: Option<&wgpu::TextureView>,
) -> [u8; 4] {
    let coverage_view = coverage.map(|value| {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("coverage"),
            size: wgpu::Extent3d {
                width: 4,
                height: 4,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: mesh_render::COVERAGE_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        queue.write_texture(
            texture.as_image_copy(),
            &[value; 16],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(4),
            },
            wgpu::Extent3d {
                width: 4,
                height: 4,
                depth_or_array_layers: 1,
            },
        );
        texture.create_view(&Default::default())
    });
    let built = mesh_render::build(
        device,
        queue,
        model,
        mesh_render::BuildOptions {
            anisotropy: Anisotropy::Off,
            shadow_maps: ShadowMaps {
                coverage: coverage_view.as_ref(),
                sky_probe,
                ..ShadowMaps::NONE
            },
            receives_shadow: ShadowReceiver::Both,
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
    let mut bytes = uniforms();
    if sky_probe.is_some() {
        // `env_gain`, the sixth float after the two matrices: what `probe_tint` scales the sky by.
        bytes[148..152].copy_from_slice(&1.0f32.to_le_bytes());
    }
    queue.write_buffer(&uniform_buffer, 0, &bytes);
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
        // A fixture that lists its draw as transparent draws it blended, so the target's alpha
        // holds the fragment's own coverage rather than the opaque pass's glow mask.
        if model.transparent_draws.is_empty() {
            pass.set_pipeline(&built.pipeline);
        } else {
            pass.set_pipeline(&built.blend_pipeline[0]);
        }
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

/// The glass floor's facing-ramp sheen has no shadow lookup in either of its live programs
/// (`0x76fac0` and `0x7704c0`, read on Tech de Ra), and the magstrip floor's shadowed redraw draws
/// the colour its lit pass does, so the craft's shadow is not drawn on either (`hd-track-surface`:
/// the original's frame shows none where ours darkened the floor to 0.75 with the chosen
/// multiply). A shadow coverage of 0.25 must leave the sheen chunk's colour exactly as drawn. A
/// `MAG_LOOP` or `LIGHT_CONE` chunk draws nothing in this harness, so the sheen stands for the
/// family; the flag is the same `SunTerms::exempt` that `shade.wesl` sets for both.
#[test]
fn a_glass_sheen_chunk_is_not_shadowed() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let model = model(slots::DEFAULT | slots::FACING_RAMP_SHEEN);

    let plain = draw(&device, &queue, &model, rig(SUN), None);
    let mut scene = rig(SUN);
    scene = shadowed(scene, 0.25);
    let covered = draw(&device, &queue, &model, scene, Some(255));
    assert!(
        plain[0] > 100,
        "the floor must draw something to be shadowed: {plain:?}"
    );
    for channel in 0..3 {
        assert!(
            covered[channel].abs_diff(plain[channel]) <= 1,
            "channel {channel}: a sheen chunk is not shadowed, {plain:?} against {covered:?}"
        );
    }
}

/// The facing-ramp sheen's last instruction is `ADD /2 H0.xyz, R0, H2` (the live Tech de Ra
/// program, `0x76fac0`), the same half every authored HD program ends on, so the scene holds half of
/// its linear sum: the sheen must follow `Light::output_scale` as the authored path does. It drew at
/// full scale (twice the original's light) until `hd-track-surface`.
#[test]
fn the_glass_sheen_carries_the_programs_output_scale() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let model = model(slots::DEFAULT | slots::FACING_RAMP_SHEEN);

    // The harness's textures are white, so the sum is well over 1 at the engine's 0.5: compare two
    // scales a factor of two apart, both low enough not to saturate.
    let mut quarter = rig(SUN);
    quarter.light = quarter.light.with_output_scale(0.25);
    let full = draw(&device, &queue, &model, quarter, None);
    let mut eighth = rig(SUN);
    eighth.light = eighth.light.with_output_scale(0.125);
    let half = draw(&device, &queue, &model, eighth, None);
    let decode = |v: u8| (f32::from(v) / 255.0).powf(2.2);
    let encode = |v: f32| (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round();
    let mut checked = 0;
    for channel in 0..3 {
        if full[channel] >= 250 {
            continue;
        }
        let expected = encode(decode(full[channel]) * 0.5);
        assert!(
            (f32::from(half[channel]) - expected).abs() <= 3.0,
            "channel {channel}: {full:?} at scale 0.25 and {half:?} at 0.125, expected {expected}"
        );
        checked += 1;
    }
    assert!(checked > 0, "every channel saturated: {full:?}");
}

/// The glass floor adds the circuit's sky through the reflection address, scaled by the material's
/// weight and, on the `etched_glass_tech` programs (not `etched_glass_amph`'s), by the grid's red
/// (`docs/formats/rcsmaterial.md`, "The glass floor's reflection"). The added linear light must be
/// the output scale times the decoded sky at weight 1 ungated, half that at weight a half, and
/// the gated floor's share of it the grid's decoded red. Dropping the term from the sheen's sum
/// adds nothing and fails the first assertion.
#[test]
fn the_glass_sheen_adds_the_sky_by_its_weight_and_the_grid() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let (width, height) = oag_mesh::mesh::sky_paraboloid::SIZE;
    let white = vec![255u8; (width * height * 4) as usize];
    let sky = mesh_render::upload_sky_probe(&device, &queue, &white);
    let decode = |v: u8| (f32::from(v) / 255.0).powf(2.2);
    let floor = |weight: f32, gated: bool| {
        let mut model =
            model(slots::DEFAULT | slots::FACING_RAMP_SHEEN | (1 << slots::MATERIAL_SHIFT));
        model.lightmaps = vec![Some(texture("grid, red a half", [128, 0, 0, 255]))];
        model.materials = vec![Material::of(Surface::GlassSheen {
            constant: 0.0,
            weight,
            gated,
        })];
        let mut scene = rig(SUN);
        // Low enough that no case saturates.
        scene.light = scene.light.with_output_scale(0.1);
        decode(draw_with_sky(&device, &queue, &model, scene, None, Some(&sky))[1])
    };
    let none = floor(0.0, false);
    let whole = floor(1.0, false) - none;
    assert!(
        (whole - 0.1).abs() < 0.015,
        "a white sky at weight 1 ungated adds the output scale, got {whole}"
    );
    let half = floor(0.5, false) - none;
    assert!(
        (half - whole * 0.5).abs() < 0.012,
        "weight a half adds half of {whole}, got {half}"
    );
    let gated = floor(1.0, true) - none;
    assert!(
        (gated / whole - decode(128)).abs() < 0.07,
        "the gated floor reflects {gated} of {whole}; the grid's decoded red is {}",
        decode(128)
    );
}

/// `ds_booth_glass` (`docs/rendering/hd-track-tone.md`, "`ds_booth_glass` reflects the sky through its
/// normal map's alpha"): its window-glass entry carries `tint.z` 2, and the shader weights the sky
/// reflection by the picture's alpha `a`, where `tint.z` 1 (the pane, `glass_2nduv_reflect_glow`)
/// weights it by `1 - a`. On a black picture with `a` a quarter, the gated glass must read the
/// sky a third as bright as the `1 - a` one, and not black. Dropping the `tint.z` 2 branch in
/// `shade.wesl` reads it as `1 - a` and fails this.
#[test]
fn the_booth_glass_reflects_the_sky_by_its_alpha_not_its_complement() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let (width, height) = oag_mesh::mesh::sky_paraboloid::SIZE;
    let grey = vec![160u8; (width * height * 4) as usize];
    let sky = mesh_render::upload_sky_probe(&device, &queue, &grey);
    let glass = |gate: f32| {
        let mut model = model(slots::DEFAULT | (1 << slots::MATERIAL_SHIFT));
        model.textures = vec![Some(texture("black, a quarter alpha", [0, 0, 0, 64]))];
        model.materials = vec![Material::of(Surface::Lit).reflecting(Reflection::Window {
            weight: 1.0,
            mode: [0.0, gate],
            glow: false,
            specular_bound: false,
        })];
        model
    };
    let by_alpha = draw_with_sky(&device, &queue, &glass(2.0), rig(SUN), None, Some(&sky));
    let by_clear = draw_with_sky(&device, &queue, &glass(1.0), rig(SUN), None, Some(&sky));
    let decode = |v: u8| (f32::from(v) / 255.0).powf(2.2);
    let (a, c) = (decode(by_alpha[1]), decode(by_clear[1]));
    assert!(a > 0.0, "the gated glass reads black: {by_alpha:?}");
    assert!(
        c < 0.99 && (a / c - 64.0 / 191.0).abs() < 0.08,
        "gated {by_alpha:?} against 1 - a {by_clear:?}: ratio {} where {} is the law",
        a / c,
        64.0 / 191.0
    );
}

/// `glass_2uv_rgb_reflect_glow` (`docs/formats/rcsmaterial.md`, "The window whose mask's red gates
/// the reflection"): its window-glass entry carries `tint.z` 3 and the shader weights the sky
/// reflection by one minus the red of the glow mask, the third binding. On a black, fully opaque
/// picture, where `tint.z` 1 reflects nothing, a mask with no red must reflect the sky and a
/// mask of full red must not. Dropping the `tint.z` 3 branch in `shade.wesl` reads the gate as
/// `1 - a` and the first case goes black.
#[test]
fn the_rgb_window_reflects_the_sky_by_one_minus_its_masks_red() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let (width, height) = oag_mesh::mesh::sky_paraboloid::SIZE;
    let grey = vec![160u8; (width * height * 4) as usize];
    let sky = mesh_render::upload_sky_probe(&device, &queue, &grey);
    let glass = |gate: f32, mask_red: u8| {
        let mut model = model(slots::DEFAULT | (1 << slots::MATERIAL_SHIFT));
        model.textures = vec![Some(texture("black, opaque", [0, 0, 0, 255]))];
        // Alpha 255: the mask adds no glow, whatever the entry's `offset`.
        model.pad_masks = vec![Some(texture("glow mask", [mask_red, 0, 0, 255]))];
        model.materials = vec![Material::of(Surface::Lit).reflecting(Reflection::Window {
            weight: 1.0,
            mode: [0.0, gate],
            glow: false,
            specular_bound: false,
        })];
        model
    };
    let lit = |gate: f32, mask_red: u8| {
        draw_with_sky(
            &device,
            &queue,
            &glass(gate, mask_red),
            rig(SUN),
            None,
            Some(&sky),
        )
    };
    let clear = lit(3.0, 0);
    let covered = lit(3.0, 255);
    let half = lit(3.0, 128);
    assert!(
        clear[1] > 40,
        "a mask with no red must reflect the sky: {clear:?}"
    );
    assert!(
        covered[1] <= 2,
        "a mask of full red must reflect nothing: {covered:?}"
    );
    assert!(
        half[1] > covered[1] && half[1] < clear[1],
        "half red reflects part of it: {half:?} between {covered:?} and {clear:?}"
    );
    // The picture's own alpha is no part of this gate: `tint.z` 1 on the same picture is black.
    assert!(
        lit(1.0, 0)[1] <= 2,
        "an opaque picture reflects nothing under `1 - a`"
    );
}

/// **A glass floor drawn on its Zone program keeps the grid as its coverage.** Every `ZoneMode`
/// block of `etched_glass_tech`, `etched_glass` and `etched_glass_amph` that is not a
/// `ShadowToAlpha` redraw ends `MOV H0.w, <grid>.x`, the red of the `Texture1` tap
/// (`docs/formats/rcsmaterial.md`, "The Zone glass program"), as the sheen's own block does off
/// Zone. So a vertex-lit glass chunk in a Zone frame is blended by the grid's red, not drawn opaque
/// by the albedo's alpha. The grid rides the second binding, as `glass_sheen` routes it; the albedo
/// is opaque white. Drawn blended over black, the Zone colour under a grid of red 96 must be the
/// colour under a full grid times the grid's decoded red.
#[test]
fn a_vertex_lit_glass_floor_keeps_its_grid_coverage_in_zone() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let glass = |grid: u8| {
        let mut model = model(slots::DEFAULT | slots::FACING_RAMP_SHEEN);
        model.lightmaps = vec![Some(texture("grid", [grid, grid, grid, 255]))];
        model.transparent_draws = model.draws.clone();
        // Turned away from the eye, so the Zone surface's `rim^5` summand lights it.
        for vertex in &mut model.vertices {
            vertex.normal = [0.99, 0.0, 0.141];
        }
        model
    };
    let mut zone = rig(SUN);
    zone.zone.enabled = 1.0;
    // The zone textures bind black in this harness, so `zoneBaseAlt` (white) carries the surface.
    for set in [
        &mut zone.zone.scene,
        &mut zone.zone.scene_outer,
        &mut zone.zone.track,
        &mut zone.zone.track_outer,
    ] {
        set.base_alt = [1.0, 1.0, 1.0, 0.0];
    }
    let full = draw(&device, &queue, &glass(255), zone, None);
    let covered = draw(&device, &queue, &glass(96), zone, None);
    assert!(
        full[0] > 60,
        "the fixture's Zone surface must draw something: {full:?}"
    );
    let grid = (96.0f32 / 255.0).powf(2.2);
    for channel in 0..3 {
        let expected = f32::from(full[channel]) * grid;
        assert!(
            (f32::from(covered[channel]) - expected).abs() <= 2.0,
            "channel {channel}: in Zone the glass is blended by its grid, {covered:?} against \
             {full:?} times {grid}"
        );
    }
}

/// Omega's Fresnel glass (`mesh::rcs::psp2::glass_reflect_opacity`, `docs/rendering/hd-track-tone.md`,
/// "Omega's `glass_reflect_opacity` programs"): on its window-glass entry, program 37 weights the
/// sky by `Min + Scale (1 - N.V)^Power` times the entry's own scale, and a third entry adds a sun
/// lobe. Dropping the `glass_fresnel` branch of `shade.wesl` reads every case as the plain pane and
/// fails this.
#[test]
fn omegas_fresnel_glass_weights_the_sky_by_its_fresnel_and_adds_its_lobe() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let (width, height) = oag_mesh::mesh::sky_paraboloid::SIZE;
    let grey = vec![160u8; (width * height * 4) as usize];
    let sky = mesh_render::upload_sky_probe(&device, &queue, &grey);
    let row = |tint| {
        Material::of(Surface::Constants {
            tint,
            offset: 0.0,
            scale: 0.0,
        })
    };
    // `strength`, the Fresnel `[Min, Scale, Power]` and the lobe `[strength, power]`, drawn on a
    // black picture with a quarter alpha, with the vertex normal turned `tilt` from the eye.
    let lit = |strength: f32, numbers: [f32; 3], lobe: [f32; 2], tilt: f32| {
        let mut model = model(slots::DEFAULT | (1 << slots::MATERIAL_SHIFT));
        model.textures = vec![Some(texture("black, a quarter alpha", [0, 0, 0, 64]))];
        for vertex in &mut model.vertices {
            vertex.normal = [tilt.sin(), 0.0, tilt.cos()];
        }
        model.materials = vec![
            Material::of(Surface::Lit).reflecting(Reflection::FresnelWindow {
                weight: strength,
                mode: [0.0, 1.0],
            }),
            row(numbers),
            row([lobe[0], lobe[1], 0.0]),
        ];
        let mut scene = rig(SUN);
        scene.light = scene.light.with_sun_specular([1.0; 3]);
        let pixel = draw_with_sky(&device, &queue, &model, scene, None, Some(&sky));
        (f32::from(pixel[1]) / 255.0).powf(2.2)
    };
    let nothing = lit(0.0, [1.0, 0.0, 1.0], [0.0; 2], 0.0);
    let sky_only = |strength, numbers, tilt| lit(strength, numbers, [0.0; 2], tilt) - nothing;
    let full = sky_only(1.0, [1.0, 0.0, 1.0], 0.0);
    assert!(full > 0.05, "the pane must reflect the sky: {full}");
    // `Min` alone at head on, and the entry's scale on top of it.
    let half = sky_only(1.0, [0.5, 0.0, 1.0], 0.0);
    assert!(
        (half / full - 0.5).abs() < 0.08,
        "Min 0.5: {half} of {full}"
    );
    let twice = sky_only(2.0, [0.5, 0.0, 1.0], 0.0);
    assert!(
        (twice / full - 1.0).abs() < 0.08,
        "twice 0.5: {twice} of {full}"
    );
    // `Scale (1 - N.V)^Power`: nothing head on, something at a slant.
    let head_on = sky_only(1.0, [0.0, 1.0, 1.0], 0.0);
    let slant = sky_only(1.0, [0.0, 1.0, 1.0], 1.3);
    assert!(head_on < 0.1 * full, "head on, scale alone: {head_on}");
    assert!(
        slant > 0.3 * full,
        "at a slant, scale alone: {slant} of {full}"
    );
    // The lobe, with the sun behind the eye, adds on top of a pane that reflects nothing.
    let glint = lit(0.0, [0.0; 3], [0.5, 4.0], 0.0) - nothing;
    assert!(glint > 0.05, "the third entry's lobe: {glint}");
}

/// 2048's grandstand glass (`docs/formats/2048-material-params.md`, "The grandstands' glass"): the
/// sky comes through times the next entry's colour, the second picture's square and the picture's
/// alpha, and the pane covers by its alpha times the facing ramp's square. Dropping the
/// `stand_glass` branch of `shade.wesl` leaves a white reflection; dropping the ramp, a pane as
/// opaque as its picture's alpha.
#[test]
fn the_grandstands_glass_tints_the_sky_and_thins_by_its_ramp() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let (width, height) = oag_mesh::mesh::sky_paraboloid::SIZE;
    let grey = vec![160u8; (width * height * 4) as usize];
    let sky = mesh_render::upload_sky_probe(&device, &queue, &grey);
    let pane = |mult: u8, ramp: u8, blended: bool| {
        let mut model = model(slots::DEFAULT | (1 << slots::MATERIAL_SHIFT));
        let grey = |label, v: u8| Some(texture(label, [v, v, v, 255]));
        model.textures = vec![Some(texture("black glass", [0, 0, 0, 200]))];
        model.pad_masks = vec![grey("mult", mult)];
        model.wave_maps = vec![grey("ramp", ramp)];
        model.materials = vec![
            Material::of(Surface::Lit).reflecting(Reflection::FresnelWindow {
                weight: 1.0,
                mode: [0.0, 4.0],
            }),
            Material::of(Surface::Constants {
                tint: [1.0, 0.25, 0.0],
                offset: 0.0,
                scale: 0.0,
            }),
        ];
        if blended {
            model.transparent_draws = std::mem::take(&mut model.draws);
        }
        draw_with_sky(&device, &queue, &model, rig([0.0; 3]), None, Some(&sky))
    };
    let linear = |v: u8| (f32::from(v) / 255.0).powf(2.2);
    let full = pane(255, 255, false);
    assert!(full[0] > 100, "the glass must reflect the sky: {full:?}");
    let tinted = linear(full[1]) / linear(full[0]);
    assert!((tinted - 0.25).abs() < 0.03, "the colour's green: {full:?}");
    assert!(full[2] < 8, "the colour has no blue: {full:?}");
    let dimmed = linear(pane(128, 255, false)[0]) / linear(full[0]);
    let square = linear(128);
    assert!(
        (dimmed - square).abs() < 0.04,
        "the second picture's square: {dimmed} against {square}"
    );
    // Blending works on encoded values, so the raw byte is proportional to the coverage.
    let thick = f32::from(pane(255, 255, true)[0]);
    let thin = f32::from(pane(255, 180, true)[0]) / thick;
    let expected = (180.0f32 / 255.0).powi(2);
    assert!(
        thick > 50.0 && (thin - expected).abs() < 0.04,
        "the ramp's square: {thin} against {expected}"
    );
}

fn texture_pair(label: &str, left: [u8; 4], right: [u8; 4]) -> Arc<ModelTexture> {
    Arc::new(ModelTexture {
        label: label.into(),
        width: 4,
        height: 1,
        texels: Texels::Rgba8([left, left, right, right].concat()),
        mip_count: None,
        lod_code: 0.0,
    })
}

/// HD's `clouds` plate (`docs/formats/rcsmaterial.md`, "What shows through the glass floors"):
/// its alpha is the mask's decoded red on the chunk's second coordinate set. With the first set on
/// a black half of the mask and the second on the other half, the plate covers by the second's
/// red. Dropping the `cloud_plate` branch of `shade.wesl` reads the first set and draws nothing.
#[test]
fn the_cloud_plate_covers_by_its_decoded_mask_on_the_second_coordinates() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let plate = |red: u8| {
        let mut model = model(slots::ALPHA_FROM_SECOND | (1 << slots::MATERIAL_SHIFT));
        model.lightmaps = vec![Some(texture_pair("mask", [0, 0, 0, 255], [red, 0, 0, 255]))];
        model.materials = vec![Material::of(Surface::CloudPlate {
            specular: [0.0; 3],
            rate: 0.0,
        })];
        model.transparent_draws = std::mem::take(&mut model.draws);
        for vertex in &mut model.vertices {
            vertex.texcoord = [0.25, 0.5];
            vertex.texcoord2 = [0.75, 0.5];
        }
        let mut scene = rig(SUN);
        scene.light = scene.light.with_output_scale(0.5);
        // Blending works on encoded values, so the raw byte is proportional to the coverage.
        f32::from(draw(&device, &queue, &model, scene, None)[1])
    };
    let full = plate(255);
    assert!(full > 20.0, "the plate draws nothing: {full}");
    let half = plate(128) / full;
    let expected = (128.0f32 / 255.0).powf(2.2);
    assert!(
        (half - expected).abs() < 0.05,
        "a mask of red 128 covers {half} of a full one, decoded it is {expected}"
    );
}

/// HD's `wes_grassvariant` (same section): the grass times the sum of the smoke map and the
/// material's tint. Dropping the `grass` branch of `shade.wesl` draws the plain grass, ratio 1.
#[test]
fn the_grass_ground_is_its_picture_times_the_smoke_map_and_tint() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let ground = |surface: Surface| {
        let mut model = model(slots::DEFAULT | (1 << slots::MATERIAL_SHIFT));
        model.textures = vec![Some(texture("grass", [200, 200, 200, 255]))];
        model.pad_masks = vec![Some(texture("smoke", [128, 128, 128, 255]))];
        model.materials = vec![Material::of(surface)];
        let mut scene = rig(SUN);
        scene.light = scene.light.with_output_scale(0.3);
        let pixel = draw(&device, &queue, &model, scene, None);
        (f32::from(pixel[1]) / 255.0).powf(2.2)
    };
    let plain = ground(Surface::Lit);
    assert!(plain > 0.05, "the fixture's ground draws nothing: {plain}");
    let ratio = ground(Surface::GrassGround {
        tint: [0.25; 3],
        scale: 1.0,
    }) / plain;
    let expected = (128.0f32 / 255.0).powf(2.2) + 0.25;
    assert!(
        (ratio - expected).abs() < 0.05,
        "grass {ratio} of its picture, the program states {expected}"
    );
}

/// HD's `animating_traffic` (same section): the picture times its intensity, the specular by the
/// fourth binding, the headlights third, all scrolled along `u`. Dropping the `traffic` branches
/// of `shade.wesl` leaves the generic path, which draws the picture at full intensity, keeps a
/// white specular on a black map, adds no headlight and does not scroll.
#[test]
fn the_traffic_takes_its_intensity_specular_map_headlights_and_scroll() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let cars = |intensity: f32, gloss: u8, lights: f32, rate: f32| {
        let mut model = model(slots::DEFAULT | (1 << slots::MATERIAL_SHIFT));
        model.textures = vec![Some(texture_pair(
            "cars",
            [200, 200, 200, 255],
            [80, 80, 80, 255],
        ))];
        model.pad_masks = vec![Some(texture("lights", [255, 255, 255, 255]))];
        model.wave_maps = vec![Some(texture("gloss", [gloss, gloss, gloss, 255]))];
        model.materials = vec![Material::of(Surface::Traffic {
            lights: [lights; 3],
            exponent: 1.0,
            intensity,
            rate,
        })];
        for vertex in &mut model.vertices {
            vertex.texcoord = [0.25, 0.5];
        }
        let mut scene = rig(SUN);
        scene.light = scene.light.with_output_scale(0.3);
        scene.light.specular_scale = 1.0;
        scene.time = [1.0; 4];
        let pixel = draw(&device, &queue, &model, scene, None);
        (f32::from(pixel[1]) / 255.0).powf(2.2)
    };
    let full = cars(1.0, 0, 0.0, 0.0);
    assert!(full > 0.05, "the fixture's car draws nothing: {full}");
    let dim = cars(0.5, 0, 0.0, 0.0) / full;
    assert!((dim - 0.5).abs() < 0.05, "intensity 0.5 draws {dim}");
    let glossy = cars(1.0, 255, 0.0, 0.0);
    assert!(glossy > full + 0.02, "a white map adds no specular");
    let lit = cars(1.0, 0, 0.3, 0.0);
    assert!(lit > full + 0.02, "no headlight: {lit} against {full}");
    let scrolled = cars(1.0, 0, 0.0, 0.5);
    assert!(
        scrolled < full * 0.5,
        "half a unit on, the darker picture: {scrolled} against {full}"
    );
}

/// HD's `tech_de_ra_cloud_effect` (`docs/formats/rcsmaterial.md`, "Tech De Ra's clouds are an
/// overlay"): both clouds overlaid on each other and then on the tint, scrolled on the engine's
/// `time`, covered by the mask on the second coordinates. Dropping the `cloud_overlay` branches of
/// `shade.wesl` draws the first cloud alone, still.
#[test]
fn the_cloud_overlay_blends_both_clouds_on_its_tint_and_scrolls_them() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let overlay = |a: f32, b: f32| {
        if a < 0.5 {
            2.0 * a * b
        } else {
            1.0 - 2.0 * (1.0 - a) * (1.0 - b)
        }
    };
    let decoded = |byte: u8| (f32::from(byte) / 255.0).powf(2.2);
    let flat = |v: u8| texture("cloud", [v, v, v, 255]);
    let clouds = |surface: Surface, first: Arc<ModelTexture>, second: u8, mask: u8, time: f32| {
        let mut model = model(slots::ALPHA_FROM_SECOND | (1 << slots::MATERIAL_SHIFT));
        model.textures = vec![Some(first)];
        model.pad_masks = vec![Some(flat(second))];
        model.lightmaps = vec![Some(texture_pair(
            "mask",
            [0, 0, 0, 255],
            [mask, 0, 0, 255],
        ))];
        model.materials = vec![Material::of(surface)];
        model.transparent_draws = std::mem::take(&mut model.draws);
        for vertex in &mut model.vertices {
            vertex.texcoord = [0.25, 0.5];
            vertex.texcoord2 = [0.75, 0.5];
        }
        let mut scene = rig(SUN);
        scene.light = scene.light.with_output_scale(0.3);
        // Only the `y` lane, the engine's `time`, moves these clouds.
        scene.time = [0.0, time, 0.0, 0.0];
        let pixel = draw(&device, &queue, &model, scene, None);
        (f32::from(pixel[1]) / 255.0).powf(2.2)
    };
    let surface = |tint: f32, first: f32| Surface::CloudOverlay {
        tint: [tint; 3],
        first,
        second: 0.0,
        rise: 0.0,
    };
    // A tint of 0.5 over a full pair is 1: the light alone.
    let full = clouds(surface(0.5, 0.0), flat(255), 255, 255, 0.0);
    assert!(full > 0.05, "the clouds draw nothing: {full}");
    for (tint, a, b) in [(0.3, 128, 200), (0.3, 220, 160), (0.7, 128, 200)] {
        let got = clouds(surface(tint, 0.0), flat(a), b, 255, 0.0) / full;
        let want = overlay(tint, overlay(decoded(a), decoded(b)));
        assert!(
            (got - want).abs() < 0.04,
            "{tint} {a} {b}: drew {got}, the program states {want}"
        );
    }
    let bare = clouds(surface(0.5, 0.0), flat(255), 255, 0, 0.0);
    assert!(bare < full * 0.1, "a black mask still covers: {bare}");
    let halves = || texture_pair("cloud", [255, 255, 255, 255], [0, 0, 0, 255]);
    let still = clouds(surface(0.5, 0.5), halves(), 255, 255, 0.0);
    let moved = clouds(surface(0.5, 0.5), halves(), 255, 255, 1.0);
    assert!(
        still > full * 0.9 && moved < full * 0.1,
        "half a unit on: {still} then {moved} of {full}"
    );
}

/// HD's `emissive_alpha_heathaze_*` (same page, "Tech De Ra's heat haze"): the picture times
/// the gain under no light, its coordinate moved by the noise. Dropping the mode 59 branch of
/// `shade.wesl` draws the picture at gain 1 and does not move it.
#[test]
fn the_heat_haze_is_its_picture_times_the_gain_shifted_by_the_noise() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let haze = |gain: f32, wobble: f32, noise: u8| {
        let mut model = model(slots::EMISSIVE | (1 << slots::MATERIAL_SHIFT));
        model.textures = vec![Some(texture_pair(
            "rocks",
            [150, 150, 150, 255],
            [0, 0, 0, 255],
        ))];
        model.pad_masks = vec![Some(texture("noise", [noise, 0, 0, 255]))];
        model.materials = vec![Material::of(Surface::HeatHaze {
            gain: [gain; 3],
            wobble,
            tile: 1.0,
            rate: 0.0,
        })];
        for vertex in &mut model.vertices {
            vertex.texcoord = [0.25, 0.5];
        }
        let mut scene = rig(SUN);
        scene.light = scene.light.with_output_scale(0.5);
        let pixel = draw(&device, &queue, &model, scene, None);
        (f32::from(pixel[1]) / 255.0).powf(2.2)
    };
    let plain = haze(1.0, 0.0, 255);
    assert!(plain > 0.05, "the haze draws nothing: {plain}");
    let gained = haze(1.4, 0.0, 255) / plain;
    assert!((gained - 1.4).abs() < 0.06, "gain 1.4 draws {gained}");
    let shifted = haze(1.0, 50.0, 255);
    assert!(shifted < plain * 0.1, "half a unit on: {shifted}");
    let calm = haze(1.0, 50.0, 0) / plain;
    assert!((calm - 1.0).abs() < 0.05, "black noise moves it: {calm}");
}

/// HD's `lambert_spec_*mult*` (same page, "Tech De Ra's `lambert_spec` family"): the specular and
/// the sky reflection each times the picture's alpha and their own weight, and the third binding
/// added. Dropping the mode 63 branches of `shade.wesl` leaves a full white specular and nothing
/// else.
#[test]
fn the_spec_mult_weighs_its_specular_reflection_and_emissive() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let sky = oag_mesh_render::mesh_render::upload_sky_probe(
        &device,
        &queue,
        &vec![255; oag_mesh::mesh::sky_paraboloid::chain_bytes(1)],
    );
    let lit = |specular: f32, reflect: f32, emissive: f32, alpha: u8| {
        let mut model = model(slots::DEFAULT | (1 << slots::MATERIAL_SHIFT));
        model.textures = vec![Some(texture("rail", [0, 0, 0, alpha]))];
        model.pad_masks = vec![Some(texture("lamps", [188, 188, 188, 255]))];
        model.materials = vec![Material::of(Surface::SpecMult {
            specular: [specular; 3],
            reflect,
            emissive,
        })];
        let mut scene = rig(SUN);
        scene.light = scene.light.with_output_scale(0.3);
        scene.light.specular_scale = 1.0;
        let pixel = draw_with_sky(&device, &queue, &model, scene, None, Some(&sky));
        (f32::from(pixel[1]) / 255.0).powf(2.2)
    };
    let nothing = lit(0.0, 0.0, 0.0, 255);
    assert!(nothing < 0.01, "a black rail with no weight: {nothing}");
    let gloss = lit(1.0, 0.0, 0.0, 255);
    assert!(gloss > 0.05, "no specular: {gloss}");
    let eighth = lit(0.125, 0.0, 0.0, 255) / gloss;
    assert!((eighth - 0.125).abs() < 0.03, "0.125 draws {eighth}");
    let sky_full = lit(0.0, 1.0, 0.0, 255);
    assert!(sky_full > 0.02, "no reflection: {sky_full}");
    let half_sky = lit(0.0, 0.5, 0.0, 255) / sky_full;
    assert!((half_sky - 0.5).abs() < 0.08, "0.5 draws {half_sky}");
    assert!(
        lit(1.0, 1.0, 0.0, 0) < 0.01,
        "the picture's alpha gates both"
    );
    let glow = lit(0.0, 0.0, 1.0, 0);
    let want = 0.3 * (188.0f32 / 255.0).powf(2.2);
    assert!(
        (glow - want).abs() < 0.02,
        "the lamps draw {glow} of {want}"
    );
}
