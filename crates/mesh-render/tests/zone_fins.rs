//! A 2048 Zone fin (`ZoneFin2048`, `docs/rendering/2048-zone-growing.md`, "The fins") added to
//! the frame through the additive pipeline: nothing at rest, and its height ramp times the
//! front's tent where a front passes. Reverting the `zone_fin` wiring (the vertex's marker test,
//! the lift and the fragment's `(y * b)^2`) leaves the fin drawn at its full colour at rest, which
//! the first assertion refuses.
//!
//! Skips when there is no adapter, like `zone_recolour.rs`.

use std::sync::Arc;

use oag_mesh::mesh::rcs::psp2::zone_tags::ZONE_FIN_LANE;
use oag_mesh::mesh::{Bounds, DrawCall, GpuVertex, Model, ModelTexture, Texels, slots};
use oag_mesh_render::mesh_render::{self, Anisotropy, Scene, UNIFORMS_SIZE, zone};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIZE: u32 = 64;

/// A device to draw on, or `None` with a printed reason where there is no adapter.
fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return None;
    };
    let request = adapter.request_device(&wgpu::DeviceDescriptor::default());
    Some(pollster::block_on(request).expect("requesting the device"))
}

fn vertex(position: [f32; 3], lit: f32) -> GpuVertex {
    GpuVertex {
        quake: 0.0,
        position,
        normal: [0.0, 0.0, 1.0],
        colour: [1.0, 1.0, 1.0, 1.0],
        texcoord: [0.0, 0.0],
        lightmap_texcoord: [0.0, 0.0],
        // `1.0` takes the authored path, which shades in linear light; `0.0`
        // takes the stand-in path, which is gamma throughout.
        lit,
        anim: 0,
        xform: 0,
        sun_mask: 1.0,
        // **Emissive**, so `authored` is exactly `vec3(1.0)` and the specular
        // is switched off: the light rig is then the identity and the pixel
        // measures the Zone term and the sRGB round trip alone. That is the
        // material's own declaration in the original too - a program fed
        // neither a constant ambient nor a directional light.
        slots: slots::DEFAULT | slots::EMISSIVE,
        specular_exponent: oag_mesh::mesh::DEFAULT_SPECULAR_EXPONENT,
        glow: 0.0,
        texcoord2: [0.0, 0.0],
        tangent: 0,
        depth_bias: 0.0,
    }
}

fn model(albedo: Arc<ModelTexture>, lit: f32) -> Model {
    Model {
        airbrakes: [None, None],
        node_vertex_ranges: Vec::new(),
        pad_bars: Vec::new(),
        lod_groups: Default::default(),
        sun_occlusion_chunks: Vec::new(),
        skin_binds: Vec::new(),
        label: "zone recolour test quad".into(),
        indices: vec![0, 1, 2],
        draws: vec![DrawCall {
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
        textures: vec![Some(albedo)],
        lightmaps: vec![None],
        pad_masks: Vec::new(),
        wave_maps: Vec::new(),
        fifth_maps: Vec::new(),
        sixth_maps: Vec::new(),
        material_slots: Vec::new(),
        material_specular_exponent: Vec::new(),
        material_glow: Vec::new(),
        material_colour_factor: Vec::new(),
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
        emissive: Vec::new(),
        vertices: vec![
            vertex([-0.9, -0.9, 0.5], lit),
            vertex([0.9, -0.9, 0.5], lit),
            vertex([0.0, 0.9, 0.5], lit),
        ],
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

/// Identity camera and model, so clip space is model space.
/// `scale` grows the model into world space and the view-projection shrinks it
/// back, so the frame is the same and only world distances change.
fn uniforms(scale: f32) -> Vec<u8> {
    let diagonal = |d: f32| -> [[f32; 4]; 4] {
        [
            [d, 0.0, 0.0, 0.0],
            [0.0, d, 0.0, 0.0],
            [0.0, 0.0, d, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]
    };
    let identity = diagonal(1.0);
    let mut bytes = Vec::new();
    bytes.extend_from_slice(bytemuck::cast_slice(&diagonal(1.0 / scale))); // view_projection
    bytes.extend_from_slice(bytemuck::cast_slice(&diagonal(scale))); // model
    bytes.extend_from_slice(&[0u8; 32]); // the four pad floats, then the environment-probe layer and its padding
    bytes.extend_from_slice(&[0u8; 32]); // hull point lights
    bytes.extend_from_slice(bytemuck::cast_slice(&identity)); // prev_mvp
    assert_eq!(bytes.len() as u64, UNIFORMS_SIZE);
    bytes
}

/// Draws the fin once into a `SIZE`x`SIZE` target through the additive pipeline.
fn draw_fin_frame(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    model: &Model,
    stage: &zone::StageArt,
    scene: Scene,
    world_scale: f32,
) -> Vec<u8> {
    let built = mesh_render::build(
        device,
        queue,
        model,
        mesh_render::BuildOptions {
            anisotropy: Anisotropy::Off,
            zone: stage,
            receives_shadow: mesh_render::ShadowReceiver::Never,
            // No Zone stage, shadow map or shadow receiver: this draws one model against nothing.
            ..mesh_render::BuildOptions::new(FORMAT)
        },
    )
    .expect("building the mesh pipeline");
    queue.write_buffer(&built.fog_buffer, 0, bytemuck::bytes_of(&scene));

    let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("zone uniforms"),
        size: UNIFORMS_SIZE,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&uniform_buffer, 0, &uniforms(world_scale));
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("zone uniforms"),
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
            label: Some("zone"),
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
        pass.set_pipeline(&built.additive_pipeline[0]);
        pass.set_bind_group(0, &bind_group, &[0]);
        // Slot 1: the model's own first texture. Slot 0 is `build`'s white 1x1.
        pass.set_bind_group(1, &built.texture_binds[1], &[]);
        pass.set_bind_group(2, &built.fog_bind, &[0]);
        pass.set_bind_group(3, &built.anim_bind, &[]);
        pass.set_vertex_buffer(0, built.geometry.sole().slice(..));
        pass.set_index_buffer(built.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..3, 0, 0..1);
    }

    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("zone readback"),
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

/// A fin quad whose three vertices carry the height ramp `ramp`, as the loader marks them.
fn fin(ramp: f32) -> Model {
    let mut fin = model(texture("white", [255, 255, 255, 255]), 0.0);
    for v in &mut fin.vertices {
        v.texcoord2 = [0.0, ZONE_FIN_LANE + ramp];
    }
    let draw = fin.draws.remove(0);
    fin.transparent_draws.push(DrawCall {
        blend: Some(oag_vex::vex::BlendClass::Additive),
        ..draw
    });
    fin
}

/// The centre texel of a frame with `front` as `Zone::fin` and the eye 100.5 units from the quad.
fn pixel(ramp: f32, front: [f32; 4]) -> [u8; 4] {
    let Some((device, queue)) = gpu() else {
        return [0; 4];
    };
    let art = zone::StageArt {
        track: None,
        track_outer: None,
        scene: None,
        scene_outer: None,
    };
    let mut scene = Scene::off();
    scene.fog.camera = [0.0, 0.0, 100.5];
    scene.zone.fin = front;
    let frame = draw_fin_frame(&device, &queue, &fin(ramp), &art, scene, 1.0);
    let at = (((SIZE / 2) * SIZE + SIZE / 2) * 4) as usize;
    [frame[at], frame[at + 1], frame[at + 2], frame[at + 3]]
}

/// **A fin draws nothing at rest and its height ramp times the front's tent at a front.** Rest is
/// no amplitude and a radius far off; a front at the quad's own distance (100) is `b = 1`, so a
/// ramp of 1 is `(y * b)^2 = 1`, a ramp of a half a quarter of it, and a front 100 units off
/// (the tent's width) is `b = 0` again.
#[test]
fn a_2048_fin_draws_only_where_the_front_passes() {
    if gpu().is_none() {
        return;
    }
    let rest = [0.0, -1.0e6, 0.01, 0.005];
    let at_front = [1.0, 100.0, 0.01, 0.005];
    let past_front = [1.0, 200.0, 0.01, 0.005];
    assert_eq!(
        &pixel(1.0, rest)[..3],
        &[0, 0, 0],
        "a fin at rest adds nothing"
    );
    let lit = pixel(1.0, at_front);
    assert!(lit[..3].iter().all(|&c| c > 100), "{lit:?}");
    let half = pixel(0.5, at_front);
    assert!(
        half[0] > 0 && half[0] < lit[0],
        "a half ramp is dimmer: {half:?} against {lit:?}"
    );
    assert_eq!(
        &pixel(1.0, past_front)[..3],
        &[0, 0, 0],
        "a fin past the front adds nothing"
    );
}
