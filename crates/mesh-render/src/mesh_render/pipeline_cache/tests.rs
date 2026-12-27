//! What [`super::Scope`] actually caches, checked against the real `build()`
//! path rather than a synthetic descriptor - a hand-written key that happened
//! to agree with itself would prove nothing about the one `build` computes.
//!
//! Its own file rather than an inline `#[cfg(test)] mod`, per the 200-line
//! rule in `scripts/check-file-size.py`.

use super::{Kept, Scope, shared_shader_module};
use crate::mesh_render::{self, Anisotropy};
use oag_mesh::mesh::material::{Material, Surface};
use oag_mesh::mesh::{Bounds, DrawCall, GpuVertex, Model};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// `None` when there is no adapter, the same guard `mesh_render::tests` and
/// the `tests/*.rs` integration suite already use.
pub(in crate::mesh_render) fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let adapter = oag_gpu::test_adapter::request(&instance)?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()
}

/// A device whose `max_buffer_size` is `ceiling`, or `None` where there is no adapter.
pub(in crate::mesh_render) fn device_with_ceiling(
    ceiling: u64,
) -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let adapter = oag_gpu::test_adapter::request(&instance)?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_limits: wgpu::Limits {
            max_buffer_size: ceiling,
            ..wgpu::Limits::default()
        },
        ..Default::default()
    }))
    .ok()
}

fn vertex(position: [f32; 3]) -> GpuVertex {
    GpuVertex {
        quake: 0.0,
        position,
        normal: [0.0, 0.0, 1.0],
        colour: [1.0, 1.0, 1.0, 1.0],
        texcoord: [0.0, 0.0],
        lightmap_texcoord: [0.0, 0.0],
        lit: 0.0,
        anim: 0,
        xform: 0,
        sun_mask: 1.0,
        slots: oag_mesh::mesh::slots::DEFAULT,
        specular_exponent: oag_mesh::mesh::DEFAULT_SPECULAR_EXPONENT,
        glow: 0.0,
        texcoord2: [0.0, 0.0],
        tangent: 0,
        depth_bias: 0.0,
    }
}

/// A one-triangle model - enough to build a real `Built` without a `.vex`.
pub(in crate::mesh_render) fn triangle_model() -> Model {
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
        label: "pipeline_cache test triangle".into(),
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
                centre: [0.0, 0.0, 0.5],
                radius: 1.5,
            },
            node: None,
            chunk: None,
            alpha_test_ref: None,
        }],
        alpha_tested_draws: Vec::new(),
        transparent_draws: Vec::new(),
        textures: Vec::new(),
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
        materials: Vec::new(),
        vertices: vec![
            vertex([-0.8, -0.8, 0.5]),
            vertex([0.8, -0.8, 0.5]),
            vertex([0.0, 0.8, 0.5]),
        ],
    }
}

pub(in crate::mesh_render) fn build_once(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    model: &Model,
) -> mesh_render::Built {
    mesh_render::build(
        device,
        queue,
        model,
        mesh_render::BuildOptions {
            anisotropy: Anisotropy::Off,
            velocity: mesh_render::Velocity::Write,
            receives_shadow: mesh_render::ShadowReceiver::Never,
            ..mesh_render::BuildOptions::new(FORMAT)
        },
    )
    .expect("building the mesh pipeline")
}

/// Two `build()` calls for the same kind of drawable, inside one open
/// [`Scope`], must hand back the identical shader module and the identical
/// opaque pipeline - `wgpu::RenderPipeline` and `wgpu::ShaderModule` both
/// compare by the handle they wrap, not their contents, so this is the same
/// check a stale-cache bug would fail.
#[test]
fn two_identical_builds_share_the_shader_and_the_pipeline_inside_one_scope() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let model = triangle_model();

    let scope = Scope::open();
    let first = build_once(&device, &queue, &model);
    let second = build_once(&device, &queue, &model);
    drop(scope);

    assert_eq!(
        first.pipeline, second.pipeline,
        "the second call should have reused the first's opaque pipeline"
    );
    assert_eq!(
        first.alpha_test_pipeline, second.alpha_test_pipeline,
        "the second call should have reused the first's cutout pipeline"
    );
}

/// The counts a scope reports back what actually happened: two `build()`
/// calls for the same drawable ask for the shared shader module many times
/// (once up front, once per pipeline built from it) and every one past the
/// first is a hit, and the two calls' pipelines collapse to as many distinct
/// ones as one `build()` call alone creates - the second call reuses every
/// single one of them.
#[test]
fn scope_counts_a_hit_for_every_call_past_the_first() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let model = triangle_model();

    let scope = Scope::open();
    build_once(&device, &queue, &model);
    let (shader_calls_after_one, shader_hits_after_one) = scope.shader_counts();
    let (pipeline_calls_after_one, pipeline_hits_after_one, pipelines_after_one) =
        scope.pipeline_counts();
    assert_eq!(pipeline_hits_after_one, 0, "the first build hits nothing");

    build_once(&device, &queue, &model);
    let (shader_calls, shader_hits) = scope.shader_counts();
    let (pipeline_calls, pipeline_hits, pipelines) = scope.pipeline_counts();

    assert!(
        shader_calls > shader_calls_after_one,
        "a second build must ask for the shared module again"
    );
    assert!(
        shader_hits > shader_hits_after_one,
        "and every one of those asks past the very first must be a hit"
    );
    // The second build asks for exactly the set of pipelines the first one
    // did, and every one of them is now cached, so it doubles the call count
    // and turns the first build's own pipeline count into hits, without
    // creating anything new.
    assert_eq!(pipeline_calls, 2 * pipeline_calls_after_one);
    assert_eq!(pipeline_hits as usize, pipelines_after_one);
    assert_eq!(
        pipelines, pipelines_after_one,
        "the second build must not have created any pipeline the first did not"
    );
}

/// Outside a [`Scope`], `build()` keeps its old behaviour exactly: a fresh
/// shader module and fresh pipelines every call, so a caller that builds one
/// model at a time - the viewer, every other test in this crate - is
/// unaffected by this cache existing at all.
#[test]
fn with_no_scope_open_every_build_creates_its_own_shader_and_pipelines() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let model = triangle_model();

    let first = build_once(&device, &queue, &model);
    let second = build_once(&device, &queue, &model);

    assert_ne!(
        first.pipeline, second.pipeline,
        "with no scope open, nothing should be shared"
    );

    let a = shared_shader_module(&device, false);
    let b = shared_shader_module(&device, false);
    assert_ne!(a, b, "with no scope open, the shader module is not cached");
}

/// Two models naming one decoded texture - a team's craft - upload it once
/// inside a scope, and a model naming a *different* texture uploads its own.
#[test]
fn a_texture_shared_by_two_models_is_uploaded_once_per_scope() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let shared = std::sync::Arc::new(oag_mesh::mesh::ModelTexture::rgba8(
        "shared".into(),
        1,
        1,
        vec![255; 4],
        None,
    ));
    let other = std::sync::Arc::new(oag_mesh::mesh::ModelTexture::rgba8(
        "other".into(),
        1,
        1,
        vec![0; 4],
        None,
    ));
    let mut a = triangle_model();
    a.textures = vec![Some(shared.clone())];
    let mut b = triangle_model();
    b.textures = vec![Some(shared.clone())];
    let mut c = triangle_model();
    c.textures = vec![Some(other)];

    let scope = Scope::open();
    build_once(&device, &queue, &a);
    build_once(&device, &queue, &b);
    build_once(&device, &queue, &c);
    assert_eq!(scope.texture_counts(), (3, 1), "3 asked for, 1 reused");
}

/// An adapter without `TEXTURE_COMPRESSION_BC` gets a decoded picture from a
/// BC7 chain rather than nothing - the default device asks for no features.
#[test]
fn a_bc7_chain_uploads_on_a_device_without_block_compression() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    assert!(
        !device
            .features()
            .contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
    );
    let texture = oag_mesh::mesh::ModelTexture {
        label: "bc7".into(),
        width: 4,
        height: 4,
        texels: oag_mesh::mesh::Texels::Blocks {
            format: oag_mesh::mesh::BlockFormat::Bc7,
            levels: vec![vec![1; 16]],
        },
        mip_count: None,
        lod_code: 0.0,
    };
    let view = crate::mesh_render::texture::upload(&device, &queue, &texture, false);
    drop(view);
}

/// A scene lit by any rig but Omega's compiles the nova curve out of every
/// pipeline it builds, and one lit by Omega's - or no scene at all - keeps
/// `mesh.wesl`'s live default.
#[test]
fn lit_by_compiles_the_nova_curve_out_only_under_a_rig_that_never_takes_it() {
    assert_eq!(
        super::scope_constants(),
        Vec::new(),
        "no scope, no constants"
    );

    let authored =
        mesh_render::Light::authored([0.0, 1.0, 0.0], [1.0; 3], [0.0; 3], [1.0; 3], [1.0; 3], 1.0);
    let scope = Scope::open();
    scope.lit_by(&authored.with_nova_prelit(1.4, 0.2, 1.5));
    assert_eq!(super::scope_constants(), Vec::new());
    drop(scope);

    assert!(!super::scope_rig_is_on(), "no scope, no rig");
    let scope = Scope::open();
    assert!(!super::scope_rig_is_on(), "a scope told of no light");
    scope.lit_by(&authored);
    assert_eq!(super::scope_constants(), vec![("nova_prelit", 0.0)]);
    assert!(super::scope_rig_is_on(), "an authored rig is on");
    drop(scope);

    // A rig whose specular scale is zero (2048's and Omega's circuits author none) drops the
    // generic specular, which is a product with it.
    let scope = Scope::open();
    let mut matte = authored;
    matte.specular_scale = 0.0;
    scope.lit_by(&matte);
    assert_eq!(
        super::scope_constants(),
        vec![("nova_prelit", 0.0), ("rig_specular", 0.0)]
    );
    drop(scope);

    // A stand-in light has no rig at all, so that path goes as well, and its specular with it.
    let scope = Scope::open();
    scope.lit_by(&mesh_render::Light::stand_in());
    assert_eq!(
        super::scope_constants(),
        vec![
            ("nova_prelit", 0.0),
            ("light_rig", 0.0),
            ("rig_specular", 0.0)
        ]
    );
    assert!(!super::scope_rig_is_on(), "a stand-in is no rig");
    drop(scope);
    assert_eq!(
        super::scope_constants(),
        Vec::new(),
        "closed with its scope"
    );
}

/// A race with no Zone grade compiles the recolour out; a Zone race keeps the uniform deciding.
#[test]
fn zoned_compiles_the_recolour_out_only_outside_a_zone_race() {
    let scope = Scope::open();
    scope.zoned(true);
    assert_eq!(super::scope_constants(), Vec::new());
    drop(scope);

    let scope = Scope::open();
    scope.zoned(false);
    assert_eq!(super::scope_constants(), vec![("zone_race", 0.0)]);
}

/// A race no spot lamp can reach compiles the lamps out, one that a lamp can reach keeps the
/// table deciding, and the mesh shader reads the override.
#[test]
fn spot_lamps_compiles_the_lamps_out_only_where_none_can_reach() {
    let scope = Scope::open();
    scope.spot_lamps(true);
    assert_eq!(super::scope_constants(), Vec::new());
    drop(scope);

    let scope = Scope::open();
    scope.spot_lamps(false);
    assert_eq!(super::scope_constants(), vec![("spot_lamps", 0.0)]);
    assert!(
        super::OVERRIDE_READS
            .iter()
            .flat_map(|table| table.iter())
            .any(|(_, reads)| reads.contains(&"spot_lamps")),
        "no entry point reads it"
    );
}

/// A craft's build keys its pipelines as any other's where the scope already compiles Zone out,
/// whatever constants the scope added after that one.
#[test]
fn a_craft_shares_the_pipelines_of_a_scope_with_later_constants() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let model = triangle_model();

    let scope = Scope::open();
    scope.zoned(false);
    scope.spot_lamps(false);
    build_once(&device, &queue, &model);
    let (_, _, distinct) = scope.pipeline_counts();
    scope.craft(true);
    build_once(&device, &queue, &model);
    assert_eq!(scope.pipeline_counts().2, distinct, "a second copy");
}

/// A PS3 model whose draw carries `culled` gets the culling twin of the opaque,
/// prepass and cutout pipelines, and so does a `.vex` model whose loader said to
/// honour its batches' own bit (`Model::per_batch_cull`); a `.vex` model left at
/// the default and one with no culled draw do not, so those stay on the
/// model-wide `cull_back` and nothing else changes.
#[test]
fn only_a_model_with_state_or_batch_cull_and_a_culled_draw_builds_the_culling_twin() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let mut model = triangle_model();
    assert!(build_once(&device, &queue, &model).culled.is_none());
    model.draws[0].culled = true;
    assert!(
        build_once(&device, &queue, &model).culled.is_none(),
        "no material state and no per-batch cull: a `.vex` model keeps the model-wide switch"
    );
    model.per_batch_cull = true;
    assert!(
        build_once(&device, &queue, &model).culled.is_some(),
        "a `.vex` circuit whose title honours the batch bit gets the culling twin"
    );
    model.draws[0].culled = false;
    assert!(
        build_once(&device, &queue, &model).culled.is_none(),
        "with no culled draw there is nothing for the twin to draw"
    );
    model.per_batch_cull = false;
    model.draws[0].culled = true;
    model.material_state = vec![0x10];
    assert!(build_once(&device, &queue, &model).culled.is_some());
    model.draws[0].culled = false;
    assert!(build_once(&device, &queue, &model).culled.is_none());
}

/// Two builds a frame apart, each in its own [`Kept::build`], share the pipelines the first
/// compiled, and nothing stays open on the thread between them.
#[test]
fn a_kept_cache_shares_pipelines_across_separate_builds_and_leaves_no_scope_open() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let model = triangle_model();
    let mut kept = Kept::default();

    let first = kept.build(|| build_once(&device, &queue, &model));
    let compiled = kept.pipelines();
    assert!(compiled > 0, "the first build compiles into the kept cache");
    assert!(
        super::CACHE.with(|cell| cell.borrow().is_none()),
        "no scope stays open between builds"
    );
    let second = kept.build(|| build_once(&device, &queue, &model));

    assert_eq!(first.pipeline, second.pipeline);
    assert_eq!(first.alpha_test_pipeline, second.alpha_test_pipeline);
    assert_eq!(
        kept.pipelines(),
        compiled,
        "the second build compiled nothing new"
    );
}

/// Inside an open [`Scope`] a kept cache defers to it and is left untouched.
#[test]
fn a_kept_cache_defers_to_an_open_scope() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let model = triangle_model();
    let mut kept = Kept::default();

    let scope = Scope::open();
    kept.build(|| build_once(&device, &queue, &model));
    let (_, _, in_scope) = scope.pipeline_counts();
    drop(scope);

    assert!(in_scope > 0, "the build went to the open scope");
    assert_eq!(kept.pipelines(), 0, "and not to the kept cache");
}

/// A build stops between its pipeline sets once the process is exiting, instead of making the
/// rest for a scene nobody will see (`oag_thread::gpu_workers`). The stop is process-wide and
/// one-way, so this is the only test here that sets it (nextest runs each in a process of its
/// own).
#[test]
fn a_build_ends_between_pipeline_sets_once_the_process_is_exiting() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let model = triangle_model();
    let _worker = oag_thread::gpu_workers::Guard::enter("pipeline-cache-test");
    assert!(!oag_thread::gpu_workers::finish_within(
        std::time::Duration::ZERO
    ));
    let error = mesh_render::build(
        &device,
        &queue,
        &model,
        mesh_render::BuildOptions {
            anisotropy: Anisotropy::Off,
            velocity: mesh_render::Velocity::Write,
            receives_shadow: mesh_render::ShadowReceiver::Never,
            ..mesh_render::BuildOptions::new(FORMAT)
        },
    )
    .expect_err("a build in a process that is exiting ends early");
    assert!(error.to_string().contains("exiting"), "{error:#}");
}

/// The threaded twin of the test above: what a build had already handed its workers when the
/// process began to exit is not compiled, so leaving during a load does not wait out the queue.
#[test]
fn queued_compiles_are_skipped_once_the_process_is_exiting() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let model = triangle_model();
    let scope = Scope::open();
    scope.compile_on_workers(2);
    let _worker = oag_thread::gpu_workers::Guard::enter("pipeline-cache-test");
    assert!(!oag_thread::gpu_workers::finish_within(
        std::time::Duration::ZERO
    ));
    let _ = mesh_render::build(
        &device,
        &queue,
        &model,
        mesh_render::BuildOptions {
            anisotropy: Anisotropy::Off,
            velocity: mesh_render::Velocity::Write,
            receives_shadow: mesh_render::ShadowReceiver::Never,
            ..mesh_render::BuildOptions::new(FORMAT)
        },
    );
    let (on_workers, _) = scope.finish_compiles();
    let held = scope.described_pipelines();
    assert!(
        on_workers > 0,
        "the build should have handed out its first set"
    );
    assert!(
        held.iter().all(|(_, created)| !created),
        "nothing compiled once the process is exiting: {held:?}"
    );
}

/// One scene's build inside a [`Kept::build`], with its scope pinned to a Zone race or not.
fn kept_scene(
    kept: &mut Kept,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    model: &Model,
    zone: bool,
) -> (u32, u32, usize) {
    kept.build(|| {
        let scope = Scope::open();
        scope.zoned(zone);
        build_once(device, queue, model);
        scope.pipeline_counts()
    })
}

/// A scope opened inside a kept build starts from the kept pipelines, compiles none of them
/// again, and hands them back when it drops (the race scenes across races).
#[test]
fn a_scope_inside_a_kept_build_reuses_the_last_scenes_pipelines() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let model = triangle_model();
    let mut kept = Kept::default();

    let (_, _, first_built) = kept_scene(&mut kept, &device, &queue, &model, false);
    assert!(first_built > 0, "the first scene compiles");
    assert_eq!(
        kept.pipelines(),
        first_built,
        "and hands its pipelines back"
    );
    let (calls, hits, second_built) = kept_scene(&mut kept, &device, &queue, &model, false);
    assert_eq!(second_built, 0, "the second scene compiles nothing");
    assert_eq!(calls, hits, "every ask is answered from the kept cache");
    assert!(
        super::CACHE.with(|cell| cell.borrow().is_none()),
        "no scope stays open between scenes"
    );
}

/// `trim` keeps the latest build's pipelines first, and with `latest_only` nothing else.
#[test]
fn trimming_a_kept_cache_drops_the_least_recently_asked_for_pipelines() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let model = triangle_model();
    let mut kept = Kept::default();
    let (_, _, zoned) = kept_scene(&mut kept, &device, &queue, &model, true);
    let (_, _, plain) = kept_scene(&mut kept, &device, &queue, &model, false);
    assert!(
        plain > 0,
        "the second scene's constants make pipelines of its own"
    );
    assert_eq!(kept.pipelines(), zoned + plain);

    let mut capped = std::mem::take(&mut kept);
    capped.trim(plain, false);
    assert_eq!(capped.pipelines(), plain, "the cap drops the older scene's");
    let (_, _, again) = kept_scene(&mut capped, &device, &queue, &model, false);
    assert_eq!(again, 0, "and keeps the latest scene's");

    let (_, _, _) = kept_scene(&mut capped, &device, &queue, &model, true);
    capped.trim(usize::MAX, true);
    assert_eq!(
        capped.pipelines(),
        zoned,
        "latest_only keeps what the last build asked for"
    );
    capped.trim(0, false);
    assert_eq!(capped.pipelines(), 0);
}

/// What a scene compiles later through [`Kept::build_more`] (its foliage, on a worker) reuses the
/// kept pipelines and counts as that scene's, so `latest_only` keeps it with the rest.
#[test]
fn a_later_build_for_the_same_scene_is_kept_with_its_set() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let model = triangle_model();
    let mut kept = Kept::default();
    let (_, _, zoned) = kept_scene(&mut kept, &device, &queue, &model, true);
    let reused = kept.build_more(|| {
        build_once(&device, &queue, &model);
        kept_built()
    });
    assert_eq!(
        reused,
        Some(0),
        "the scene's pipelines are reused, none compiled"
    );
    let plain = kept.build_more(|| {
        let scope = Scope::open();
        scope.zoned(false);
        build_once(&device, &queue, &model);
        scope.pipeline_counts().2
    });
    assert!(plain > 0, "other constants compile pipelines of their own");
    kept.trim(usize::MAX, true);
    assert_eq!(
        kept.pipelines(),
        zoned + plain,
        "latest_only keeps the later build's pipelines with the scene's"
    );
}

/// What the cache open on this thread compiled itself, outside any [`Scope`].
fn kept_built() -> Option<u32> {
    super::CACHE.with(|cell| cell.borrow().as_ref().map(|cache| cache.built))
}

/// The pipelines a scope compiles on workers are the ones it would create inline: the same set
/// by key, and every one created once the scope has waited. The frame they draw is checked in
/// `tests/threaded_pipelines.rs`.
#[test]
fn pipelines_compiled_on_workers_are_the_ones_built_inline() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let model = triangle_model();
    let build = |workers: usize| {
        let scope = Scope::open();
        scope.compile_on_workers(workers);
        build_once(&device, &queue, &model);
        let (on_workers, _) = scope.finish_compiles();
        let built = scope.pipeline_counts().2;
        (scope.described_pipelines(), on_workers, built)
    };
    let (inline_set, inline_workers, inline_built) = build(0);
    let (set, on_workers, built) = build(2);
    assert_eq!(inline_workers, 0, "no workers asked for, none used");
    assert!(
        built > 1,
        "the build should create several pipelines, made {built}"
    );
    assert_eq!(
        on_workers as usize, built,
        "every pipeline the threaded scope created came from a worker"
    );
    assert_eq!(built, inline_built, "as many pipelines either way");
    assert_eq!(set, inline_set, "the same pipelines by key");
    assert!(
        set.iter().all(|(_, ready)| *ready),
        "all created once waited for"
    );
}

/// A craft whose rows name a program, but none of the circuit-only ones, is told which three to
/// compile out (`specialise::late_codes_off_circuit`).
#[test]
fn a_craft_with_program_rows_is_told_the_circuit_only_programs_are_absent() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let mut model = triangle_model();
    for vertex in &mut model.vertices {
        vertex.slots |= 1 << oag_mesh::mesh::slots::MATERIAL_SHIFT;
    }
    model.materials = vec![Material::of(Surface::BwGlass)];

    let scope = Scope::open();
    scope.craft(true);
    build_once(&device, &queue, &model);
    let gone = 1 << (59 - 32) | 1 << (62 - 32) | 1 << (63 - 32);
    let told = f64::from(!gone as u32).to_bits();
    let (with, all) = super::with_open_cache(|cache| {
        let keys = cache.pipelines.keys();
        let reading = keys.filter(|key| {
            super::OVERRIDE_READS
                .iter()
                .flat_map(|table| table.iter())
                .any(|(entry, reads)| {
                    *entry == key.fragment_entry && reads.contains(&"program_codes_hi")
                })
        });
        reading.fold((0, 0), |(with, all), key| {
            let has = key
                .constants
                .iter()
                .any(|&(name, value)| name == "program_codes_hi" && value == told);
            (with + u32::from(has), all + 1)
        })
    });
    drop(scope);
    assert!(all > 0, "no pipeline reads the mask");
    assert_eq!(with, all);
}
