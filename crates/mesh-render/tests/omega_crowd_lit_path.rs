//! Draws one crowd-sprite triangle through the mesh pipeline and asserts `shade.wesl` lights it
//! as `Shadowed * T * (Ambient + constantAmbientColour + sun * sat(N.L))` on a fixture needing
//! no game content.
//!
//! `omega_crowd_shadowed_ground_truth.rs` checks the real circuits build the entry; this one
//! checks the shader reads it (`mesh::rcs::psp2::crowd`): the entry's tint is `Ambient`, its
//! program lane `Shadowed`. Drop `Shadowed` from the shader and the dark pixel below goes bright.
//!
//! Skips when there is no adapter. Runs in `just test`.

use std::sync::Arc;

use oag_mesh::mesh::material::{Material, Surface};
use oag_mesh::mesh::{Bounds, DrawCall, GpuVertex, Model, ModelTexture, Texels, slots};
use oag_mesh_render::mesh_render::{self, Anisotropy, Scene, UNIFORMS_SIZE};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIZE: u32 = 64;
const ENTRY: u32 = 1 << slots::MATERIAL_SHIFT;
const GREY: [u8; 4] = [128, 128, 128, 255];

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
        texcoord2: [0.0, 0.0],
        tangent: 0,
        depth_bias: 0.0,
    }
}

fn texture(label: &str, texels: &[[u8; 4]]) -> Option<Arc<ModelTexture>> {
    Some(Arc::new(ModelTexture {
        label: label.into(),
        width: texels.len() as u32,
        height: 1,
        texels: Texels::Rgba8(texels.concat()),
        mip_count: None,
        lod_code: 0.0,
    }))
}

/// A grey sprite whose glow-table entry is `mode` with `Ambient` `ambient` and `Shadowed` `shadowed`.
fn model(program: bool, ambient: f32, shadowed: f32) -> Model {
    let vertices = vec![
        vertex([-0.9, -0.9, 0.5]),
        vertex([0.9, -0.9, 0.5]),
        vertex([0.0, 0.9, 0.5]),
    ];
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
        label: "omega crowd sprite".into(),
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
        textures: vec![texture("asphalt", &[GREY])],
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
            Surface::Crowd {
                tint: [ambient; 3],
                eye_frame: false,
                shadowed,
            }
        } else {
            Surface::Constants {
                tint: [ambient; 3],
                offset: 0.0,
                scale: 0.0,
            }
        })],
        vertices,
    }
}

#[test]
fn the_crowd_is_lit_by_shadowed_times_ambient_plus_light() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) = pollster::block_on(
        adapter.request_device(&mesh_render::device_descriptor("crowd sprite", &adapter)),
    )
    .expect("requesting the device");
    const AMBIENT_COLOUR: f32 = 0.3;
    const SUN: f32 = 0.8;
    const AMBIENT: f32 = 0.777;
    const SHADOWED: f32 = 0.121_78;
    let at = |model: &Model| {
        let mut scene = Scene::off();
        scene.light = mesh_render::Light::authored(
            [0.0, 0.0, 1.0],
            [SUN; 3],
            [AMBIENT_COLOUR; 3],
            [1.0; 3],
            [1.0; 3],
            0.0,
        );
        scene.fog.camera = [0.0, 0.0, 100.5];
        draw(&device, &queue, model, scene)
    };
    let albedo = (f32::from(GREY[0]) / 255.0).powf(2.2);
    let encode = |linear: f32| (linear.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8;

    let want = encode(albedo * SHADOWED * (AMBIENT + AMBIENT_COLOUR + SUN));
    let crowd = at(&model(true, AMBIENT, SHADOWED));
    for channel in &crowd[..3] {
        assert!(
            channel.abs_diff(want) <= 2,
            "a crowd sprite reads {crowd:?}, want {want}: Shadowed * T * (Ambient + ambient + sun)"
        );
    }
    // Without the mode the entry is inert and the generic sum, which saturates here, is drawn:
    // dropping the factor from the shader reads as this pixel.
    let generic = at(&model(false, AMBIENT, SHADOWED));
    assert!(
        generic[0] > want + 60,
        "the generic reading {generic:?} is far brighter than the crowd's {crowd:?}"
    );
    // The factor is linear in `Shadowed` and `Ambient` is a term inside the bracket.
    let double = at(&model(true, AMBIENT, 2.0 * SHADOWED));
    let want_double = encode(albedo * 2.0 * SHADOWED * (AMBIENT + AMBIENT_COLOUR + SUN));
    assert!(
        double[0].abs_diff(want_double) <= 2,
        "{double:?} want {want_double}"
    );
    let no_ambient = at(&model(true, 0.0, SHADOWED));
    let want_none = encode(albedo * SHADOWED * (AMBIENT_COLOUR + SUN));
    assert!(
        no_ambient[0].abs_diff(want_none) <= 2,
        "{no_ambient:?} want {want_none}"
    );
}

/// A crowd sprite facing away from the sun (`N0 = -z`, the sun along `+z`) with a flat normal map
/// and a tangent, its entry's `offset` `eye` (the eye frame).
fn framed_model(eye: bool) -> Model {
    let mut model = model(true, 0.0, 1.0);
    if let Surface::Crowd { eye_frame, .. } = &mut model.materials[0].surface {
        *eye_frame = eye;
    }
    // Tangent `+x`, bitangent scale `+1`: bytes `2b - 1` give `(1, 0, 0)` and `w = 255`.
    let tangent = u32::from_le_bytes([255, 128, 128, 255]);
    for vertex in &mut model.vertices {
        vertex.normal = [0.0, 0.0, -1.0];
        vertex.tangent = tangent;
    }
    // The map's `(0, 0, 1)`: every lane of the lit normal comes from the frame's third axis.
    model.pad_masks = vec![texture("normal map", &[[128, 128, 255, 255]])];
    model
}

/// The crowd programs weight the normal map's `z` lane by `eye - position`, not by the vertex
/// normal (`mesh::rcs::psp2::crowd`, `oag_rcs::gcn::third_axis_is_eye`): a figure facing away from
/// the sun is lit by it when the eye is on the sun's side, and only with the entry's eye frame.
#[test]
fn the_eye_frame_lights_a_figure_turned_away_as_if_it_faced_the_camera() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) = pollster::block_on(
        adapter.request_device(&mesh_render::device_descriptor("crowd sprite", &adapter)),
    )
    .expect("requesting the device");
    const AMBIENT_COLOUR: f32 = 0.3;
    const SUN: f32 = 0.4;
    let at = |model: &Model| {
        let mut scene = Scene::off();
        scene.light = mesh_render::Light::authored(
            [0.0, 0.0, 1.0],
            [SUN; 3],
            [AMBIENT_COLOUR; 3],
            [1.0; 3],
            [1.0; 3],
            0.0,
        );
        scene.fog.camera = [0.0, 0.0, 100.5];
        draw(&device, &queue, model, scene)
    };
    let albedo = (f32::from(GREY[0]) / 255.0).powf(2.2);
    let encode = |linear: f32| (linear.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8;
    let lit = encode(albedo * (AMBIENT_COLOUR + SUN));
    let dark = encode(albedo * AMBIENT_COLOUR);
    let eye = at(&framed_model(true));
    let normal = at(&framed_model(false));
    assert!(
        eye[0].abs_diff(lit) <= 2,
        "with the eye frame {eye:?}, want {lit}: sun-lit as turned to the camera"
    );
    assert!(
        normal[0].abs_diff(dark) <= 2,
        "without it {normal:?}, want {dark}: a figure facing away from the sun is dark"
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
