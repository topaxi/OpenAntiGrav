//! The real surfaces of the scrolled two-picture families, drawn at two clocks: each frame must
//! differ where the surface is (`docs/formats/rcsmaterial.md`, "The light strips", "The
//! waterfall" and "The second hologram"; Omega's and 2048's own programs).
//!
//! **`#[ignore]`d and never run in CI.** It needs game content; run with `just test-data`. The
//! surface's own geometry is laid flat in clip space, so the frame is its texture coordinates
//! and pictures and nothing else of the circuit. Skips when there is no adapter.

use std::path::Path;

use oag_assets::psarc::Archive;
use oag_mesh::mesh::material::Surface;
use oag_mesh::mesh::{Model, slots};
use oag_mesh_render::mesh_render::{self, Anisotropy, Scene, UNIFORMS_SIZE};

use crate::lowered::psp2;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIZE: u32 = 128;

const OMEGA: [&str; 9] = [
    "ps4/omega-eu-patch/uroot/data09.psarc",
    "ps4/omega-eu-patch/uroot/data08.psarc",
    "ps4/omega-eu-patch/uroot/data07.psarc",
    "ps4/omega-eu-patch/uroot/data05.psarc",
    "ps4/omega-eu/uroot/data00.psarc",
    "ps4/omega-eu/uroot/data01.psarc",
    "ps4/omega-eu/uroot/data02.psarc",
    "ps4/omega-eu/uroot/data03.psarc",
    "ps4/omega-eu/uroot/data04.psarc",
];
const VITA: [&str; 2] = [
    "vita/PCSF00007/dlc1/PSP2/dlc1.psarc",
    "vita/PCSF00007/base/PSP2/data.psarc",
];

fn build(archives: &[&str], entry: &str) -> Option<Model> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/extracted");
    let mut open: Vec<_> = archives
        .iter()
        .filter_map(|a| Archive::open_file(&root.join(a)).ok())
        .collect();
    if open.len() != archives.len() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {archives:?} is not extracted"
        );
        println!("skipping: not extracted");
        return None;
    }
    let mut read = |p: &str| open.iter_mut().find_map(|a| a.read_path(p).ok());
    let blob = read(entry).expect("the circuit ships");
    Some(
        psp2::build(entry, &blob, None, &mut read)
            .expect("builds")
            .0,
    )
}

/// Only the first draw of `picture` on a moving entry, its own vertices laid flat in clip space.
fn surface_alone(mut model: Model, picture: &str) -> Model {
    let draw = model
        .draws
        .iter()
        .chain(&model.alpha_tested_draws)
        .chain(&model.transparent_draws)
        .find(|d| {
            let label = d
                .texture
                .and_then(|t| model.textures.get(t)?.as_ref().map(|t| t.label.clone()));
            let vertex = &model.vertices[model.indices[d.range.start as usize] as usize];
            let moving = slots::material_index(vertex.slots)
                .checked_sub(1)
                .and_then(|i| model.materials.get(i as usize))
                .is_some_and(|m| {
                    matches!(
                        m.surface,
                        Surface::TwoScroll { .. } | Surface::EmissiveAdd { .. }
                    )
                });
            moving && label.is_some_and(|l| l.contains(picture))
        })
        .cloned()
        .unwrap_or_else(|| panic!("no moving draw of {picture}"));
    let indices: Vec<u32> =
        model.indices[draw.range.start as usize..draw.range.end as usize].to_vec();
    // The two axes the surface spreads over most.
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for &i in &indices {
        for k in 0..3 {
            lo[k] = lo[k].min(model.vertices[i as usize].position[k]);
            hi[k] = hi[k].max(model.vertices[i as usize].position[k]);
        }
    }
    let mut axes = [0, 1, 2];
    axes.sort_by(|&a, &b| (hi[b] - lo[b]).total_cmp(&(hi[a] - lo[a])));
    let (x, y) = (axes[0], axes[1]);
    for v in &mut model.vertices {
        let at = |k: usize| (v.position[k] - lo[k]) / (hi[k] - lo[k]).max(1e-6) * 1.8 - 0.9;
        v.position = [at(x), at(y), 0.5];
        v.normal = [0.0, 0.0, 1.0];
    }
    let t = draw.texture.expect("a picture");
    let one = |maps: &oag_mesh::mesh::TextureSlots| vec![maps.get(t).cloned().flatten()];
    model.textures = one(&model.textures);
    model.lightmaps = one(&model.lightmaps);
    model.pad_masks = one(&model.pad_masks);
    let mut draw = draw;
    draw.range = 0..u32::try_from(indices.len()).expect("few");
    draw.texture = Some(0);
    draw.culled = false;
    draw.bounds = oag_mesh::mesh::Bounds {
        centre: [0.0, 0.0, 0.5],
        radius: 2.0,
    };
    model.indices = indices;
    model.draws = Vec::new();
    model.alpha_tested_draws = Vec::new();
    model.transparent_draws = vec![draw];
    model.centre = [0.0, 0.0, 0.5];
    model.radius = 2.0;
    model
}

/// How many covered pixels of `model` change between clock 0 and a quarter second on.
fn changed(model: &Model) -> Option<usize> {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return None;
    };
    let (device, queue) = pollster::block_on(
        adapter.request_device(&mesh_render::device_descriptor("two taps", &adapter)),
    )
    .expect("requesting the device");
    let at = |seconds: f32| {
        let mut scene = Scene::off();
        scene.light.enabled = 1.0;
        scene.light.direction = [0.0, 0.0, 1.0];
        scene.light.sun = [0.6; 3];
        scene.light.ambient = [0.4; 3];
        scene.fog.camera = [0.0, 0.0, 100.5];
        scene.time = [seconds; 4];
        draw(&device, &queue, model, scene)
    };
    let (start, later) = (at(0.0), at(0.25));
    Some(
        start
            .chunks(4)
            .zip(later.chunks(4))
            .filter(|(a, b)| a.iter().zip(b.iter()).any(|(a, b)| a.abs_diff(*b) > 8))
            .count(),
    )
}

fn moves(archives: &[&str], entry: &str, picture: &str) {
    let Some(model) = build(archives, entry) else {
        return;
    };
    if let Some(changed) = changed(&surface_alone(model, picture)) {
        assert!(changed > 16, "{entry} {picture}: {changed} pixels changed");
    }
}

#[test]
#[ignore = "needs data/extracted/ps4/omega-eu and omega-eu-patch"]
fn omegas_light_strips_change_with_the_clock() {
    moves(
        &OMEGA,
        "data/environments/amphiseum/track.final.rcsmodel",
        "dc_lightspage",
    );
}

#[test]
#[ignore = "needs data/extracted/ps4/omega-eu and omega-eu-patch"]
fn omegas_second_hologram_changes_with_the_clock() {
    moves(
        &OMEGA,
        "data/environments/amphiseum/track.final.rcsmodel",
        "advert_a",
    );
}

#[test]
#[ignore = "needs data/extracted/ps4/omega-eu and omega-eu-patch"]
fn omegas_falls_change_with_the_clock() {
    moves(
        &OMEGA,
        "data/environments/01_vineta_k/track.final.rcsmodel",
        "and_waterfoam_blend",
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_dlc_falls_change_with_the_clock() {
    moves(
        &VITA,
        "data/art/published/DLC1/environments/Vineta_K/track.rcsmodel",
        "and_waterfoam_blend",
    );
}

fn draw(device: &wgpu::Device, queue: &wgpu::Queue, model: &Model, scene: Scene) -> Vec<u8> {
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
