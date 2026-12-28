//! Draws one `sebenco_snow` surface through the mesh pipeline and asserts the painted mask
//! mixes the rock (fifth binding) into the snow, on a fixture needing no game content.
//!
//! `hd_snow_rock_ground_truth.rs` checks the real circuit builds the bindings; this one checks
//! `shade.wesl` reads them: `d = lerp(lerp(pale, snow, N.V), rock, mask)` with the mask read
//! third at the second coordinate pair (`mesh::rcs::snow_rock`). The snow is white and the
//! rock black, so a mask of 1 must draw darker than a mask of 0, and a surface whose entry is
//! not the snow mode never draws the rock.
//!
//! Skips when there is no adapter. Runs in `just test`.

use std::sync::Arc;

use oag_mesh::mesh::material::{LobeMap, Material, Surface};
use oag_mesh::mesh::{Bounds, DrawCall, GpuVertex, Model, ModelTexture, Texels, slots};
use oag_mesh_render::mesh_render::{self, Anisotropy, Scene, UNIFORMS_SIZE};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIZE: u32 = 64;
const ENTRY: u32 = 1 << slots::MATERIAL_SHIFT;
/// `T = (1, 0, 0)`, `w = 1`, as the file's four bytes.
const TANGENT: u32 = 0xff80_80ff;

fn vertex(position: [f32; 3]) -> GpuVertex {
    GpuVertex {
        quake: 0.0,
        position,
        normal: [0.0, 0.0, 1.0],
        colour: [1.0, 1.0, 1.0, 1.0],
        texcoord: [0.5, 0.5],
        lightmap_texcoord: [0.5, 0.5],
        lit: 1.0,
        anim: 0,
        xform: 0,
        sun_mask: 1.0,
        slots: slots::DEFAULT | ENTRY,
        specular_exponent: oag_mesh::mesh::DEFAULT_SPECULAR_EXPONENT,
        glow: 0.0,
        texcoord2: [0.5, 0.5],
        tangent: TANGENT,
        depth_bias: 0.0,
    }
}

fn texture(label: &str, rgba: [u8; 4]) -> Option<Arc<ModelTexture>> {
    Some(Arc::new(ModelTexture {
        label: label.into(),
        width: 1,
        height: 1,
        texels: Texels::Rgba8(rgba.to_vec()),
        mip_count: None,
        lod_code: 0.0,
    }))
}

fn model(mask: u8, program: bool) -> Model {
    let flat = [128, 128, 255, 255];
    let colour = |tint: [f32; 3]| {
        Material::of(Surface::Constants {
            tint,
            offset: 0.0,
            scale: 0.0,
        })
    };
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
        label: "hd snow rock quad".into(),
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
        textures: vec![texture("snow", [255, 255, 255, 255])],
        lightmaps: Vec::new(),
        pad_masks: vec![texture("mask", [mask, mask, mask, 255])],
        wave_maps: vec![texture("snow normal", flat)],
        fifth_maps: vec![texture("rock", [0, 0, 0, 255])],
        sixth_maps: vec![texture("rock normal", flat)],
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
        materials: vec![
            Material::of(if program {
                Surface::Snow {
                    pale: [0.663, 0.763, 1.0],
                    snow_exponent: 59.63,
                    scale: 1.0,
                    rock_exponent: 0.02,
                }
            } else {
                Surface::Constants {
                    tint: [0.663, 0.763, 1.0],
                    offset: 59.63,
                    scale: 1.0,
                }
            }),
            colour([0.0; 3]),
            colour([0.0; 3]),
        ],
        vertices: vec![
            vertex([-0.9, -0.9, 0.5]),
            vertex([0.9, -0.9, 0.5]),
            vertex([0.0, 0.9, 0.5]),
        ],
    }
}

#[test]
fn the_mask_mixes_the_rock_into_the_snow() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) = pollster::block_on(
        adapter.request_device(&mesh_render::device_descriptor("snow rock", &adapter)),
    )
    .expect("requesting the device");
    let at = |model: &Model| {
        let mut scene = Scene::off();
        scene.light.enabled = 1.0;
        scene.light.direction = [0.0, 0.0, 1.0];
        scene.light.sun = [0.6, 0.6, 0.6];
        scene.fog.camera = [0.0, 0.0, 100.5];
        draw(&device, &queue, model, scene)
    };
    let snow = at(&model(0, true));
    let rock = at(&model(255, true));
    assert!(
        snow[0] > rock[0] && snow[1] > rock[1] && snow[2] > rock[2],
        "a mask of 1 must draw the black rock where 0 draws the white snow: {snow:?} then {rock:?}"
    );
    let plain = at(&model(255, false));
    assert!(
        plain[0] > rock[0],
        "without the snow mode the fifth picture is not drawn: {plain:?} against {rock:?}"
    );
}

/// Tech De Ra's rock on the same fixture: a white sand picture, a black rock, and the
/// vertex's second pair as the program's own input (`mesh::rcs::rock_blend`).
fn rock_blend(floor: bool, second: [f32; 2], blue: f32) -> Model {
    let mut model = model(0, true);
    model.materials[0] = Material::of(Surface::RockBlend {
        tint: [1.0; 3],
        spec_power: 30.0,
        floor,
    });
    model.materials[1] = Material::of(Surface::Constants {
        tint: [1.0; 3],
        offset: 0.0,
        scale: 0.0,
    });
    for v in &mut model.vertices {
        v.texcoord2 = second;
        v.lightmap_texcoord = [blue, 0.0];
    }
    if floor {
        // The floor binds its picture alone.
        model.pad_masks = vec![None];
        model.wave_maps = vec![None];
        model.fifth_maps = vec![None];
        model.sixth_maps = vec![None];
    }
    model
}

#[test]
fn the_vertex_weight_picks_the_rock_and_the_floors_vertex_colour_tints_it() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) = pollster::block_on(
        adapter.request_device(&mesh_render::device_descriptor("rock blend", &adapter)),
    )
    .expect("requesting the device");
    let at = |model: &Model| {
        let mut scene = Scene::off();
        scene.light.enabled = 1.0;
        scene.light.direction = [0.0, 0.0, 1.0];
        scene.light.sun = [0.6, 0.6, 0.6];
        scene.fog.camera = [0.0, 0.0, 100.5];
        draw(&device, &queue, model, scene)
    };
    let sand = at(&rock_blend(false, [0.0, 0.0], 0.0));
    let rock = at(&rock_blend(false, [1.0, 0.0], 0.0));
    assert!(
        sand[0] > rock[0] && sand[1] > rock[1] && sand[2] > rock[2],
        "a weight of 1 must draw the black rock where 0 draws the white sand: {sand:?} then {rock:?}"
    );
    let red = at(&rock_blend(true, [1.0, 0.0], 0.0));
    let white = at(&rock_blend(true, [1.0, 1.0], 1.0));
    assert!(
        red[0] > red[1] && red[0] > red[2] && white[1] > red[1] && white[2] > red[2],
        "the floor's picture takes the vertex colour: {red:?} then {white:?}"
    );
}

/// The ice tunnel and the solar wall on the same fixture, under a sun down the view axis.
fn sunlit(model: &Model) -> Option<[u8; 4]> {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return None;
    };
    let (device, queue) = pollster::block_on(
        adapter.request_device(&mesh_render::device_descriptor("sunlit", &adapter)),
    )
    .expect("requesting the device");
    let mut scene = Scene::off();
    scene.light.enabled = 1.0;
    scene.light.direction = [0.0, 0.0, 1.0];
    scene.light.sun = [0.3, 0.3, 0.3];
    scene.light.specular_scale = 1.0;
    scene.fog.camera = [0.0, 0.0, 100.5];
    Some(draw(&device, &queue, model, scene))
}

#[test]
fn the_ice_tunnels_mask_draws_snow_over_a_constant_ice() {
    let tunnel = |mask: u8| {
        let mut model = model(mask, true);
        model.materials[0] = Material::of(Surface::IceTunnel {
            pale: [0.23, 0.47, 0.54],
            exponent: 24.4,
            scale: 2.0,
        });
        // The ice's colour, green.
        model.materials[2] = Material::of(Surface::Constants {
            tint: [0.0, 1.0, 0.0],
            offset: 0.0,
            scale: 0.0,
        });
        model.fifth_maps = vec![None];
        sunlit(&model)
    };
    let (Some(ice), Some(snow)) = (tunnel(0), tunnel(255)) else {
        return;
    };
    assert!(
        ice[1] > ice[0].saturating_add(30) && ice[1] > ice[2].saturating_add(30),
        "a mask of 0 is the constant green ice: {ice:?}"
    );
    assert!(
        snow[0].abs_diff(snow[1]) <= 2 && snow[0] > ice[0].saturating_add(30),
        "a mask of 1 is the white snow: {snow:?}"
    );
}

#[test]
fn the_solar_walls_highlight_takes_its_fourth_map_and_its_chevrons_glow() {
    let wall = |map: [u8; 4], alpha: u8, lobe: LobeMap| {
        let mut model = model(0, true);
        model.materials[0] = Material::of(Surface::PictureAlphaEmissive {
            tint: [1.0; 3],
            specular_map: lobe,
        });
        model.textures = vec![texture("wall", [128, 64, 0, alpha])];
        model.pad_masks = vec![texture("wall normal", [128, 128, 255, 255])];
        model.wave_maps = vec![texture("wall specular", map)];
        sunlit(&model)
    };
    let (black, blue) = ([0, 0, 0, 255], [0, 0, 255, 255]);
    let glow = LobeMap::FourthSelfGlow;
    let (Some(dull), Some(shiny), Some(lit)) = (
        wall(black, 0, glow),
        wall(blue, 0, glow),
        wall(black, 255, glow),
    ) else {
        return;
    };
    assert!(
        shiny[2] > dull[2].saturating_add(20) && shiny[0].abs_diff(dull[0]) <= 2,
        "a blue map leaves a blue highlight: {dull:?} then {shiny:?}"
    );
    assert!(
        lit[0] > dull[0].saturating_add(20) && lit[2].abs_diff(dull[2]) <= 2,
        "the picture's alpha adds the picture's colour: {dull:?} then {lit:?}"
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
fn draw(device: &wgpu::Device, queue: &wgpu::Queue, model: &Model, scene: Scene) -> [u8; 4] {
    let built = mesh_render::build(
        device,
        queue,
        model,
        mesh_render::BuildOptions {
            anisotropy: Anisotropy::Off,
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
