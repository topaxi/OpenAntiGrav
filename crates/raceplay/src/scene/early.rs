//! A race scene's mesh pipelines asked for by the load as it finishes, rather than by
//! [`super::Scene::new`] drawable by drawable once the race build has started.
//!
//! A cold race build waits on the driver compiling its pipelines (`scene: pipeline compiles`),
//! which starts only as `Scene::new` reaches each drawable. Every pipeline is a function of its
//! model, the scope's light and settings and the scene target, not of any texture, so
//! [`request`] runs `mesh_render::build`'s pipeline half for the scene's mesh drawables on the
//! `race-load` thread and hands the compiling pipelines to the scene build in [`EarlyPipelines`],
//! whose scope opens on them (`docs/architecture/load-time.md`, "Sixteenth round"). A drawable
//! the load did not ask for, or asked for with other settings, compiles in `Scene::new` as
//! before: an early request that misses costs its compile and nothing else.

use super::*;

/// What a scene's mesh pipelines are built against besides each model and the scope: the
/// scene target and the samples and filter of every drawable.
#[derive(Debug, Clone, Copy)]
pub(super) struct Targets {
    pub(super) format: wgpu::TextureFormat,
    pub(super) store: oag_gpu::formats::SceneStore,
    pub(super) anisotropy: Anisotropy,
    pub(super) sample_count: u32,
}

impl Targets {
    /// A scene drawable that writes its own velocity and casts into the scene's depth: a weapon
    /// body, a pad, the collision soup.
    pub(super) fn written<'a>(
        &self,
        zone: &'a mesh_render::zone::StageArt,
        shadow_maps: mesh_render::ShadowMaps<'a>,
    ) -> mesh_render::BuildOptions<'a> {
        mesh_render::BuildOptions {
            store: self.store,
            anisotropy: self.anisotropy,
            sample_count: self.sample_count,
            depth: mesh_render::Depth::Scene,
            zone,
            shadow_maps,
            velocity: mesh_render::Velocity::Write,
            bindless: true,
            ..mesh_render::BuildOptions::new(self.format)
        }
    }

    /// A craft hull: as [`Self::written`], its velocity gated.
    pub(super) fn craft<'a>(
        &self,
        zone: &'a mesh_render::zone::StageArt,
        shadow_maps: mesh_render::ShadowMaps<'a>,
    ) -> mesh_render::BuildOptions<'a> {
        mesh_render::BuildOptions {
            velocity: mesh_render::Velocity::Gated,
            ..self.written(zone, shadow_maps)
        }
    }

    /// The sky: drawn at infinity with the depth test off, so it reads no shadow map (a shadow on
    /// it is a dark patch hanging in the air).
    pub(super) fn sky<'a>(
        &self,
        zone: &'a mesh_render::zone::StageArt,
        shadow_maps: mesh_render::ShadowMaps<'a>,
    ) -> mesh_render::BuildOptions<'a> {
        mesh_render::BuildOptions {
            depth: mesh_render::Depth::Sky,
            receives_shadow: mesh_render::ShadowReceiver::Never,
            ..self.written(zone, shadow_maps)
        }
    }

    /// The cockpit half of the shield, on the shell's additive blend, written into the glow mask.
    pub(super) fn shield_cockpit<'a>(
        &self,
        zone: &'a mesh_render::zone::StageArt,
        shadow_maps: mesh_render::ShadowMaps<'a>,
    ) -> mesh_render::BuildOptions<'a> {
        mesh_render::BuildOptions {
            blend: exhaust::BLEND,
            glow: mesh_render::GlowMask::Written,
            ..self.written(zone, shadow_maps)
        }
    }

    /// The circuit: a craft's options, plus the depth prepass and both shadow maps read.
    pub(super) fn track<'a>(
        &self,
        zone: &'a mesh_render::zone::StageArt,
        shadow_maps: mesh_render::ShadowMaps<'a>,
    ) -> mesh_render::BuildOptions<'a> {
        mesh_render::BuildOptions {
            // **The one receiver of the coverage map**, which is what Wipeout
            // HD's own materials say: the track surface declares
            // `shadowMapTex` and a craft's does not. It reads the `mapped`
            // tier's depth map too, hence `Both`.
            receives_shadow: mesh_render::ShadowReceiver::Both,
            prepass: true,
            ..self.craft(zone, shadow_maps)
        }
    }

    /// The scene target a race with these post chains draws into, and what it stores, given the
    /// caller's `format`: what [`hd_chain::build`], [`hd_chain::build_omega`] and
    /// [`hd_chain::build_wo`] come to when each chain they are given builds.
    pub(super) fn of(
        format: wgpu::TextureFormat,
        msaa: oag_display::display::Msaa,
        anisotropy: Anisotropy,
        chains: Chains<'_>,
    ) -> Self {
        let (format, store) = match chains {
            Chains {
                hd_bloom: Some(hd), ..
            } => (
                oag_gpu::formats::scene_format(hd.store, hd.eight_bit),
                hd.store,
            ),
            Chains {
                omega_tonemap: Some(omega),
                ..
            } => (oag_gpu::formats::SCENE_FORMAT, omega.store),
            Chains { wo: true, .. } => (
                oag_gpu::formats::SCENE_FORMAT,
                oag_gpu::formats::SceneStore::Squared,
            ),
            _ => (format, oag_gpu::formats::SceneStore::Computed),
        };
        Self {
            format,
            store,
            anisotropy,
            sample_count: msaa.samples(),
        }
    }
}

/// The post chains a circuit authors, which decide the scene target.
#[derive(Debug, Clone, Copy)]
pub(super) struct Chains<'a> {
    pub(super) hd_bloom: Option<&'a oag_post::hd_bloom::Params>,
    pub(super) omega_tonemap: Option<&'a oag_post::omega_tonemap::Params>,
    pub(super) wo: bool,
}

/// What every pipeline of a race scene's [`mesh_render::BuildCacheScope`] is specialised on.
#[derive(Debug, Clone, Copy)]
pub(super) struct Lighting<'a> {
    pub(super) light: &'a mesh_render::Light,
    pub(super) scenery_sort: oag_display::display::ScenerySort,
    pub(super) disc_lod_bias: f32,
    pub(super) circuit_lighting: oag_display::display::CircuitLighting,
    pub(super) zone_grade: Option<&'a crate::zone_grade::ZoneGrade>,
}

impl Lighting<'_> {
    /// Sets `scope` up for a race scene: its compile workers and every setting its pipelines are
    /// specialised on. The load's early scope and the scene's own both go through here, so the
    /// pipelines one asks for are the ones the other finds.
    pub(super) fn configure(&self, scope: &mesh_render::BuildCacheScope) {
        // The driver compiles each pipeline on the thread that asks, so the scene's pipelines
        // compile on workers while the build goes on, and are waited for in `Scene::new`
        // (`docs/architecture/load-time.md`, "Fourteenth round").
        scope.compile_on_workers(mesh_render::BuildCacheScope::default_workers());
        scope.lit_by(self.light);
        scope.defer_foliage(!self.scenery_sort.writes_foliage_depth());
        scope.every_texture_lod_bias(self.disc_lod_bias);
        scope.simplified_lighting(self.circuit_lighting.is_simplified());
        scope.zoned(self.zone_grade.is_some());
        scope.zone_stage_light(
            self.zone_grade
                .is_some_and(crate::zone_grade::ZoneGrade::lights_every_stage),
        );
    }
}

/// The scene settings a load needs to ask for the scene's pipelines: what the scene build that
/// follows will be given from the player's settings rather than from the load.
#[derive(Debug, Clone)]
pub struct SceneTarget {
    /// The caller's own target format, before any post chain switches it.
    pub format: wgpu::TextureFormat,
    pub msaa: oag_display::display::Msaa,
    pub anisotropy: Anisotropy,
    pub scenery_sort: oag_display::display::ScenerySort,
    /// The pipelines kept across races, which the scene build opens inside: the early pass
    /// opens inside it too, so a pipeline the last race compiled is not compiled again.
    pub kept: Option<std::sync::Arc<std::sync::Mutex<mesh_render::KeptBuildCache>>>,
}

/// The pipelines a load asked for, compiling, for the scene build to open its scope on
/// ([`mesh_render::BuildCacheScope::open_with`]). Dropping it waits for the compiles.
#[derive(Debug, Default)]
pub struct EarlyPipelines {
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) early: Option<mesh_render::EarlyPipelines>,
}

impl EarlyPipelines {
    /// What the scene's scope opens on.
    pub(super) fn take(self) -> Option<mesh_render::EarlyPipelines> {
        #[cfg(not(target_arch = "wasm32"))]
        return self.early;
        #[cfg(target_arch = "wasm32")]
        None
    }
}

/// Which of the load's passes ask (`OAG_EARLY_PIPELINES`): `0` neither, `craft` only the
/// craft pass at the staging, `end` only the pass at the load's end; anything else both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Passes {
    Craft,
    End,
    Both,
}

impl Passes {
    fn read() -> Option<Self> {
        match std::env::var("OAG_EARLY_PIPELINES").as_deref() {
            Ok("0") => None,
            Ok("craft") => Some(Self::Craft),
            Ok("end") => Some(Self::End),
            _ => Some(Self::Both),
        }
    }
}

thread_local! {
    /// The device and settings [`arm`] hands the load on this thread.
    static ARMED: std::cell::RefCell<Option<(wgpu::Device, wgpu::Queue, SceneTarget, Passes)>> =
        const { std::cell::RefCell::new(None) };
}

/// While alive, a load on this thread asks for its scene's pipelines through `device`.
#[derive(Debug)]
pub struct Armed {
    _private: (),
}

impl Drop for Armed {
    fn drop(&mut self) {
        ARMED.with(|cell| cell.borrow_mut().take());
    }
}

/// Arms the early passes for the load about to run on this thread: its scene will be built from
/// `device` with `target`. Off with `OAG_EARLY_PIPELINES=0`, the scene then asking for every
/// pipeline itself.
#[must_use]
pub fn arm(device: &wgpu::Device, queue: &wgpu::Queue, target: SceneTarget) -> Option<Armed> {
    let passes = Passes::read()?;
    ARMED.with(|cell| {
        *cell.borrow_mut() = Some((device.clone(), queue.clone(), target, passes));
    });
    Some(Armed { _private: () })
}

/// What the circuit's staging decides for every pipeline of the scene, owned, so the craft pass
/// can carry it to its own thread.
#[derive(Debug, Clone)]
pub(crate) struct Staged {
    pub(crate) light: mesh_render::Light,
    pub(crate) circuit_lighting: oag_display::display::CircuitLighting,
    pub(crate) disc_lod_bias: f32,
    pub(crate) zone_grade: Option<crate::zone_grade::ZoneGrade>,
    pub(crate) hd_bloom: Option<oag_post::hd_bloom::Params>,
    pub(crate) omega_tonemap: Option<oag_post::omega_tonemap::Params>,
    pub(crate) wo: bool,
}

/// Copies of the craft and weapon models whose pipelines the craft pass asks for. Each is final
/// once the staging is read, on a title whose later load steps leave them alone (see
/// [`start_craft`]).
#[derive(Debug, Default)]
pub(crate) struct CraftModels {
    pub(crate) hulls: Vec<Model>,
    pub(crate) shields: Vec<Model>,
    pub(crate) absorb_shells: Vec<Model>,
    pub(crate) weapons: Vec<Model>,
}

/// The craft pass, asking on a thread of its own while the load goes on.
#[derive(Debug)]
pub(crate) struct Started {
    #[cfg(not(target_arch = "wasm32"))]
    task: oag_thread::Task<mesh_render::EarlyPipelines>,
}

/// Starts the craft pass where a load on this thread was [`arm`]ed for it: the hulls, the
/// per-slot shields and absorb shells, and the weapon bodies `models` copies, asked for on a
/// thread of its own once `staged` is read, so they compile while the circuit loads. `models` is
/// only called when the pass runs. The caller starts it only where no later load step rewrites
/// those models (Pulse's glow stamp and hull lights, the PS2's glow rule); a model rewritten
/// anyway is only a compile the scene does not use.
pub(crate) fn start_craft(
    staged: &Staged,
    models: impl FnOnce() -> CraftModels,
) -> Option<Started> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (staged, models);
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (device, queue, target, passes) = ARMED.with(|cell| cell.borrow().clone())?;
        if passes == Passes::End {
            return None;
        }
        let (staged, models) = (staged.clone(), models());
        let guard = oag_thread::gpu_workers::Guard::enter("scene-pipeline-requests");
        let task = oag_thread::Task::spawn("scene-pipeline-requests", move || {
            guard.hold_to_thread_end();
            in_kept(&target, None, |scope| {
                ask_for_craft(&device, &queue, &target, &staged, &models, scope);
            })
        });
        Some(Started { task })
    }
}

/// Runs `ask` in a scope opened on `prior`, inside the kept cache where there is one, and
/// detaches what it asked for.
#[cfg(not(target_arch = "wasm32"))]
fn in_kept(
    target: &SceneTarget,
    prior: Option<mesh_render::EarlyPipelines>,
    ask: impl FnOnce(&mesh_render::BuildCacheScope),
) -> mesh_render::EarlyPipelines {
    let run = || {
        let scope = mesh_render::BuildCacheScope::open_with(prior);
        ask(&scope);
        scope.detach()
    };
    match &target.kept {
        Some(kept) => kept
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .build(run),
        None => run(),
    }
}

/// Joins the craft pass, if `craft` started, and asks for the pipelines of the rest of
/// `loaded`'s mesh drawables (the sky, the track, the pads, the cockpit shield) on top where the
/// end pass is armed. Empty where the load was not armed, and on the web, where wgpu's objects
/// stay on the thread that made them.
pub(crate) fn request(loaded: &crate::Loaded, craft: Option<Started>) -> EarlyPipelines {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (loaded, craft);
        EarlyPipelines::default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let prior = craft.and_then(|mut started| match started.task.join() {
            Some(Ok(early)) => Some(early),
            _ => None,
        });
        let Some((device, queue, target, passes)) = ARMED.with(|cell| cell.borrow().clone()) else {
            return EarlyPipelines { early: prior };
        };
        if passes == Passes::Craft {
            return EarlyPipelines { early: prior };
        }
        oag_assets::load_trace::phase("scene pipeline requests");
        let staged = Staged {
            light: loaded.light,
            circuit_lighting: loaded.circuit_lighting,
            disc_lod_bias: loaded.title.looks.every_texture_lod_levels(),
            zone_grade: loaded.zone_grade.clone(),
            hd_bloom: loaded.hd_bloom,
            omega_tonemap: loaded.omega_tonemap,
            wo: loaded.wo_composite.is_some(),
        };
        let early = in_kept(&target, prior, |scope| {
            ask_for(&device, &queue, &target, &staged, loaded, scope);
        });
        log::debug!(
            "scene pipeline requests: {} compiling from the load",
            early.compiled()
        );
        EarlyPipelines { early: Some(early) }
    }
}

/// The scope's settings and the scene's targets for `staged`.
#[cfg(not(target_arch = "wasm32"))]
fn configure(
    target: &SceneTarget,
    staged: &Staged,
    scope: &mesh_render::BuildCacheScope,
) -> Targets {
    Lighting {
        light: &staged.light,
        scenery_sort: target.scenery_sort,
        disc_lod_bias: staged.disc_lod_bias,
        circuit_lighting: staged.circuit_lighting,
        zone_grade: staged.zone_grade.as_ref(),
    }
    .configure(scope);
    Targets::of(
        target.format,
        target.msaa,
        target.anisotropy,
        Chains {
            hd_bloom: staged.hd_bloom.as_ref(),
            omega_tonemap: staged.omega_tonemap.as_ref(),
            wo: staged.wo,
        },
    )
}

/// Asks for `model`'s pipelines under `options`; a model the scene skips (empty) is skipped.
#[cfg(not(target_arch = "wasm32"))]
fn ask(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    model: Option<&Model>,
    options: mesh_render::BuildOptions<'_>,
) {
    if let Some(model) = model.filter(|model| !model.indices.is_empty())
        && let Err(e) = Drawable::request_pipelines(device, queue, model, options)
    {
        log::debug!("scene pipeline requests: {}: {e:#}", model.label);
    }
}

/// The craft pass's requests, in the order `Scene::new` makes them. A grid's hulls repeat; the
/// scope answers a second ask of the same pipelines from the first.
#[cfg(not(target_arch = "wasm32"))]
fn ask_for_craft(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    target: &SceneTarget,
    staged: &Staged,
    models: &CraftModels,
    scope: &mesh_render::BuildCacheScope,
) {
    let targets = configure(target, staged, scope);
    let gpu = (device, queue);
    let (zone, maps) = (
        &mesh_render::zone::StageArt::NONE,
        mesh_render::ShadowMaps::default(),
    );
    scope.craft(true);
    for hull in &models.hulls {
        ask(gpu, Some(hull), targets.craft(zone, maps));
    }
    scope.craft(false);
    for (set, kind) in [
        (&models.shields, per_slot::Kind::Shield),
        (&models.absorb_shells, per_slot::Kind::AbsorbShell),
    ] {
        for model in set {
            ask(
                gpu,
                Some(model),
                per_slot::requested(&targets, (zone, maps), model, kind),
            );
        }
    }
    for model in &models.weapons {
        ask(gpu, Some(model), targets.written(zone, maps));
    }
}

/// The end pass's requests, in the order `Scene::new` makes them, so the workers take the same
/// pipelines first. What the craft pass asked for is answered from its scope.
#[cfg(not(target_arch = "wasm32"))]
fn ask_for(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    target: &SceneTarget,
    staged: &Staged,
    loaded: &crate::Loaded,
    scope: &mesh_render::BuildCacheScope,
) {
    let targets = configure(target, staged, scope);
    let gpu = (device, queue);
    let (zone, maps) = (
        &mesh_render::zone::StageArt::NONE,
        mesh_render::ShadowMaps::default(),
    );
    ask(gpu, loaded.sky_model.as_ref(), targets.sky(zone, maps));
    ask(gpu, Some(&loaded.track_model), targets.track(zone, maps));
    scope.craft(true);
    for livery in &loaded.liveries {
        ask(gpu, Some(&livery.hull), targets.craft(zone, maps));
    }
    scope.craft(false);
    let written = |model: Option<&Model>| ask(gpu, model, targets.written(zone, maps));
    written(loaded.collision_model.as_ref());
    written(loaded.pad_model.as_ref());
    if loaded.setup.weapons_on() {
        written(loaded.weapon_pad_model.as_ref());
    }
    for livery in &loaded.liveries {
        if let Some(model) = &livery.shield {
            let options =
                per_slot::requested(&targets, (zone, maps), model, per_slot::Kind::Shield);
            ask(gpu, Some(model), options);
        }
    }
    ask(
        gpu,
        loaded.shield_cockpit.as_ref(),
        targets.shield_cockpit(zone, maps),
    );
    for livery in &loaded.liveries {
        if let Some(model) = &livery.absorb_shell {
            let options =
                per_slot::requested(&targets, (zone, maps), model, per_slot::Kind::AbsorbShell);
            ask(gpu, Some(model), options);
        }
    }
    for model in [
        &loaded.rocket_model,
        &loaded.mine_model,
        &loaded.bomb_model,
        &loaded.cannon_model,
        &loaded.leach_ball_model,
    ] {
        written(model.as_ref());
    }
}
