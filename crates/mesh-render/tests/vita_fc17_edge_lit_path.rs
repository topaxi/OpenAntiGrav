//! 2048's blended `fc17` water edge through the mesh pipeline: `shade.wesl` takes the alpha chain
//! of its fragment program (`docs/rendering/water.md`, "2048 (Vita)", `@27` to `@29`) on a fixture
//! needing no game content.
//!
//! `alpha = vc.y * (Opacity - x) + x`, `x = a * vc.x`: `a` the normal map's alpha, `vc` the
//! vertex's `VertexColour1.xy` (the second coordinate pair), `Opacity` the entry's `offset`. The
//! triangle is drawn blended over a transparent target, so a pixel is the lit colour times the
//! alpha; the same colour drawn as kind 7 (opaque water, no chain) is the reference. Drop the map's
//! alpha, `vc.x`, `vc.y` or `Opacity` from the shader and one of the readings below moves.
//!
//! The colour is `light * Watercolour` with the uniform as it is (`@23`), as the `fc15` pond's is
//! `light * ColourConstant`: a second test draws two constants on each of the three kinds and
//! holds the picture to the ratio a raw multiply gives, which a constant decoded like a picture
//! misses.
//!
//! The light is 2048's lightmapped one and the highlight's colour is the circuit's authored sun
//! specular colour (`docs/rendering/water.md`, "The Altima light"): two more tests hold those.
//!
//! The downloadable circuits' sea and shore (kinds 12 and 13, "2048's Vineta K") ride the same
//! fixture: the sea's two taps over a map of two leaning texels against the program's sum worked
//! out here, and the shore's scrolled picture under its still gradient.
//!
//! Skips when there is no adapter. Runs in `just test`.

use std::sync::Arc;

use oag_mesh::mesh::material::{Material, Surface};
use oag_mesh::mesh::rcs::{
    Tap, VITA_DC_SEA_KIND, VITA_EDGE_KIND, VITA_SEA_KIND, VITA_SHORE_KIND, VITA_WATER_KIND,
};
use oag_mesh::mesh::{Bounds, DrawCall, GpuVertex, Model, ModelTexture, Texels, slots};
use oag_mesh_render::mesh_render::{self, Anisotropy, Scene, UNIFORMS_SIZE};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIZE: u32 = 64;
const ENTRY: u32 = 1 << slots::MATERIAL_SHIFT;
/// The first tap's coordinate is `(u, v + Speed t)` and the map is one texel, so any coordinate
/// reads it; the tangent is `+x`, which the frame needs to turn a flat map into the vertex normal.
const TANGENT: u32 = u32::from_le_bytes([255, 128, 128, 255]);

fn vertex(position: [f32; 3], chain: [f32; 2]) -> GpuVertex {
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
        texcoord2: chain,
        tangent: TANGENT,
        depth_bias: 0.0,
    }
}

fn texture(label: &str, texel: [u8; 4]) -> Option<Arc<ModelTexture>> {
    Some(Arc::new(ModelTexture {
        label: label.into(),
        width: 1,
        height: 1,
        texels: Texels::Rgba8(texel.to_vec()),
        mip_count: None,
        lod_code: 0.0,
    }))
}

/// A water triangle: glow entry `kind` with `Watercolour` `[colour; 3]` and `Opacity` `opacity`,
/// the normal map (flat, alpha `map_alpha`) bound third, `VertexColour1.xy` `chain` on every
/// vertex.
fn model(kind: f32, colour: f32, opacity: f32, map_alpha: u8, chain: [f32; 2]) -> Model {
    let mut model = Model::none("fc17 edge lit-path triangle");
    model.indices = vec![0, 1, 2];
    model.transparent_draws = vec![DrawCall {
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
    }];
    model.textures = vec![texture("watercolour", [128, 128, 128, 255])];
    model.lightmaps = vec![None];
    model.pad_masks = vec![texture("normal map", [128, 128, 255, map_alpha])];
    model.vertices = vec![
        vertex([-0.9, -0.9, 0.5], chain),
        vertex([0.9, -0.9, 0.5], chain),
        vertex([0.0, 0.9, 0.5], chain),
    ];
    // The entry `sea_block` lays: the header, then one per tap (`tint` the scale and the `u`
    // scroll, `offset` the `v` scroll, `scale` the weight, the specular colour in `program`).
    let [tap, none] = Tap::vita_water(0.05);
    let entry = |tap: &Tap, specular: [f32; 2]| {
        Material::of(Surface::WaterTap {
            scale: tap.scale,
            scroll: tap.scroll,
            weight: tap.weight,
            specular,
        })
    };
    model.materials = vec![
        Material::of(Surface::Water {
            tint: [colour; 3],
            reflection: opacity,
            power: 250.0,
            kind,
        }),
        entry(&tap, [0.0, 0.0]),
        entry(&none, [0.0, 0.0]),
    ];
    model
}

/// The device and the scene both tests draw under: the sun down the triangle's normal.
fn stage() -> Option<(wgpu::Device, wgpu::Queue, Scene)> {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return None;
    };
    let (device, queue) = pollster::block_on(
        adapter.request_device(&mesh_render::device_descriptor("fc17 edge", &adapter)),
    )
    .expect("requesting the device");
    let mut scene = Scene::off();
    scene.light =
        mesh_render::Light::authored([0.0, 0.0, 1.0], [0.4; 3], [0.2; 3], [1.0; 3], [1.0; 3], 0.0);
    scene.fog.camera = [0.0, 0.0, 100.5];
    Some((device, queue, scene))
}

/// `light * Watercolour` (and `fc15`'s `light * ColourConstant`, kind 6) takes the uniform as it
/// is, where a picture is decoded first: doubling the constant doubles the light the target
/// encodes, `2^(1/2.2)` in the picture. Decoded like a picture the constant would double the
/// picture itself. The map's alpha is zero, which takes the pond's highlight out of the sum.
#[test]
fn the_water_colour_multiplies_the_light_undecoded() {
    let Some((device, queue, scene)) = stage() else {
        return;
    };
    let at = |kind, colour| {
        let model = model(kind, colour, 1.0, 0, [0.0, 1.0]);
        f32::from(draw(&device, &queue, &model, scene)[0])
    };
    for kind in [VITA_SEA_KIND, VITA_WATER_KIND, VITA_EDGE_KIND] {
        let (dim, bright) = (at(kind, 0.2), at(kind, 0.4));
        assert!(dim > 40.0 && bright < 250.0, "kind {kind}: {dim}, {bright}");
        let ratio = bright / dim;
        assert!(
            (ratio - 2f32.powf(1.0 / 2.2)).abs() < 0.04,
            "kind {kind}: {dim} to {bright} is {ratio}, a raw multiply gives 1.37 and a decoded constant 2"
        );
    }
}

/// `liveLighting0specular` is a colour of its own beside the sun's diffuse: with the diffuse and
/// the ambient dark, the highlight alone is drawn, in that colour.
#[test]
fn the_highlight_is_the_authored_sun_specular_colour() {
    let Some((device, queue, mut scene)) = stage() else {
        return;
    };
    scene.light.sun = [0.0; 3];
    scene.light.ambient = [0.0; 3];
    scene.light = scene.light.with_sun_specular([0.3, 0.0, 0.1]);
    // Kinds 12 and 13 read the map's alpha as the normal's `x`: 128 is flat.
    for (kind, map_alpha) in [
        (VITA_SEA_KIND, 255),
        (VITA_WATER_KIND, 255),
        (VITA_EDGE_KIND, 255),
        (VITA_DC_SEA_KIND, 128),
        (VITA_SHORE_KIND, 128),
    ] {
        let mut model = model(kind, 0.2, 1.0, map_alpha, [0.0, 1.0]);
        model.wave_maps = vec![texture("gradient", [0, 0, 0, 255])];
        for at in [1, 2] {
            let Surface::WaterTap { specular, .. } = &mut model.materials[at].surface else {
                panic!("the entry after the header is a tap");
            };
            *specular = [1.0, 1.0];
        }
        let [r, g, b, _] = draw(&device, &queue, &model, scene);
        assert!(r > b + 40 && b > 40 && g < 8, "kind {kind}: {r} {g} {b}");
    }
}

/// `s.w * sat(R.L)` of the baked light joins the sum, and the sun is cut by `1 - s.w`.
#[test]
fn the_baked_light_ripples_with_the_reflected_sun() {
    let Some((device, queue, mut scene)) = stage() else {
        return;
    };
    scene.light.ambient = [0.0; 3];
    let at = |kind, share: f32, towards: f32, mask: f32, scene: Scene| {
        let mut model = model(kind, 0.8, 1.0, 0, [0.0, 1.0]);
        for v in &mut model.vertices {
            v.colour = [0.3, 0.3, 0.3, 1.0];
            v.sun_mask = 2.0 + mask;
        }
        let mut scene = scene;
        scene.light = scene.light.with_shadow_light_diffuse_scale(share);
        scene.light.direction = [0.0, 0.0, towards];
        f32::from(draw(&device, &queue, &model, scene)[0])
    };
    for kind in [VITA_SEA_KIND, VITA_WATER_KIND, VITA_EDGE_KIND] {
        let shaded = |share, towards| at(kind, share, towards, 0.0, scene);
        let (still, lobe) = (shaded(1.0, -1.0), shaded(1.0, 1.0));
        assert!(still > 40.0, "kind {kind}: the baked light alone, {still}");
        assert!(
            (lobe / still - 2f32.powf(1.0 / 2.2)).abs() < 0.04,
            "kind {kind}: {still} away from the sun and {lobe} towards it"
        );
        assert_eq!(shaded(0.0, 1.0), still, "kind {kind}: no share, no lobe");
        let mut night = scene;
        night.light.sun = [0.0; 3];
        assert_eq!(
            at(kind, 1.0, 1.0, 1.0, scene),
            at(kind, 1.0, 1.0, 1.0, night),
            "kind {kind}: a whole share leaves no direct sun"
        );
    }
}

#[test]
fn the_edge_alpha_is_vc_y_times_opacity_minus_x_plus_x() {
    let Some((device, queue, scene)) = stage() else {
        return;
    };
    let at = |kind, opacity, map_alpha, chain| {
        draw(
            &device,
            &queue,
            &model(kind, 0.25, opacity, map_alpha, chain),
            scene,
        )
    };
    let reference = at(VITA_WATER_KIND, 1.0, 255, [0.0, 0.0])[0];
    assert!(reference > 40, "the water draws nothing: {reference}");
    let alpha = |opacity: f32, map_alpha: u8, chain: [f32; 2]| {
        f32::from(at(VITA_EDGE_KIND, opacity, map_alpha, chain)[0]) / f32::from(reference)
    };
    let near = |got: f32, want: f32, what: &str| {
        assert!(
            (got - want).abs() < 0.03,
            "{what}: alpha {got}, want {want}"
        );
    };
    // vc.y = 1 selects Opacity alone: the map and vc.x drop out.
    near(alpha(0.8, 255, [0.0, 1.0]), 0.8, "vc.y 1 reads Opacity");
    near(
        alpha(0.4, 0, [0.3, 1.0]),
        0.4,
        "vc.y 1 reads Opacity, map alpha 0",
    );
    // vc.y = 0 selects the map's alpha times vc.x.
    near(
        alpha(0.8, 128, [1.0, 0.0]),
        128.0 / 255.0,
        "vc.y 0 reads a * vc.x",
    );
    near(
        alpha(0.8, 255, [0.5, 0.0]),
        0.5,
        "vc.x scales the map's alpha",
    );
    near(
        alpha(0.8, 255, [0.0, 0.0]),
        0.0,
        "vc.x 0 and vc.y 0 is clear",
    );
    // Between, the lerp: 0.5 * (0.8 - 0.5) + 0.5 = 0.65.
    near(alpha(0.8, 255, [0.5, 0.5]), 0.65, "the lerp");
}

/// `fixture` with the taps `taps` and no highlight.
fn with_taps(mut model: Model, taps: [Tap; 2]) -> Model {
    for (at, tap) in taps.iter().enumerate() {
        model.materials[at + 1] = Material::of(Surface::WaterTap {
            scale: tap.scale,
            scroll: tap.scroll,
            weight: tap.weight,
            specular: [0.0, 0.0],
        });
    }
    model
}

fn wide(label: &str, size: [u32; 2], texels: &[[u8; 4]]) -> Option<Arc<ModelTexture>> {
    Some(Arc::new(ModelTexture {
        label: label.into(),
        width: size[0],
        height: size[1],
        texels: Texels::Rgba8(texels.concat()),
        mip_count: None,
        lod_code: 0.0,
    }))
}

/// `dc_seawater` fragment `@5` to `@39`: `N = normalize(n(u + 0.05 t, v) + n(1.15 (0.05 t - u,
/// v)))`, the light `N.L`. The map leans one way in one texel and the other way in the next, so
/// each tap's place shows in the light.
#[test]
fn the_sea_sums_two_normals_at_the_programs_coordinates() {
    let Some((device, queue, mut scene)) = stage() else {
        return;
    };
    const LEAN: [u8; 2] = [188, 68];
    let slant = 0.5f32.sqrt();
    scene.light.direction = [slant, 0.0, slant];
    scene.light.ambient = [0.0; 3];
    let mut drawn = |taps, time: f32| {
        let mut model = with_taps(model(VITA_DC_SEA_KIND, 0.8, 0.0, 0, [0.0; 2]), taps);
        model.pad_masks = vec![wide("waves", [2, 1], &LEAN.map(|a| [0, 128, 0, a]))];
        scene.time[0] = time;
        f32::from(draw(&device, &queue, &model, scene)[0])
    };
    // The linear, repeating read of the two texels, decoded, dotted with the sun.
    let normal = |u: f32| {
        let at = (u * 2.0 - 0.5).rem_euclid(2.0);
        let (low, part) = (at.floor() as usize % 2, at.fract());
        let a = f32::from(LEAN[low]) * (1.0 - part) + f32::from(LEAN[1 - low]) * part;
        let x = a / 255.0 * 2.0 - 1.0;
        [x, (1.0 - x * x).sqrt()]
    };
    let lit = |us: &[f32]| {
        let [x, z] = us.iter().fold([0.0, 0.0], |[x, z], &u| {
            let n = normal(u);
            [x + n[0], z + n[1]]
        });
        (x + z) * slant / x.hypot(z)
    };
    let two = Tap::vita_dc_sea(Some((0.05, 1.15)));
    let still = Tap::vita_dc_sea(None);
    let base = drawn(still, 0.0);
    assert!(base > 60.0, "the sea draws nothing: {base}");
    let reference = lit(&[0.5]);
    let near = |got: f32, want: f32, what: String| {
        let got = (got / base).powf(2.2) * reference;
        assert!((got - want).abs() < 0.03, "{what}: {got}, want {want}");
    };
    let mut span = [f32::MAX, f32::MIN];
    for time in [0.0f32, 3.0, 5.0, 8.0, 12.0] {
        let want = lit(&[0.5 + 0.05 * time, 1.15 * (0.05 * time - 0.5)]);
        span = [span[0].min(want), span[1].max(want)];
        near(drawn(two, time), want, format!("two taps at {time} s"));
        near(drawn(still, time), reference, format!("still at {time} s"));
    }
    assert!(span[1] - span[0] > 0.2, "the map's lean shows: {span:?}");
}

/// `reflectplane_dc_seawateredging`: the picture moves at `(u, v + 0.2 t)`, the alpha is the
/// fourth binding's at the still coordinate and nothing else's.
#[test]
fn the_shores_picture_scrolls_under_its_still_gradient() {
    let Some((device, queue, scene)) = stage() else {
        return;
    };
    let at = |time: f32, gradient: [u8; 2]| {
        let mut model = with_taps(
            model(VITA_SHORE_KIND, 1.0, 0.0, 0, [0.0; 2]),
            Tap::vita_water(0.2),
        );
        model.textures = vec![wide("foam", [1, 2], &[[60, 60, 60, 9], [180, 180, 180, 9]])];
        let gradient = gradient.map(|a| [0, 0, 0, a]);
        model.wave_maps = vec![wide("gradient", [2, 1], &gradient)];
        for v in &mut model.vertices {
            v.texcoord = [0.25, 0.25];
            v.colour[3] = 0.0;
        }
        let mut scene = scene;
        scene.time[0] = time;
        f32::from(draw(&device, &queue, &model, scene)[0])
    };
    let (dark, bright) = (at(0.0, [255, 255]), at(2.5, [255, 255]));
    assert!(dark > 20.0, "the shore draws nothing: {dark}");
    assert!(
        bright > 2.0 * dark,
        "2.5 s move the picture half its height: {dark}, {bright}"
    );
    let back = at(5.0, [255, 255]);
    assert!(
        (back - dark).abs() < 3.0,
        "5 s move it whole: {dark}, {back}"
    );
    for time in [0.0, 2.5] {
        let share = at(time, [102, 255]) / at(time, [255, 255]);
        assert!((share - 0.4).abs() < 0.03, "the gradient's alpha: {share}");
    }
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

    queue.submit(Some(encoder.finish()));
    let mapped = crate::readback::level(device, queue, &colour, 0);
    // Dead centre of the triangle.
    let at = (((SIZE / 2) * SIZE + SIZE / 2) * 4) as usize;
    [mapped[at], mapped[at + 1], mapped[at + 2], mapped[at + 3]]
}
