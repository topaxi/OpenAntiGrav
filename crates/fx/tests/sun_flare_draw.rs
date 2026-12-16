//! The 2048-lineage sun flare's occlusion pass and draw over a black scene: Omega's cone term
//! (`stale + scale * mean(open * mask)`), 2048's visibility query, and a sun just off the frame,
//! which neither probe may read as open sky (`docs/ghidra/functions/ps4-omega-eu/lens-flare.md`,
//! "What our code has").
//!
//! Dropping the occlusion pass, the term's stale part, the query's depth test, the off-frame rule
//! or the draw turns this red. The textures are flat opaque white, so the test reads geometry and
//! occlusion, not the authored texels.
//!
//! **Skips when there is no adapter.**

use oag_core::math::{Mat4, Vec3, camera};
use oag_fx::sun_flare::{
    Atlas, Occlusion, Placement, Rays, Setup, SpriteCraft, SpriteLaw, Sprites, pipeline::Pipeline,
};
use oag_gpu::formats::SceneStore;
use oag_mesh::mesh_render::DEPTH_FORMAT;

/// 64 RGBA8 texels are one 256-byte row, the copy's alignment.
const SIZE: u32 = 64;

fn white(size: u32) -> Atlas {
    Atlas {
        width: size,
        height: size,
        levels: vec![vec![255; (size * size * 4) as usize]],
    }
}

/// On screen: 20 degrees off axis under a 60 degree vertical field of view.
const ON_SCREEN: Vec3 = Vec3::new(-0.2, 0.15, -1.0);

fn setup(occlusion: Occlusion) -> Setup {
    setup_towards(occlusion, ON_SCREEN)
}

fn setup_towards(occlusion: Occlusion, direction: Vec3) -> Setup {
    Setup {
        sun: true,
        direction: direction.normalize().into(),
        sun_colour: [0.04; 3],
        scale: 1.0,
        sun_scale: 0.0,
        brightness: 1.0,
        sun_brightness: 1.0,
        rays: Rays::None,
        occlusion,
        textures: [white(2), white(2), white(2)],
        sprite_texture: None,
        sprite_lod_bias: 0.0,
    }
}

/// The summed red channel after the flare over black with the scene's depth at `depth`
/// everywhere (1.0 is the sky, 0.0 something against the camera), drawn `frames` times.
fn red_sum(setup: &Setup, depth: f32, frames: usize) -> Option<u64> {
    red_sum_with(setup, depth, frames, None)
}

/// The lens every picture here is drawn through.
fn lens(aspect: f32) -> Mat4 {
    camera::perspective(60f32.to_radians(), aspect, 0.1, 10000.0)
}

/// [`red_sum`] with the engine-flare `sprites` placed beside the sun.
fn red_sum_with(
    setup: &Setup,
    depth: f32,
    frames: usize,
    sprites: Option<&Sprites>,
) -> Option<u64> {
    let whole = [0.0, 0.0, SIZE as f32, SIZE as f32];
    red_sum_on(setup, depth, frames, sprites, [SIZE, SIZE], whole)
}

/// [`red_sum_with`] into a `target` of another size, drawn on `viewport` of it.
fn red_sum_on(
    setup: &Setup,
    depth: f32,
    frames: usize,
    sprites: Option<&Sprites>,
    target: [u32; 2],
    viewport: [f32; 4],
) -> Option<u64> {
    let instance = wgpu::Instance::default();
    let adapter = oag_gpu::test_adapter::request(&instance)?;
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;
    device.on_uncaptured_error(std::sync::Arc::new(|e| panic!("wgpu validation: {e}")));
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let pipeline = Pipeline::new(&device, &queue, format, SceneStore::Computed, false, setup)
        .expect("white textures build");
    let size = wgpu::Extent3d {
        width: target[0],
        height: target[1],
        depth_or_array_layers: 1,
    };
    let texture = |format, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sun flare draw"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    let depth_texture = texture(
        DEPTH_FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
    );
    let depth_view = depth_texture.create_view(&Default::default());
    let colour = texture(
        format,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let colour_view = colour.create_view(&Default::default());
    let view = camera::look_at(Vec3::ZERO, Vec3::NEG_Z, Vec3::Y);
    let placement = Placement::with_sprites(
        setup,
        view,
        lens(viewport[2] / viewport[3]),
        viewport,
        sprites,
    )
    .expect("the sun or a sprite is in view");
    for _ in 0..frames {
        let mut encoder = device.create_command_encoder(&Default::default());
        drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sun flare scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &colour_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(depth),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        }));
        pipeline.encode(
            &device,
            &queue,
            &mut encoder,
            &colour_view,
            &depth_view,
            &placement,
        );
        queue.submit([encoder.finish()]);
    }
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("sun flare readback"),
        size: u64::from(target[0] * target[1] * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        colour.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(target[0] * 4),
                rows_per_image: None,
            },
        },
        size,
    );
    queue.submit([encoder.finish()]);
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.expect("mapped"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the readback completes");
    let bytes = readback
        .slice(..)
        .get_mapped_range()
        .expect("mapped")
        .to_vec();
    Some(bytes.chunks(4).map(|texel| u64::from(texel[0])).sum())
}

fn cone(stale: f32) -> Occlusion {
    Occlusion::Cone {
        half_angle: 0.013_09,
        scale: 1.0,
        stale,
        mask: white(32),
    }
}

fn query() -> Occlusion {
    Occlusion::Query {
        distance: 2000.0,
        size: 120.0,
    }
}

#[test]
fn the_cone_term_is_the_stale_part_plus_the_open_fraction() {
    let Some(open) = red_sum(&setup(cone(1.0)), 1.0, 1) else {
        eprintln!("no adapter: skipped");
        return;
    };
    let covered = red_sum(&setup(cone(1.0)), 0.0, 1).expect("the adapter was there a moment ago");
    assert!(covered > 0, "a stale part keeps light over a covered sun");
    // Term 2.0 open, 1.0 covered: twice the light, within the 8-bit rounding.
    let ratio = open as f64 / covered as f64;
    assert!(
        (1.8..2.2).contains(&ratio),
        "open {open}, covered {covered}"
    );
    // Omega's shipped term has no stale part: a covered sun adds nothing.
    let none = red_sum(&setup(cone(0.0)), 0.0, 1).expect("the adapter was there a moment ago");
    assert_eq!(none, 0, "light added over a covered sun");
}

#[test]
fn the_2048_query_draws_over_an_open_sun_and_nothing_over_a_covered_one() {
    let Some(open) = red_sum(&setup(query()), 1.0, 3) else {
        eprintln!("no adapter: skipped");
        return;
    };
    assert!(open > 0, "an open sun adds light");
    let covered = red_sum(&setup(query()), 0.0, 3).expect("the adapter was there a moment ago");
    assert_eq!(covered, 0, "light added over a covered sun");
}

/// A sun just above the frame over open sky everywhere: the frame's depth cannot see what
/// stands between it and the camera, so neither probe counts it open and nothing draws.
#[test]
fn a_sun_off_the_frame_adds_no_light() {
    // `tan 35 deg` up: past the 30 degree half field, inside the flare's visibility.
    let above = Vec3::new(0.0, 0.7, -1.0);
    let Some(cone_light) = red_sum(&setup_towards(cone(0.0), above), 1.0, 1) else {
        eprintln!("no adapter: skipped");
        return;
    };
    assert_eq!(cone_light, 0, "the cone read off-frame samples as open");
    let query_light = red_sum(&setup_towards(query(), above), 1.0, 3)
        .expect("the adapter was there a moment ago");
    assert_eq!(query_light, 0, "the query passed off-frame samples");
}

/// One sprite 20 units ahead whose visibility query sits at `probe_x`, on a circuit with no sun.
fn sprite_sum(depth: f32, probe_x: f32) -> Option<u64> {
    sprite_sum_with(white(2), 0.0, depth, probe_x)
}

/// [`sprite_sum`] with the sprite's own `texture` and sampler LOD `bias`.
fn sprite_sum_with(texture: Atlas, bias: f32, depth: f32, probe_x: f32) -> Option<u64> {
    let sprites = sprite_at(Vec3::new(0.0, 0.0, -20.0), Vec3::new(probe_x, 0.0, -20.0));
    red_sum_with(
        &Setup::sprites_only(texture, bias),
        depth,
        1,
        Some(&sprites),
    )
}

/// One sprite at `centre` with its query at `probe`, its size growing with its alpha.
fn sprite_at(centre: Vec3, probe: Vec3) -> Sprites {
    Sprites {
        law: SpriteLaw {
            radius_min: 0.5,
            radius: 1.0,
            jitter_span: 0.0,
            opacity_max: 1.0,
            size_clamp: 10.0,
            scale: 1.0,
            aspect: 4.0,
            cutoff: 0.1,
            occluder_radius: 1.2,
        },
        crafts: vec![SpriteCraft {
            slot: 2,
            centre,
            probe,
            base: 0.8,
            jitter: 0.0,
        }],
    }
}

/// The depth of a plane `distance` ahead of the camera.
fn plane(distance: f32) -> f32 {
    let lens = lens(1.0);
    lens.w_axis.z / distance - lens.z_axis.z
}

/// The visibility ratio a query sphere of radius 1.2 reads against a scene of one plane at
/// `wall`, or against the sky, off the light of a sprite whose size does not move: the light is
/// then the ratio times the light over the sky.
fn ratio(probe: Vec3, wall: Option<f32>, target: [u32; 2], viewport: [f32; 4]) -> Option<f32> {
    let sprites = |probe| Sprites {
        law: SpriteLaw {
            radius_min: 4.0,
            radius: 0.0,
            jitter_span: 0.0,
            opacity_max: 1.0,
            size_clamp: 10.0,
            scale: 1.0,
            aspect: 1.0,
            cutoff: 0.0,
            occluder_radius: 1.2,
        },
        crafts: vec![SpriteCraft {
            slot: 2,
            // In front of every plane here, so the scene hides the query and never the quad.
            centre: Vec3::new(0.0, 0.0, -10.0),
            probe,
            base: 1.0,
            jitter: 0.0,
        }],
    };
    let light = |probe, depth| {
        red_sum_on(
            &Setup::sprites_only(white(2), 0.0),
            depth,
            1,
            Some(&sprites(probe)),
            target,
            viewport,
        )
    };
    let open = light(Vec3::new(0.0, 0.0, -20.0), 1.0)?;
    assert!(open > 0, "a free sprite draws");
    Some(light(probe, wall.map_or(1.0, plane))? as f32 / open as f32)
}

const WHOLE: [f32; 4] = [0.0, 0.0, SIZE as f32, SIZE as f32];

/// The query is the near face of a sphere of the authored radius (`engine-flare.md`, "The
/// query's primitive"). A plane `h` in front of the centre leaves the cap above it: `1 - h^2 /
/// r^2` of the disc. A flat disc at the centre's depth reads 0 for every one, the far face reads
/// 0, and a sphere of half the radius 0 from 0.6 on.
#[test]
fn a_query_sphere_shows_the_cap_that_stands_out_of_a_wall() {
    let at = Vec3::new(0.0, 0.0, -20.0);
    let Some(through) = ratio(at, Some(20.0), [SIZE, SIZE], WHOLE) else {
        eprintln!("no adapter: skipped");
        return;
    };
    assert!(
        (through - 1.0).abs() < 0.02,
        "a wall at the centre: {through}"
    );
    for h in [0.3_f32, 0.6, 0.9] {
        let share = ratio(at, Some(20.0 - h), [SIZE, SIZE], WHOLE).expect("an adapter");
        let cap = 1.0 - h * h / 1.44;
        assert!((share - cap).abs() < 0.05, "{h}: {share} against {cap}");
    }
    let hidden = ratio(at, Some(18.0), [SIZE, SIZE], WHOLE).expect("an adapter");
    assert_eq!(hidden, 0.0, "a sphere behind the wall");
}

/// The ratio is a share of the sphere's own picture: the same at the Vita's frame, at 1080p, at
/// 4K and in half of a split, where the original only ever had one size.
#[test]
fn the_query_ratio_does_not_depend_on_the_targets_size() {
    // Far enough that the sphere is about five pixels across its radius in the smallest frame.
    let at = Vec3::new(0.0, 0.0, -110.0);
    let wall = Some(109.4);
    let cases = [
        ([960, 544], [0.0, 0.0, 960.0, 544.0]),
        ([1920, 1080], [0.0, 0.0, 1920.0, 1080.0]),
        ([3840, 2160], [0.0, 0.0, 3840.0, 2160.0]),
        ([1920, 1080], [0.0, 540.0, 1920.0, 540.0]),
        ([1920, 1080], [960.0, 0.0, 960.0, 1080.0]),
    ];
    for (target, viewport) in cases {
        let Some(share) = ratio(at, wall, target, viewport) else {
            eprintln!("no adapter: skipped");
            return;
        };
        assert!((share - 0.75).abs() < 0.05, "{viewport:?}: {share}");
    }
}

/// What the frame cuts off a query is in neither of its counts, as a clipped fragment is not: a
/// sphere half off an open frame reads 1, one wholly off it 0.
#[test]
fn the_frame_cuts_a_query_out_of_both_its_counts() {
    let edge = 20.0 * 30f32.to_radians().tan();
    let Some(half) = ratio(Vec3::new(edge, 0.0, -20.0), None, [SIZE, SIZE], WHOLE) else {
        eprintln!("no adapter: skipped");
        return;
    };
    assert!((half - 1.0).abs() < 0.02, "{half}");
    let gone = ratio(Vec3::new(edge + 3.0, 0.0, -20.0), None, [SIZE, SIZE], WHOLE);
    assert_eq!(gone, Some(0.0));
}

/// The query's share multiplies the alpha and so the size: a covered query draws nothing, one
/// whose sphere half stands out of a wall draws less than a free one. Dropping the ratio from the vertex stage turns both red.
#[test]
fn a_sprites_alpha_and_size_follow_its_visibility_query() {
    let Some(free) = sprite_sum(1.0, 0.0) else {
        eprintln!("no adapter: skipped");
        return;
    };
    assert!(free > 0, "a free sprite draws");
    let covered = sprite_sum(0.0, 0.0).expect("the adapter was there a moment ago");
    assert_eq!(covered, 0, "a covered sprite draws");
    // A wall through the query's sphere and behind the quad: 0.84 in front of its centre, so half
    // of the sphere's picture passes. Alpha 0.4 not 0.8, and a half-height of 0.9 not 1.3: about a
    // quarter of the light.
    let sprites = sprite_at(Vec3::new(0.0, 0.0, -18.0), Vec3::new(0.0, 0.0, -20.0));
    let light = |depth| {
        red_sum_with(
            &Setup::sprites_only(white(2), 0.0),
            depth,
            1,
            Some(&sprites),
        )
        .expect("the adapter was there a moment ago")
    };
    let share = light(plane(19.16)) as f64 / light(1.0) as f64;
    assert!((0.15..0.35).contains(&share), "{share}");
}

/// A 64 x 64 sprite texture whose base level is transparent and every level below it opaque white.
fn base_clear_chain(levels: usize) -> Atlas {
    let level = |n: u32, texel: u8| vec![texel; ((64u32 >> n).max(1).pow(2) * 4) as usize];
    Atlas {
        width: 64,
        height: 64,
        levels: (0..levels as u32)
            .map(|n| level(n, if n == 0 { 0 } else { 255 }))
            .collect(),
    }
}

/// The sprite samples its texture's own mip chain under the title's LOD bias
/// (`docs/ghidra/functions/vita-2048-eu-v104/gxt-loader.md`): the quad here is a fraction of the
/// texture, so the level below the base is read, and a bias of -10 brings the base back. Binding
/// the base alone turns the first assertion red; ignoring the bias turns the second.
#[test]
fn a_sprite_reads_its_mip_chain_under_the_titles_lod_bias() {
    let Some(chain) = sprite_sum_with(base_clear_chain(7), 0.0, 1.0, 0.0) else {
        eprintln!("no adapter: skipped");
        return;
    };
    assert!(
        chain > 0,
        "a minified sprite reads the levels below its base"
    );
    let base_only = sprite_sum_with(base_clear_chain(1), 0.0, 1.0, 0.0)
        .expect("the adapter was there a moment ago");
    assert_eq!(base_only, 0, "the base alone is transparent");
    let biased = sprite_sum_with(base_clear_chain(7), -10.0, 1.0, 0.0)
        .expect("the adapter was there a moment ago");
    assert_eq!(biased, 0, "a bias of -10 levels reads the base");
}
