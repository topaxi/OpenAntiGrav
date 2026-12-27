//! Draws one `tarmac_markings_dirt_markingsnormal_emis` road triangle through the mesh pipeline
//! and asserts `shade.wesl` lays the dirt and then the markings over the diffuse, each by its
//! own alpha, on a fixture needing no game content.
//!
//! `omega_tarmac_markings_ground_truth.rs` checks the real arena builds the entry, the two
//! bindings and the two coordinate pairs; this one checks the shader reads them
//! (`mesh::rcs::psp2::tarmac`): the dirt picture (sixth binding) is sampled at `colour.xy`, the
//! markings (fifth) at `texcoord2`.
//!
//! Skips when there is no adapter. Runs in `just test`.

use std::sync::Arc;

use oag_mesh::mesh::material::{Material, Surface};
use oag_mesh::mesh::{Bounds, DrawCall, GpuVertex, Model, ModelTexture, Texels, slots};
use oag_mesh_render::mesh_render::{self, Anisotropy, Light, Scene, UNIFORMS_SIZE};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIZE: u32 = 64;
const ENTRY: u32 = 1 << slots::MATERIAL_SHIFT;
const GREY: [u8; 4] = [128, 128, 128, 255];

/// `dirt_uv` rides `colour.xy`, `markings_uv` rides `texcoord2`.
fn vertex(position: [f32; 3], dirt_uv: [f32; 2], markings_uv: [f32; 2]) -> GpuVertex {
    GpuVertex {
        quake: 0.0,
        position,
        normal: [0.0, 0.0, 1.0],
        colour: [dirt_uv[0], dirt_uv[1], 1.0, 1.0],
        texcoord: [0.5, 0.5],
        lightmap_texcoord: [0.5, 0.5],
        lit: 1.0,
        anim: 0,
        xform: 0,
        sun_mask: 1.0,
        slots: slots::DEFAULT | ENTRY,
        specular_exponent: oag_mesh::mesh::DEFAULT_SPECULAR_EXPONENT,
        glow: 0.0,
        texcoord2: markings_uv,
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

/// A road of grey asphalt with `markings` on the fifth binding and `dirt` on the sixth, the
/// vertices carrying `dirt_u` in `colour.x` and `markings_u` in `texcoord2.x`.
fn model(
    program: bool,
    markings: &[[u8; 4]],
    dirt: &[[u8; 4]],
    markings_u: f32,
    dirt_u: f32,
) -> Model {
    let vertices = vec![
        vertex([-0.9, -0.9, 0.5], [dirt_u, 0.5], [markings_u, 0.5]),
        vertex([0.9, -0.9, 0.5], [dirt_u, 0.5], [markings_u, 0.5]),
        vertex([0.0, 0.9, 0.5], [dirt_u, 0.5], [markings_u, 0.5]),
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
        label: "omega tarmac road".into(),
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
        fifth_maps: vec![texture("markings", markings)],
        sixth_maps: vec![texture("dirt", dirt)],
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
            Surface::Tarmac {
                emissive_picture: false,
                dirt_weight: 1.0,
                specular_power: 0.0,
            }
        } else {
            Surface::Constants {
                tint: [0.0, 1.0, 0.0],
                offset: 0.0,
                scale: 0.0,
            }
        })],
        vertices,
    }
}

#[test]
fn dirt_then_markings_are_laid_over_the_diffuse_by_their_own_alpha() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) = pollster::block_on(
        adapter.request_device(&mesh_render::device_descriptor("tarmac road", &adapter)),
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
    let red = [255, 0, 0, 255];
    let green = [0, 255, 0, 255];
    let blue = [0, 0, 255, 255];
    let clear = [0, 0, 0, 0];
    let road = |markings: &[[u8; 4]], dirt: &[[u8; 4]], mu: f32, du: f32| {
        at(&model(true, markings, dirt, mu, du))
    };
    let asphalt = road(&[clear], &[clear], 0.5, 0.5);
    assert!(
        (asphalt[0] as i32 - asphalt[2] as i32).abs() < 4 && asphalt[0] > 24,
        "transparent layers leave the grey asphalt: {asphalt:?}"
    );
    let dirty = road(&[clear], &[red], 0.5, 0.5);
    assert!(
        dirty[0] > 24 && dirty[1] < 8 && dirty[2] < 8,
        "an opaque dirt texel replaces the asphalt: {dirty:?}"
    );
    let marked = road(&[blue], &[red], 0.5, 0.5);
    assert!(
        marked[2] > 24 && marked[0] < 8 && marked[1] < 8,
        "an opaque markings texel lies over the dirt: {marked:?}"
    );
    // Each layer is sampled at its own pair: `colour.x` for the dirt, `texcoord2.x` for the
    // markings. Two texels apart, a quarter and three quarters across.
    let dirt_second = road(&[clear], &[red, green], 0.5, 0.75);
    assert!(
        dirt_second[1] > 24 && dirt_second[0] < 8,
        "dirt reads the second texel at colour.x = 0.75: {dirt_second:?}"
    );
    let markings_second = road(&[red, green], &[clear], 0.75, 0.5);
    assert!(
        markings_second[1] > 24 && markings_second[0] < 8,
        "markings read the second texel at texcoord2.x = 0.75: {markings_second:?}"
    );
    // The entry's tint `y` is the dirt switch: at 0 the dirt is not drawn, the markings still are.
    let mut no_dirt = model(true, &[clear], &[red], 0.5, 0.5);
    no_dirt.materials[0].surface = Surface::Tarmac {
        emissive_picture: false,
        dirt_weight: 0.0,
        specular_power: 0.0,
    };
    assert_eq!(at(&no_dirt), asphalt, "a dirt weight of 0 draws no dirt");
    let mut marks_only = model(true, &[blue], &[red], 0.5, 0.5);
    marks_only.materials[0].surface = Surface::Tarmac {
        emissive_picture: false,
        dirt_weight: 0.0,
        specular_power: 0.0,
    };
    let kept = at(&marks_only);
    assert!(
        kept[2] > 24 && kept[0] < 8,
        "the markings stay on: {kept:?}"
    );
    // The fourth binding is the road's `EmissiveTexture`, added after the light.
    let mut glowing = model(true, &[clear], &[clear], 0.5, 0.5);
    glowing.wave_maps = vec![texture("emissive", &[blue])];
    glowing.materials[0].surface = Surface::Tarmac {
        emissive_picture: true,
        dirt_weight: 1.0,
        specular_power: 0.0,
    };
    let glow = at(&glowing);
    assert!(
        glow[2] > asphalt[2] + 24 && glow[0] <= asphalt[0] + 2,
        "the emissive picture is added: {glow:?} against {asphalt:?}"
    );
    // Without the mode the entry is inert: neither picture is read, whatever they hold.
    let plain = at(&model(false, &[blue], &[red], 0.5, 0.5));
    assert_eq!(
        plain, asphalt,
        "an entry that is not the mode draws no layers"
    );
}

/// A lightmapped tarmac road under no sun: the prelit term alone, times the shadow-light factor
/// `0.75 + 0.25 sat(N.SL) + scale sat(R.SL)^power` where the rig carries one
/// (`docs/ghidra/functions/ps4-omega-eu/lightmap-prelit.md`). `N` and `R` are the model's
/// `+z` normal and the camera's reflection, so `SL` along `x` is the factor's `0.75` floor and
/// `SL` along `z` is `0.75 + 0.25 + scale`.
#[test]
fn the_shadow_light_factor_scales_the_prelit_term() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) = pollster::block_on(
        adapter.request_device(&mesh_render::device_descriptor("tarmac road", &adapter)),
    )
    .expect("requesting the device");
    let clear = [0, 0, 0, 0];
    let mut road = model(true, &[clear], &[clear], 0.5, 0.5);
    road.lightmaps = vec![texture("atlas", &[[128, 128, 128, 255]])];
    for v in &mut road.vertices {
        v.slots |= slots::SECOND_IS_LIGHTMAP;
    }
    let at = |light: Light| {
        let mut scene = Scene::off();
        scene.light = light.with_nova_prelit(1.0, 0.0, 1.0);
        scene.fog.camera = [0.0, 0.0, 100.5];
        draw(&device, &queue, &road, scene)
    };
    let rig = || Light::authored([0.0, 0.0, 1.0], [0.0; 3], [0.0; 3], [1.0; 3], [1.0; 3], 0.0);
    let plain = at(rig());
    assert!(plain[0] > 16, "the prelit term lights the road: {plain:?}");
    let floor = at(rig().with_shadow_light([1.0, 0.0, 0.0], 10.0, 1.0));
    assert!(
        floor[0] + 6 < plain[0],
        "a shadow light edge-on to the road leaves 0.75 of the prelit term: {floor:?} against {plain:?}"
    );
    let lobe = at(rig().with_shadow_light([0.0, 0.0, 1.0], 1.0, 1.0));
    assert!(
        lobe[0] > plain[0] + 20,
        "a shadow light along the reflection adds its lobe: {lobe:?} against {plain:?}"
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

/// 2048's decal road adds `sun_specular * (D.a + Decal.a) * sat(R.L)^SpecPower` where its row
/// carries a `SpecPower`: head on, the lobe is at its peak.
#[test]
fn a_decal_road_row_with_a_spec_power_adds_the_suns_highlight() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) = pollster::block_on(
        adapter.request_device(&mesh_render::device_descriptor("tarmac road", &adapter)),
    )
    .expect("requesting the device");
    let lit = |specular_power: f32| {
        let mut road = model(true, &[[0, 0, 0, 0]], &[[0, 0, 0, 0]], 0.5, 0.5);
        road.materials[0].surface = Surface::Tarmac {
            emissive_picture: false,
            dirt_weight: 0.0,
            specular_power,
        };
        let mut scene = Scene::off();
        scene.light.enabled = 1.0;
        scene.light.direction = [0.0, 0.0, 1.0];
        scene.light.sun = [0.2, 0.2, 0.2];
        scene.light.sun_specular = [0.0, 0.0, 0.8, 0.0];
        scene.fog.camera = [0.0, 0.0, 100.5];
        draw(&device, &queue, &road, scene)
    };
    let (matte, glint) = (lit(0.0), lit(50.0));
    assert!(
        glint[2] > matte[2] + 24 && glint[0] <= matte[0] + 2,
        "the blue sun highlight is added: {glint:?} against {matte:?}"
    );
}
