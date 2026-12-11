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

thread_local! {
    /// The device and settings [`armed`] hands the load on this thread.
    static ARMED: std::cell::RefCell<Option<(wgpu::Device, wgpu::Queue, SceneTarget)>> =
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

/// Arms the early pass for the load about to run on this thread: its scene will be built from
/// `device` with `target`. Off with `OAG_EARLY_PIPELINES=0`, the scene then asking for every
/// pipeline itself.
#[must_use]
pub fn arm(device: &wgpu::Device, queue: &wgpu::Queue, target: SceneTarget) -> Option<Armed> {
    if std::env::var("OAG_EARLY_PIPELINES").is_ok_and(|value| value == "0") {
        return None;
    }
    ARMED.with(|cell| {
        *cell.borrow_mut() = Some((device.clone(), queue.clone(), target));
    });
    Some(Armed { _private: () })
}

/// Asks for the pipelines of `loaded`'s mesh drawables (the track, the sky, the hulls and what
/// each slot carries, the pads, the weapon bodies), where a load on this thread was [`arm`]ed;
/// `None` where it was not, or on the web, where wgpu's objects stay on the thread that made
/// them.
pub(crate) fn request(loaded: &crate::Loaded) -> Option<EarlyPipelines> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = loaded;
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (device, queue, target) = ARMED.with(|cell| cell.borrow().clone())?;
        oag_assets::load_trace::phase("scene pipeline requests");
        let ask = || {
            let scope = mesh_render::BuildCacheScope::open();
            ask_for(&device, &queue, &target, loaded, &scope);
            scope.detach()
        };
        let early = match &target.kept {
            Some(kept) => kept
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .build(ask),
            None => ask(),
        };
        log::debug!(
            "scene pipeline requests: {} compiling from the load",
            early.compiled()
        );
        Some(EarlyPipelines { early: Some(early) })
    }
}

/// The requests themselves, in the order `Scene::new` makes them, so the workers take the same
/// pipelines first.
#[cfg(not(target_arch = "wasm32"))]
fn ask_for(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    target: &SceneTarget,
    loaded: &crate::Loaded,
    scope: &mesh_render::BuildCacheScope,
) {
    Lighting {
        light: &loaded.light,
        scenery_sort: target.scenery_sort,
        disc_lod_bias: loaded.title.looks.every_texture_lod_levels(),
        circuit_lighting: loaded.circuit_lighting,
        zone_grade: loaded.zone_grade.as_ref(),
    }
    .configure(scope);
    let targets = Targets::of(
        target.format,
        target.msaa,
        target.anisotropy,
        Chains {
            hd_bloom: loaded.hd_bloom.as_ref(),
            omega_tonemap: loaded.omega_tonemap.as_ref(),
            wo: loaded.wo_composite.is_some(),
        },
    );
    let zone = &mesh_render::zone::StageArt::NONE;
    let maps = mesh_render::ShadowMaps::default();
    let ask = |model: Option<&Model>, options| {
        if let Some(model) = model.filter(|model| !model.indices.is_empty())
            && let Err(e) = Drawable::request_pipelines(device, queue, model, options)
        {
            log::debug!("scene pipeline requests: {}: {e:#}", model.label);
        }
    };
    ask(loaded.sky_model.as_ref(), targets.sky(zone, maps));
    ask(Some(&loaded.track_model), targets.track(zone, maps));
    scope.craft(true);
    // A grid's hulls repeat; the scope answers a second ask of the same pipelines from the
    // first, so each distinct hull costs its compiles once.
    for livery in &loaded.liveries {
        ask(Some(&livery.hull), targets.craft(zone, maps));
    }
    scope.craft(false);
    let written = |model: Option<&Model>| ask(model, targets.written(zone, maps));
    written(loaded.collision_model.as_ref());
    written(loaded.pad_model.as_ref());
    if loaded.setup.weapons_on() {
        written(loaded.weapon_pad_model.as_ref());
    }
    let slots = per_slot::Build {
        device,
        queue,
        liveries: &loaded.liveries,
        format: targets.format,
        store: targets.store,
        anisotropy: targets.anisotropy,
        sample_count: targets.sample_count,
        zone_art: zone,
        shadow_maps: maps,
    };
    slots.request(per_slot::Kind::Shield);
    ask(
        loaded.shield_cockpit.as_ref(),
        targets.shield_cockpit(zone, maps),
    );
    slots.request(per_slot::Kind::AbsorbShell);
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
