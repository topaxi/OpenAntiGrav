//! Draws one white triangle on `Program::VitaTintedEmissive` through the mesh pipeline and
//! asserts `shade.wesl` multiplies the picture by the entry's tint (`docs/formats/2048-material-params.md`,
//! "The etched glass floor"), on a fixture needing no game content.
//!
//! The model is built as a circuit is (`prepass`), so `program_codes` holds only the entry's own
//! code, 42, which shares bit 31 with every code from 31 up: with the old mask arithmetic the
//! test for code 42 read bit 10 and the multiplier never fired (so too road program 40 and
//! specular-power program 41, which read bit 8 and bit 9).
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
        texcoord: [0.5, 0.5],
        lightmap_texcoord: [0.5, 0.5],
        lit: 1.0,
        anim: 0,
        xform: 0,
        sun_mask: 1.0,
        slots: slots::DEFAULT | ENTRY | slots::NO_AMBIENT | slots::NO_SUN,
        specular_exponent: oag_mesh::mesh::DEFAULT_SPECULAR_EXPONENT,
        glow: 0.0,
        texcoord2: [0.0, 0.0],
        tangent: 0,
        depth_bias: 0.0,
    }
}

pub fn model(tint: [f32; 3]) -> Model {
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
        label: "2048 etched glass".into(),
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
            label: "white".into(),
            width: 1,
            height: 1,
            texels: Texels::Rgba8(vec![255; 4]),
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
        materials: vec![Material::of(Surface::VitaTintedEmissive {
            tint,
            per_vertex: false,
        })],
        vertices,
    }
}

#[test]
fn the_picture_is_multiplied_by_the_entrys_tint_and_takes_no_light() {
    let Some(draw) = drawer() else {
        return;
    };
    let at = |tint: [f32; 3]| {
        let mut scene = Scene::off();
        scene.light.enabled = 1.0;
        scene.light.direction = [0.0, 0.0, 1.0];
        scene.light.sun = [0.6, 0.6, 0.6];
        scene.fog.camera = [0.0, 0.0, 100.5];
        draw(&model(tint), scene)
    };
    let white = at([1.0, 1.0, 1.0]);
    let teal = at([0.25, 1.0, 1.0]);
    assert!(
        white[1] > 100,
        "an unlit white picture is bright: {white:?}"
    );
    assert_eq!(
        white[0], white[1],
        "a white tint changes nothing: {white:?}"
    );
    assert_eq!(teal[1], white[1], "the other channels keep their value");
    assert!(
        u32::from(teal[0]) * 100 < u32::from(white[0]) * 70,
        "the red channel is cut by the tint: {teal:?} against {white:?}"
    );
}

/// Omega's glowing edge weighs the same picture by its own alpha, so it is black where the
/// alpha is, whatever the tint.
#[test]
fn a_glowing_edge_is_weighed_by_the_pictures_alpha() {
    let Some(draw) = drawer() else {
        return;
    };
    let at = |alpha: u8, surface: Surface| {
        let mut scene = Scene::off();
        scene.light.enabled = 1.0;
        scene.fog.camera = [0.0, 0.0, 100.5];
        let mut edge = model([1.0; 3]);
        edge.materials = vec![Material::of(surface)];
        // Opaque, as the circuit's are: a blended draw would weigh the picture a second time.
        edge.draws = std::mem::take(&mut edge.transparent_draws);
        edge.draws[0].writes_depth = true;
        edge.textures = vec![Some(Arc::new(ModelTexture {
            label: "edge".into(),
            width: 1,
            height: 1,
            texels: Texels::Rgba8(vec![255, 255, 255, alpha]),
            mip_count: None,
            lod_code: 0.0,
        }))];
        draw(&edge, scene)
    };
    let glow = |alpha| at(alpha, Surface::AlphaGlow { tint: [1.0; 3] });
    let plain = |tint| {
        at(
            255,
            Surface::VitaTintedEmissive {
                tint,
                per_vertex: false,
            },
        )
    };
    assert_eq!(glow(0)[..3], [0; 3], "no alpha, no light");
    assert_eq!(glow(255)[..3], plain([1.0; 3])[..3]);
    // The weight multiplies once, as the same number on the tint does.
    assert_eq!(glow(51)[..3], plain([0.2; 3])[..3]);
}

/// The one-pair sign's entry takes its tint from the vertex's colour lane, not from the row.
#[test]
fn a_per_vertex_entry_multiplies_the_picture_by_the_vertex_colour() {
    let Some(draw) = drawer() else {
        return;
    };
    let at = |colour: [f32; 3]| {
        let mut scene = Scene::off();
        scene.light.enabled = 1.0;
        scene.light.direction = [0.0, 0.0, 1.0];
        scene.light.sun = [0.6, 0.6, 0.6];
        scene.fog.camera = [0.0, 0.0, 100.5];
        let mut sign = model([1.0; 3]);
        sign.materials = vec![Material::of(Surface::VitaTintedEmissive {
            tint: [1.0; 3],
            per_vertex: true,
        })];
        for v in &mut sign.vertices {
            v.colour = [colour[0], colour[1], colour[2], 1.0];
        }
        draw(&sign, scene)
    };
    let white = at([1.0; 3]);
    let green = at([0.0, 1.0, 0.0]);
    assert!(
        white[0] > 100 && green[1] == white[1],
        "{white:?} {green:?}"
    );
    assert!(green[0] < 8 && green[2] < 8, "{green:?}");

    // A fraction is applied once, exactly as the same value authored on the row is.
    let mut row = model([1.0, 0.443, 1.0]);
    row.vertices = model([1.0; 3]).vertices;
    let mut scene = Scene::off();
    scene.light.enabled = 1.0;
    scene.fog.camera = [0.0, 0.0, 100.5];
    let by_row = draw(&row, scene);
    let by_vertex = at([1.0, 0.443, 1.0]);
    assert!(by_vertex[1] < white[1], "{by_vertex:?} {white:?}");
    assert_eq!(by_vertex, by_row);
}

/// A draw of a model under a scene on the test adapter, or `None` where there is none.
pub fn drawer() -> Option<impl Fn(&Model, Scene) -> [u8; 4]> {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return None;
    };
    let (device, queue) = pollster::block_on(
        adapter.request_device(&mesh_render::device_descriptor("vita emistint", &adapter)),
    )
    .expect("requesting the device");
    Some(move |model: &Model, scene| draw(&device, &queue, model, scene))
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
        pass.set_pipeline(if model.draws.is_empty() {
            &built.blend_pipeline[0]
        } else {
            &built.pipeline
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

    queue.submit(Some(encoder.finish()));
    let mapped = crate::readback::level(device, queue, &colour, 0);
    // Dead centre of the triangle.
    let at = (((SIZE / 2) * SIZE + SIZE / 2) * 4) as usize;
    [mapped[at], mapped[at + 1], mapped[at + 2], mapped[at + 3]]
}
