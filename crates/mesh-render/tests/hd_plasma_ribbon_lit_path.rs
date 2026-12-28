//! Draws one `cf_plasma_glow2` ribbon surface through the mesh pipeline and asserts `shade.wesl`
//! runs the program (`mesh::rcs::plasma_ribbon`), on a fixture needing no game content: the
//! picture is read at `v + rate * time + n`, `n` its own alpha at `(u, k v)`, plus the view term
//! (`docs/formats/rcsmaterial.md`, "The Anulpha tower's ribbons").
//!
//! `hd_vertex_scroll_ground_truth` checks the real Anulpha slots build the entry from the
//! programs' own literals.
//!
//! Skips when there is no adapter. Runs in `just test`.

use std::sync::Arc;

use oag_mesh::mesh::material::{Material, Surface};
use oag_mesh::mesh::{Bounds, DrawCall, GpuVertex, Model, ModelTexture, Texels, slots};
use oag_mesh_render::mesh_render::{self, Anisotropy, Scene, UNIFORMS_SIZE};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIZE: u32 = 64;
const ENTRY: u32 = 1 << slots::MATERIAL_SHIFT;

fn vertex(position: [f32; 3], normal: [f32; 3]) -> GpuVertex {
    GpuVertex {
        quake: 0.0,
        position,
        normal,
        colour: [1.0, 1.0, 1.0, 1.0],
        // The centre of the second row of a four-row picture.
        texcoord: [0.5, 0.375],
        lightmap_texcoord: [0.5, 0.5],
        lit: 1.0,
        anim: 0,
        xform: 0,
        sun_mask: 1.0,
        slots: slots::DEFAULT | slots::EMISSIVE | ENTRY,
        specular_exponent: oag_mesh::mesh::DEFAULT_SPECULAR_EXPONENT,
        glow: 0.0,
        texcoord2: [0.5, 0.5],
        tangent: 0,
        depth_bias: 0.0,
    }
}

/// Four rows: a noise row (alpha 0.25, black) under which the warp reads, then red, green, blue.
fn picture() -> Option<Arc<ModelTexture>> {
    Some(Arc::new(ModelTexture {
        label: "ribbon rows".into(),
        width: 1,
        height: 4,
        texels: Texels::Rgba8(
            [
                [0, 0, 0, 64],
                [255, 0, 0, 255],
                [0, 255, 0, 255],
                [0, 0, 255, 255],
            ]
            .concat(),
        ),
        mip_count: Some(1),
        lod_code: 0.0,
    }))
}

fn model(program: bool, tint: [f32; 3], normal: [f32; 3]) -> Model {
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
        label: "ribbon quad".into(),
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
        textures: vec![picture()],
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
        centre: [0.0, 0.0, 0.5],
        radius: 2.0,
        mesh_count: 1,
        anim_tracks: Vec::new(),
        anim_nodes: Vec::new(),
        materials: vec![Material::of(if program {
            Surface::PlasmaRibbon {
                tint,
                noise_scale: 0.3,
                rate: -1.0,
                threshold: 0.75,
            }
        } else {
            Surface::Constants {
                tint,
                offset: 0.3,
                scale: -1.0,
            }
        })],
        vertices: vec![
            vertex([-0.9, -0.9, 0.5], normal),
            vertex([0.9, -0.9, 0.5], normal),
            vertex([0.0, 0.9, 0.5], normal),
        ],
    }
}

#[test]
fn the_picture_is_warped_by_its_alpha_scrolled_by_the_clock_and_rimmed_by_the_view() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) = pollster::block_on(
        adapter.request_device(&mesh_render::device_descriptor("plasma ribbon", &adapter)),
    )
    .expect("requesting the device");
    let at = |model: &Model, seconds: f32| {
        let mut scene = Scene::off();
        scene.light.enabled = 1.0;
        scene.light.direction = [0.0, 0.0, 1.0];
        scene.fog.camera = [0.0, 0.0, 100.5];
        scene.time = [seconds; 4];
        draw(&device, &queue, model, scene, Pass::Blend)
    };
    let none = [0.0; 3];
    let head_on = [0.0, 0.0, 1.0];
    // Filtering at a row centre may bleed a little of a neighbouring row in.
    let dominates = |c: [u8; 4], channel: usize| {
        c[channel] > 128 && (0..3).all(|n| n == channel || c[n] < c[channel] / 3)
    };
    let green = |c: [u8; 4]| dominates(c, 1);
    let red = |c: [u8; 4]| dominates(c, 0);

    // Without the mode the entry is inert: the vertex's own row, red, whatever the clock says.
    for seconds in [0.0, 0.25] {
        let plain = at(&model(false, none, head_on), seconds);
        assert!(red(plain), "not the mode, {seconds} s: {plain:?}");
    }
    // The noise (alpha 0.25) pushes the read one row down at time 0.
    let ribbon = model(true, none, head_on);
    let start = at(&ribbon, 0.0);
    assert!(green(start), "the alpha warps the read: {start:?}");
    // A quarter second at rate -1 takes it back one row.
    let later = at(&ribbon, 0.25);
    assert!(red(later), "the clock scrolls v: {later:?}");

    // The view term adds the tint where the surface faces the eye, and nothing edge-on.
    let tint = [0.0, 0.0, 0.5];
    let facing = at(&model(true, tint, head_on), 0.25);
    assert!(
        facing[2] > 64 && facing[0] > 64,
        "the tint is added over the picture: {facing:?}"
    );
    let edge = at(&model(true, tint, [0.8, 0.0, 0.6]), 0.25);
    assert!(edge[2] < 8, "N.V of 0.6 is under the gate: {edge:?}");

    // A Zone frame runs the material's Zone variant instead: neither the scroll nor the view term.
    let zone = |model: &Model, seconds: f32| {
        let mut scene = Scene::off();
        scene.light.enabled = 1.0;
        scene.light.direction = [0.0, 0.0, 1.0];
        scene.fog.camera = [0.0, 0.0, 100.5];
        scene.time = [seconds; 4];
        scene.zone.enabled = 1.0;
        // The arena shape keeps the surface's own picture under the grade.
        scene.zone.shape[0] = 1.0;
        draw(&device, &queue, model, scene, Pass::Blend)
    };
    assert_eq!(
        zone(&model(true, tint, head_on), 0.25),
        zone(&model(false, tint, head_on), 0.25),
        "a Zone frame draws the surface as if the entry had no mode"
    );
    assert_eq!(
        zone(&model(true, tint, head_on), 0.0),
        zone(&model(true, none, head_on), 0.0),
        "a Zone frame adds no view term"
    );
}

/// Identity camera and model, so clip space is model space.
pub(crate) fn uniforms() -> Vec<u8> {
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

/// The pipeline a lit-path test draws its triangle through.
#[derive(Clone, Copy)]
pub(crate) enum Pass {
    Blend,
    Opaque,
    AlphaTest,
}

/// Draws the model once into a `SIZE`x`SIZE` target and reads the centre back.
pub(crate) fn draw(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    model: &Model,
    scene: Scene,
    through: Pass,
) -> [u8; 4] {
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
        pass.set_pipeline(match through {
            Pass::Blend => &built.blend_pipeline[0],
            Pass::Opaque => &built.pipeline,
            Pass::AlphaTest => &built.alpha_test_pipeline,
        });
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
