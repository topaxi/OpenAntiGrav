//! What building a [`Scene`] costs on the GPU side, as opposed to what it draws.

use super::*;
use oag_mesh::mesh::{Bounds, DrawCall, GpuVertex};

pub(super) fn vertex(position: [f32; 3]) -> GpuVertex {
    GpuVertex {
        quake: 0.0,
        position,
        normal: [0.0, 0.0, 1.0],
        colour: [1.0; 4],
        texcoord: [0.0; 2],
        lightmap_texcoord: [0.0; 2],
        lit: 0.0,
        anim: 0,
        xform: 0,
        sun_mask: 1.0,
        slots: mesh::slots::DEFAULT,
        specular_exponent: mesh::DEFAULT_SPECULAR_EXPONENT,
        glow: 0.0,
        texcoord2: [0.0, 0.0],
        tangent: 0,
        depth_bias: 0.0,
    }
}

/// One opaque triangle: enough geometry that every pool builds a drawable.
pub(crate) fn triangle() -> Model {
    Model {
        vertices: vec![
            vertex([-1.0, 0.0, 0.0]),
            vertex([1.0, 0.0, 0.0]),
            vertex([0.0, 1.0, 0.0]),
        ],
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
            texture: None,
            bounds: Bounds {
                centre: [0.0; 3],
                radius: 1.5,
            },
            node: None,
            chunk: None,
            alpha_test_ref: None,
        }],
        ..model(0, 0)
    }
}

pub(crate) fn livery() -> Livery {
    Livery {
        zone_end: None,
        ship_debris: None,
        team: "Test".to_string(),
        hull: triangle(),
        nozzle: None,
        nozzle_axis: None,
        muzzle: None,
        boost: None,
        flare: None,
        flare_spikes: Vec::new(),
        flare_origins: oag_livery::FlareOrigins::default(),
        shield: None,
        shield_colour: None,
        collision_fx: Vec::new(),
        absorb: Vec::new(),
        absorb_overlay: None,
        leach_overlay: None,
        shine: None,
        wreck: None,
        absorb_shell: None,
        boost_uv: None,
        engine_light: None,
        cannon_flash: [None, None],
        arc_anchor: None,
        wingtip: [None, None],
    }
}

/// A device on whichever adapter this machine has, or `None` (said, not
/// failed) where there is none.
pub(crate) fn test_gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return None;
    };
    let Ok(pair) = pollster::block_on(adapter.request_device(&mesh_render::device_descriptor(
        "scene build test",
        &adapter,
    ))) else {
        eprintln!("no GPU device: skipping");
        return None;
    };
    Some(pair)
}

/// [`test_gpu`] with the device's `max_buffer_size` lowered to `ceiling` bytes: what a
/// device whose own maximum is that small (a phone, a Steam Deck, WebGPU) is to a model
/// whose vertex data is larger.
pub(super) fn test_gpu_with_buffer_ceiling(ceiling: u64) -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let adapter = oag_gpu::test_adapter::request(&instance)?;
    let mut descriptor = mesh_render::device_descriptor("vertex chunk test", &adapter);
    descriptor.required_limits.max_buffer_size = ceiling;
    pollster::block_on(adapter.request_device(&descriptor)).ok()
}

/// A scene over one triangle for a circuit and for every pool: enough to be
/// drawn, nothing a picture could be judged by.
pub(super) fn bare_scene(device: &wgpu::Device, queue: &wgpu::Queue) -> Scene {
    bare_scene_of(device, queue, &[livery()])
}

/// [`bare_scene`] whose circuit stamps the glow mask, as Pulse PSP's does: the scene
/// then builds the recovered bloom.
pub(crate) fn glowing_scene(device: &wgpu::Device, queue: &wgpu::Queue) -> Scene {
    let mut track = triangle();
    track.stamps_glow = true;
    scene_over(device, queue, track, &[livery()])
}

/// [`bare_scene`] with one hull per entry of `liveries`, slot by slot.
pub(super) fn bare_scene_of(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    liveries: &[Livery],
) -> Scene {
    scene_over(device, queue, triangle(), liveries)
}

/// The one constructor under the rest: a bare scene over `track`, with one hull per entry
/// of `liveries`.
pub(super) fn scene_over(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    track: Model,
    liveries: &[Livery],
) -> Scene {
    scene_over_msaa(
        device,
        queue,
        track,
        liveries,
        oag_display::display::Msaa::Off,
    )
}

/// [`scene_over`] at a multisample level.
pub(super) fn scene_over_msaa(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    track: Model,
    liveries: &[Livery],
    msaa: oag_display::display::Msaa,
) -> Scene {
    scene_over_post(device, queue, track, liveries, msaa, None, None, None)
}

/// [`scene_over_msaa`] with Wipeout HD's post chain, Omega's tone map or 2048's composite,
/// as a circuit that authors an `HDR and Bloom` block, a `Tonemap` block or the
/// `Lighting.Exposure*` keys builds it.
#[allow(clippy::too_many_arguments)]
pub(super) fn scene_over_post(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    track: Model,
    liveries: &[Livery],
    msaa: oag_display::display::Msaa,
    hd_bloom: Option<oag_post::hd_bloom::Params>,
    omega_tonemap: Option<oag_post::omega_tonemap::Params>,
    wo_composite: Option<oag_post::wo_composite::Params>,
) -> Scene {
    let post = (hd_bloom, omega_tonemap, wo_composite);
    scene_with_billboards(
        device,
        queue,
        track,
        liveries,
        msaa,
        post,
        Default::default(),
        None,
    )
}

/// [`scene_over_post`] with the circuit's billboards (what the track's placeholder quads
/// show) and, when given, its weapon pads' model.
#[allow(clippy::too_many_arguments)]
pub(super) fn scene_with_billboards(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    track: Model,
    liveries: &[Livery],
    msaa: oag_display::display::Msaa,
    (hd_bloom, omega_tonemap, wo_composite): (
        Option<oag_post::hd_bloom::Params>,
        Option<oag_post::omega_tonemap::Params>,
        Option<oag_post::wo_composite::Params>,
    ),
    billboards: crate::adverts::Billboards,
    weapon_pads: Option<Model>,
) -> Scene {
    scene_with_billboards_sorted(
        device,
        queue,
        track,
        liveries,
        msaa,
        (hd_bloom, omega_tonemap, wo_composite),
        billboards,
        weapon_pads,
        oag_display::display::ScenerySort::Depth,
    )
}

/// [`scene_with_billboards`] built under `scenery_sort`: anything but `Depth` leaves the
/// circuit's foliage pairs as recipes.
#[allow(clippy::too_many_arguments)]
pub(crate) fn scene_with_billboards_sorted(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    track: Model,
    liveries: &[Livery],
    msaa: oag_display::display::Msaa,
    (hd_bloom, omega_tonemap, wo_composite): (
        Option<oag_post::hd_bloom::Params>,
        Option<oag_post::omega_tonemap::Params>,
        Option<oag_post::wo_composite::Params>,
    ),
    billboards: crate::adverts::Billboards,
    weapon_pads: Option<Model>,
    scenery_sort: oag_display::display::ScenerySort,
) -> Scene {
    // A circuit with enhanced water gets the mirror the loader would give it.
    let behind_glass = crate::load::water::reflection(
        &track,
        oag_display::display::Water::Enhanced,
        "stand-in",
        oag_display::display::ReflectionResolution::Original,
        None,
        &mut Vec::new(),
    )
    .unwrap_or_default();
    Scene::new(
        device,
        queue,
        SceneBuild {
            track_model: track,
            liveries,
            collision_model: None,
            sky_model: None,
            pad_model: None,
            weapon_pad_model: weapon_pads,
            billboards,
            weapons_on: true,
            rocket_model: Some(triangle()),
            mine_model: Some(triangle()),
            bomb_model: Some(triangle()),
            cannon_model: Some(triangle()),
            plasma_blast_models: Default::default(),
            bomb_blast_models: Default::default(),
            leach_ball_model: None,
            shield_cockpit: None,
            flare: None,
            leach_beam_texture: None,
            ribbon_textures: crate::rocket_smoke::RibbonTextures::default(),
            noise: None,
            trail_blend: None,
            trail_shape: None,
            cannon: Default::default(),
            cloud_layer: None,
            format: wgpu::TextureFormat::Rgba8Unorm,
            size: (64, 64),
            anisotropy: Anisotropy::Off,
            visibility: None,
            msaa,
            scenery_sort,
            fog_volumes: Vec::new(),
            light: mesh_render::Light::stand_in(),
            circuit_lighting: oag_display::display::CircuitLighting::Original,
            probes: Default::default(),
            authored_fog: None,
            hd_bloom,
            omega_tonemap,
            wo_composite,
            zone_grade: None,
            shadows: Default::default(),
            behind_glass,
            disc_lod_bias: 0.0,
            spot_lamps: false,
            early: Default::default(),
        },
    )
    .expect("the scene builds")
}

/// A finished race's scene is lent to the watch of it (`Scene::start_over`), and HD's weapon
/// pads must then be as a new scene's: each keeps a place in the colour cycle that only the
/// frames drawn advance, so a kept one shows the watch's pads at another phase than a load
/// does (`docs/ui/replays.md`, "WATCH REPLAY without a load").
#[test]
fn starting_over_forgets_each_weapon_pads_place_in_the_colour_cycle() {
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let mut pads = triangle();
    pads.node_vertex_ranges = std::iter::once(0..3).collect();
    let mut scene = scene_with_billboards(
        &device,
        &queue,
        triangle(),
        &[livery()],
        oag_display::display::Msaa::Off,
        (None, None, None),
        Default::default(),
        Some(pads),
    );
    let cycle = oag_title::weapon_pad::Cycle {
        keyframes: &[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        keys_per_second: 3.0,
        scale: 1.0,
        cooling: [0.0; 3],
    };
    let drawable = scene.weapon_pad_drawable().expect("weapon pads");
    assert_eq!(drawable.pad_glow_held(), (None, 0), "a new scene");
    drawable.glow_weapon_pads(&queue, 114.0, &cycle, &[true]);
    assert_eq!(drawable.pad_glow_held(), (Some(114.0), 1));
    scene.start_over(&queue);
    let drawable = scene.weapon_pad_drawable().expect("weapon pads");
    assert_eq!(drawable.pad_glow_held(), (None, 0), "started over");
}

/// **Every drawable in a weapon pool shares one pipeline set.**
///
/// A pool is `MAX_PROJECTILES` drawables of one model, and each asks
/// `mesh_render::build` for the same pipelines. With the build cache open the
/// first compiles them and the other 127 reuse them; without it each compiles
/// its own, which measured about 7 MiB of resident memory per drawable - 8.4 GiB
/// for a Pulse race, on the `--screenshot` path that never opened the cache.
/// Fails if `Scene::new` stops opening it, whichever caller it comes from.
#[test]
fn a_weapon_pool_of_drawables_shares_one_set_of_gpu_resources() {
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let scene = bare_scene(&device, &queue);

    for (pool, (slots, shared)) in scene.weapon_pool_sharing().into_iter().enumerate() {
        assert_eq!(
            slots,
            if pool == 1 {
                oag_weapons::detonator::MAX_MINES
            } else {
                oag_weapons::projectile::MAX_PROJECTILES
            },
            "pool {pool} lost a slot"
        );
        assert!(shared, "pool {pool} gave every slot its own geometry copy");
    }
    let (asked, reused, distinct) = scene.build_cache();
    assert!(asked > 0, "no pipeline request went through the cache");
    assert!(
        distinct < 100,
        "{distinct} distinct pipelines for identical models: the cache is not sharing ({reused} of {asked} reused)"
    );
}

/// A scene build ends at its first checkpoint once the process is exiting, so the race build
/// does not hold the exit for a scene nobody will see (`oag_thread::gpu_workers`). `scene_over`
/// expects the build to succeed, so the stop is its panic. The stop is process-wide and one-way:
/// nextest runs this in a process of its own.
#[test]
fn a_scene_build_ends_once_the_process_is_exiting() {
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let _worker = oag_thread::gpu_workers::Guard::enter("scene-build-test");
    assert!(!oag_thread::gpu_workers::finish_within(
        std::time::Duration::ZERO
    ));
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        bare_scene(&device, &queue);
    }))
    .expect_err("a scene build in a process that is exiting ends early");
    let message = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or_default();
    assert!(message.contains("the process is exiting"), "{message}");
}

/// **A circuit's advert cards are what its placeholder quads sample.**
///
/// Builds the real scene of each disc's default circuit and counts the track
/// materials `Scene::new` pointed at a card. Drop the rebinding and every
/// placeholder shows its 8x8 digit stub (or, once stripped, nothing), and this
/// reads zero.
fn adverts_rebound(source: &str) -> Option<(usize, usize, usize)> {
    let built = built_race_scene(&oag_testdata::image(source)?)?;
    Some((built.wanted, built.rebound, built.wrapped))
}

/// One disc's default circuit, loaded and built into a real scene.
struct BuiltRace {
    wanted: usize,
    rebound: usize,
    wrapped: usize,
    /// `(pipelines carrying the title's every-texture LOD bias, all distinct)`.
    lod_biased: (usize, usize),
    track_material_bias: f32,
    speed_pad_pictures: usize,
    /// Each effect texture the load holds: its name, bias and authored levels below the base.
    effect_textures: Vec<(&'static str, f32, usize)>,
    /// Whether the particle sheet holds a level below its base, and the load report's
    /// lines for a sprite the sheet had no room for.
    sheet_chained: bool,
    /// Level 1 of the sheet at the middle of a chain-less sprite placed after the load.
    late_sprite_level_1: Option<[u8; 4]>,
    sheet_misses: Vec<String>,
    /// The bias the time-trial ghost's pipeline was built with.
    ghost_bias: Option<f32>,
}

fn built_race_scene(image: &std::path::Path) -> Option<BuiltRace> {
    let instance = wgpu::Instance::default();
    let adapter = oag_gpu::test_adapter::request(&instance)?;
    let (device, queue) = pollster::block_on(adapter.request_device(
        &mesh_render::device_descriptor("advert rebind test", &adapter),
    ))
    .ok()?;
    let loaded = crate::load(&crate::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        wingtip_contrails: crate::WingtipContrails::On { lender: None },
        no_effects: true,
        ..crate::Options::default()
    })
    .expect("loading the race");
    let track_material_bias = loaded.track_model.material_lod_bias;
    let speed_pad_pictures = loaded
        .track_model
        .textures
        .iter()
        .flatten()
        .filter(|texture| texture.label.to_ascii_lowercase().contains("speedpad"))
        .count();
    let disc_lod_bias = loaded.title.looks.every_texture_lod_levels();
    let effect_textures = [
        ("flare sprite", loaded.flare.as_ref()),
        ("ribbon noise", loaded.noise.as_ref()),
        ("ribbon shape", loaded.trail_shape.as_ref()),
        ("leach beam", loaded.leach_beam_texture.as_ref()),
        ("cannon bolt", loaded.cannon_quad_textures.0.as_ref()),
        ("cannon flash", loaded.cannon_quad_textures.1.as_ref()),
        (
            "wingtip contrail",
            loaded.ribbon_textures.wingtip.as_ref().map(|w| &w.texture),
        ),
    ]
    .into_iter()
    .filter_map(|(name, texture)| texture.map(|t| (name, t.lod_bias, t.mips.len())))
    .collect();
    let sheet_chained = loaded.view.effects.sheet().lower_pixels(1).is_some();
    let late_sprite_level_1 = {
        use oag_fx::psys::sprite::{SHEET_SIZE, Sprite};
        let mut effects = loaded.view.effects.clone();
        let rect = effects.place_sprite(&Sprite {
            width: 32,
            height: 32,
            rgba: [9u8, 8, 7, 6].repeat(32 * 32).into(),
            chain: None,
        });
        rect.zip(effects.sheet().lower_pixels(1))
            .and_then(|(rect, pixels)| {
                let middle = |a: f32, b: f32| ((a + b) / 2.0 * SHEET_SIZE as f32) as usize / 2;
                let at = (middle(rect[1], rect[3]) * (SHEET_SIZE as usize / 2)
                    + middle(rect[0], rect[2]))
                    * 4;
                pixels.get(at..at + 4)?.try_into().ok()
            })
    };
    let sheet_misses = loaded
        .report
        .iter()
        .filter(|line| line.contains("did not fit the sprite sheet"))
        .cloned()
        .collect();
    let served: Vec<u32> = loaded.billboards.adverts.iter().map(|c| c.slot).collect();
    let wanted = oag_mesh::gantry::placeholder_texture_slots(&loaded.track_model)
        .iter()
        .filter(|(_, number)| served.contains(number))
        .count();
    let mut scene = Scene::new(
        &device,
        &queue,
        SceneBuild {
            track_model: loaded.track_model,
            liveries: &[livery()],
            collision_model: None,
            sky_model: None,
            pad_model: None,
            weapon_pad_model: None,
            billboards: loaded.billboards,
            weapons_on: true,
            rocket_model: None,
            mine_model: None,
            bomb_model: None,
            cannon_model: None,
            plasma_blast_models: Default::default(),
            bomb_blast_models: Default::default(),
            leach_ball_model: None,
            shield_cockpit: None,
            flare: None,
            leach_beam_texture: None,
            ribbon_textures: crate::rocket_smoke::RibbonTextures::default(),
            noise: None,
            trail_blend: None,
            trail_shape: None,
            cannon: Default::default(),
            cloud_layer: None,
            format: wgpu::TextureFormat::Rgba8Unorm,
            size: (64, 64),
            anisotropy: Anisotropy::Off,
            visibility: None,
            msaa: oag_display::display::Msaa::Off,
            scenery_sort: oag_display::display::ScenerySort::Depth,
            fog_volumes: Vec::new(),
            light: mesh_render::Light::stand_in(),
            circuit_lighting: oag_display::display::CircuitLighting::Original,
            probes: Default::default(),
            authored_fog: None,
            hd_bloom: None,
            omega_tonemap: None,
            wo_composite: None,
            zone_grade: None,
            shadows: Default::default(),
            behind_glass: Default::default(),
            disc_lod_bias,
            spot_lamps: loaded.title.looks.spot_lamps.applies_everywhere(),
            early: Default::default(),
        },
    )
    .expect("the scene builds");
    scene.prepare_ghost(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8Unorm,
        oag_race::Mode::TimeTrial,
        &[livery()],
        None,
    );
    Some(BuiltRace {
        ghost_bias: scene.ghost_lod_bias(),
        wanted,
        rebound: scene.adverts_rebound(),
        wrapped: scene.adverts_wrapped(),
        lod_biased: scene.lod_biased_pipelines(),
        track_material_bias,
        speed_pad_pictures,
        effect_textures,
        sheet_chained,
        late_sprite_level_1,
        sheet_misses,
    })
}

/// **2048's loader biases every texture it loads, so every pipeline of its race does.**
///
/// Drop `Looks::every_texture_lod_bias` or `Scene::new`'s scope call and the pipelines carry
/// no `effect_lod_bias`; drop `material_lod_bias` and the circuit (speed pads are its own
/// submeshes) is left at 0.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007 and a GPU"]
fn v2048_biases_every_race_pipeline_and_its_circuit() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let Some(built) = built_race_scene(&source) else {
        return;
    };
    assert_eq!(built.track_material_bias, -1.5);
    assert!(built.speed_pad_pictures > 0, "no speed pad on the circuit");
    let (biased, all) = built.lod_biased;
    assert!(biased > 0, "no pipeline carries the bias");
    assert_eq!(
        biased, all,
        "{biased} of the {all} pipelines that read the bias carry it"
    );
    // The effect textures `oag_fx` draws take the same bias over their files' own chains.
    assert_eq!(
        built.effect_textures.len(),
        7,
        "{:?}",
        built.effect_textures
    );
    for (name, bias, mips) in &built.effect_textures {
        assert_eq!(*bias, -1.5, "{name}");
        assert!(*mips > 0, "{name} carries no chain");
    }
    assert!(
        built.sheet_chained,
        "the particle sheet holds no lower level"
    );
    assert_eq!(
        built.late_sprite_level_1,
        Some([9, 8, 7, 6]),
        "a sprite with no chain of its own has no lower level on the race's sheet"
    );
    assert!(built.sheet_misses.is_empty(), "{:?}", built.sheet_misses);
    // A ghost draws the hull's own textures through a pipeline of its own.
    assert_eq!(built.ghost_bias, Some(-1.5), "the ghost's hull pass");
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd and a GPU"]
fn pulse_psp_points_every_served_placeholder_at_its_card() {
    let Some((wanted, rebound, wrapped)) = adverts_rebound("data/images/pulse-psp-usa.chd") else {
        return;
    };
    assert!(wanted > 0, "the circuit authors no placeholder with a card");
    assert_eq!(rebound, wanted, "placeholders rebound to a card");
    assert_eq!(
        wrapped, wanted,
        "Pulse's card sampler wraps (measured: TEXWRAP 0 in a GE dump): its quads author UVs past 1 and negate V"
    );
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd and a GPU"]
fn pulse_ps2_points_every_served_placeholder_at_its_card() {
    let Some((wanted, rebound, wrapped)) = adverts_rebound("data/images/pulse-ps2-eu.chd") else {
        return;
    };
    assert!(wanted > 0, "the circuit authors no placeholder with a card");
    assert_eq!(rebound, wanted, "placeholders rebound to a card");
    assert_eq!(
        wrapped, wanted,
        "Pulse PS2's card sampler wraps (PSP measured TEXWRAP 0, PS2 by analogy): its quads author UVs past 1 and negate V"
    );
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU"]
fn hd_points_every_served_placeholder_at_its_card() {
    let Some((wanted, rebound, wrapped)) = adverts_rebound("data/images/hdfury-ps3-eu-dec.iso")
    else {
        return;
    };
    assert!(wanted > 0, "the circuit authors no placeholder with a card");
    assert_eq!(rebound, wanted, "placeholders rebound to a card");
    assert_eq!(
        wrapped, wanted,
        "RPCS3 2026-10-18: HD's track quads sample the card with address 0x60010101 (wrap)"
    );
}
