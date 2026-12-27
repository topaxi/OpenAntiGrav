//! Sharing `build`'s one WGSL module and its render pipelines across a race
//! scene's many drawables.
//!
//! `mesh_render::build` used to call `device.create_shader_module` and then
//! `device.create_render_pipeline` several times, once per drawable - once
//! per craft, per plume, per shield, per weapon model, some seventy calls in
//! one race scene. Naga reparses, revalidates and re-lowers the same
//! `mesh.wesl` text every time, and re-specialises an override-constant
//! pipeline from scratch, even between two drawables asking for the exact
//! same pipeline - eight identical hulls built eight identical pipelines.
//! That is the bulk of the 7.2-8.1 s `race::Scene::new` measures on a
//! desktop - see `docs/architecture/race-load-transition.md`.
//!
//! [`Scope`] opens a cache for the current thread around a whole scene's
//! build; [`shared_shader_module`] and [`cached_pipeline`] use it when one is
//! open and fall back to `build`'s old per-call behaviour otherwise, so a
//! caller that builds one model at a time - the asset viewer, a ground-truth
//! test - is unaffected: it still gets its own module and its own pipelines,
//! and pays nothing beyond the one `thread_local` read to check.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

#[cfg(not(target_arch = "wasm32"))]
pub mod ahead;
mod compile;
pub mod recorded;

pub use compile::Pipeline;
pub(crate) use compile::Request;

/// Everything that distinguishes one render pipeline `build` creates from
/// another, **except the bind group layouts it was built against**, which
/// the shader module stands for: the default module's group 1 is
/// [`super::material_bind_group_layout`] and the `bindless` variant's is
/// [`super::bindless::layout`], so two pipelines of one module share layouts.
/// The layouts themselves belong out of the key on purpose: wgpu
/// deduplicates a `BindGroupLayout` - and the `PipelineLayout` built from it -
/// by its descriptor's own content, the fact
/// [`super::material_bind_group_layout`]'s own doc comment already relies on
/// for the sun occlusion pass. Every `build()` call constructs `layout`,
/// `texture_layout`, `fog_layout` and `anim_layout` from the same fixed
/// descriptors regardless of the model it was called for, so a pipeline
/// cached from one call's layouts binds exactly as validly against a later
/// call's bind groups as one built fresh for it would have.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    /// Which of the two modules [`shared_shader_module`] hands out.
    shader: wgpu::ShaderModule,
    vertex_entry: &'static str,
    /// The vertex buffers' layouts - stride, step and attributes. Not
    /// optional: two pipelines differing only by where `texcoord` comes from
    /// (`super::Texcoords`) are otherwise one key, and the second caller got
    /// the first's pipeline reading a buffer it never bound.
    vertex_buffers: Vec<Option<compile::OwnedLayout>>,
    fragment_entry: &'static str,
    targets: Vec<Option<wgpu::ColorTargetState>>,
    primitive: wgpu::PrimitiveState,
    depth_stencil: Option<wgpu::DepthStencilState>,
    multisample: wgpu::MultisampleState,
    /// `(name, value.to_bits())`: an override constant is an `f64`, which has
    /// no `Hash`, so this key carries its bits instead. Every value this
    /// crate feeds `PipelineCompilationOptions` is a plain literal read off a
    /// model, a light or a flame parameter - never accumulated - so two calls
    /// that agree on a name agree on its bits too.
    constants: Vec<(&'static str, u64)>,
}

impl Key {
    fn of(request: &Request<'_>) -> Self {
        Self {
            shader: request.shader.clone(),
            vertex_entry: request.vertex_entry,
            vertex_buffers: request.owned_vertex_buffers(),
            fragment_entry: request.fragment_entry,
            targets: request.targets.to_vec(),
            primitive: request.primitive,
            depth_stencil: request.depth_stencil.clone(),
            multisample: request.multisample,
            constants: Self::constants_of(
                request.constants,
                request.vertex_entry,
                request.fragment_entry,
            ),
        }
    }

    /// Everything but the shader module (a scope's own), for comparing two scopes' sets.
    #[cfg(test)]
    fn described(&self) -> String {
        format!(
            "{} {:?} {} {:?} {:?} {:?} {:?} {:?}",
            self.vertex_entry,
            self.vertex_buffers,
            self.fragment_entry,
            self.targets,
            self.primitive,
            self.depth_stencil,
            self.multisample,
            self.constants
        )
    }

    /// `constants` less those neither entry point reads: two pipelines that differ only
    /// there compile to the same code, so they share one. The vertex stage is counted
    /// although `build` hands it no constants, so a stage that gains some stays keyed.
    fn constants_of(
        constants: &[(&'static str, f64)],
        vertex_entry: &str,
        fragment_entry: &str,
    ) -> Vec<(&'static str, u64)> {
        constants
            .iter()
            .filter(|(name, _)| read_by(vertex_entry, name) || read_by(fragment_entry, name))
            .map(|(name, value)| (*name, value.to_bits()))
            .collect()
    }
}

/// Entry point and the overrides it reads, per variant of `mesh.wesl`, traced at build time
/// by `oag_shader_check::override_reads`; an empty table traces nothing.
const OVERRIDE_READS: [&[(&str, &[&str])]; 2] = [
    include!(concat!(env!("OUT_DIR"), "/mesh_override_reads.rs")),
    include!(concat!(env!("OUT_DIR"), "/mesh_bindless_override_reads.rs")),
];

/// Whether `entry` may read the override `name` in either variant: `true` for an entry
/// point or a variant the table does not list.
fn read_by(entry: &str, name: &str) -> bool {
    OVERRIDE_READS.iter().any(|table| {
        table
            .iter()
            .find(|(listed, _)| *listed == entry)
            .is_none_or(|(_, reads)| reads.contains(&name))
    })
}

#[derive(Default)]
struct Cache {
    /// `[default, bindless]`.
    shader: [Option<wgpu::ShaderModule>; 2],
    /// Each pipeline with the [`Kept`] generation that last asked for it.
    pipelines: HashMap<Key, (Pipeline, u64)>,
    /// Where a miss compiles, with [`Scope::compile_on_workers`]; inline without.
    pool: Option<compile::Pool>,
    /// The generation a hit or a build stamps on its pipeline (see [`Kept::trim`]).
    generation: u64,
    /// Whether [`Kept::build`] installed this cache: a [`Scope`] opened inside it builds on the
    /// kept shader and pipelines and hands them back when it drops.
    kept_outer: bool,
    /// [`Scope::draws_to_window`].
    window: bool,
    /// Pipelines this cache's scope compiled itself.
    built: u32,
    /// Their keys, in the order they were asked for, for [`Scope::detach`].
    built_keys: Vec<Key>,
    /// The pipelines an [`Early`] pass compiled that this scope has not asked for yet.
    early: HashSet<Key>,
    /// `(pipelines the early pass compiled, of those asked for by this scope)`.
    early_counts: (u32, u32),
    /// Pipelines this scope found still compiling on somebody else's worker, for
    /// [`Scope::finish_compiles`] to wait for.
    pending: Vec<Pipeline>,
    /// What this scope found of the pipelines planned in the menus.
    planned: Planned,
    /// One upload per distinct decoded texture across the whole scene, keyed
    /// by the `Arc`'s address. The `Weak` is what makes the address a safe
    /// key: it keeps the allocation reserved after every strong owner lets go
    /// (`Model::release_texels` drops them one drawable at a time), so no
    /// other texture can be handed the same address while the entry lives.
    textures: HashMap<
        usize,
        (
            std::sync::Weak<oag_mesh::mesh::ModelTexture>,
            wgpu::TextureView,
        ),
    >,
    /// Pipeline constants every `build()` in the scope appends - see
    /// [`Scope::lit_by`].
    constants: Vec<(&'static str, f64)>,
    /// Whether the scope's light is an authored rig that is on - see [`Scope::lit_by`].
    rig_on: bool,
    /// [`Scope::simplified_lighting`]'s choice.
    simplified_lighting: bool,
    /// [`Scope::craft`]'s state.
    craft: bool,
    /// [`Scope::defer_foliage`]'s choice.
    defer_foliage: bool,
    /// One recipe per distinct foliage pair the scope deferred - see [`deferred_foliage`].
    foliage: Vec<super::foliage::Recipe>,
    /// [`Scope::zone_stage_light`]'s choice.
    zone_stage_light: bool,
    /// [`Scope::every_texture_lod_bias`]'s levels.
    every_texture_lod_bias: f32,
    texture_calls: u32,
    texture_hits: u32,
    shader_calls: u32,
    shader_hits: u32,
    pipeline_calls: u32,
    pipeline_hits: u32,
}

/// What a scene's scope met of the pipelines [`ahead`] planned.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Planned {
    /// Planned but not begun when the scene asked, so the scene compiled them.
    pub untouched: u32,
    /// Still compiling when the scene asked, so it waited for them.
    pub compiling: u32,
}

thread_local! {
    static CACHE: RefCell<Option<Cache>> = const { RefCell::new(None) };
}

/// Opens the cache for the current thread until dropped.
///
/// **Every `build()` call this scope wraps must share one `device`** -
/// nothing here checks, because the one caller already holds that:
/// `race::Scene::new` opens the scope itself and builds every drawable from
/// its own `device`, so the windowed launch, the race-build worker and the
/// `--screenshot` capture all get it without asking. It used to be opened by
/// whoever called `Scene::new`, and the capture path never did: 9,859 pipelines
/// compiled for 53 distinct ones, about 7 MiB resident per drawable.
///
/// **Scopes do not nest.** The cache is one thread-local slot, so opening a
/// second scope replaces the first one's cache and dropping it empties the
/// slot, after which the outer scope's counters panic. Open it in one place.
#[derive(Debug)]
pub struct Scope {
    _private: (),
}

impl Scope {
    #[must_use]
    ///
    /// Inside [`Kept::build`] the scope starts from the kept shader and pipelines and hands
    /// them back when it drops; everything else (the constants, the textures, the counters)
    /// starts empty as in any other scope.
    pub fn open() -> Self {
        CACHE.with(|cell| {
            let mut slot = cell.borrow_mut();
            let cache = match slot.take() {
                Some(outer) if outer.kept_outer => Cache {
                    shader: outer.shader,
                    pipelines: outer.pipelines,
                    generation: outer.generation,
                    kept_outer: true,
                    ..Cache::default()
                },
                _ => Cache::default(),
            };
            *slot = Some(cache);
        });
        Self { _private: () }
    }

    /// [`Self::open`] on what an [`Early`] pass compiled: its shader modules, its pipelines and
    /// the workers still compiling them. Every request of this scope the early pass made too is
    /// then a hit, and [`Self::finish_compiles`] waits for the early pass's compiles with this
    /// scope's own. The settings ([`Self::lit_by`] and the rest) start empty as in
    /// [`Self::open`]: the caller sets them again, to what the early pass was given, or its
    /// pipelines are not the ones asked for and only cost their compile.
    #[must_use]
    pub fn open_with(early: Option<Early>) -> Self {
        let scope = Self::open();
        let Some(mut early) = early else {
            return scope;
        };
        CACHE.with(|cell| {
            let mut slot = cell.borrow_mut();
            let Some(cache) = slot.as_mut() else {
                return;
            };
            let shader = std::mem::take(&mut early.shader);
            let pool = early.pool.take();
            let built = std::mem::take(&mut early.built);
            for (at, module) in shader.into_iter().enumerate() {
                if module.is_some() {
                    cache.shader[at] = module;
                }
            }
            cache.pipelines.extend(std::mem::take(&mut early.pipelines));
            cache.pool = pool;
            cache.early_counts = (built.len() as u32, 0);
            cache.early = built.into_iter().collect();
        });
        scope
    }

    /// Hands what this scope compiled, with the workers still compiling it, to a scope opened
    /// later, on this thread or another ([`Self::open_with`]): a race load requests the scene's
    /// pipelines once their models and light are read, and the scene build that follows opens on
    /// them (`docs/architecture/load-time.md`, "Sixteenth round"). Inside [`Kept::build`] the
    /// kept pipelines go too, and that cache stays empty until the scope opened on them drops.
    #[must_use]
    pub fn detach(self) -> Early {
        let cache = CACHE
            .with(|cell| cell.borrow_mut().take())
            .expect("Scope is open for the life of `self`");
        Early {
            shader: cache.shader,
            pipelines: cache.pipelines,
            pool: cache.pool,
            built: cache.built_keys,
        }
    }

    /// What this scope builds draws into the window itself, not an offscreen target, so a
    /// recording of it takes the window's format where it is replayed.
    pub fn draws_to_window(&self) {
        CACHE.with(|cell| {
            if let Some(cache) = cell.borrow_mut().as_mut() {
                cache.window = true;
            }
        });
    }

    /// `(pipelines the early pass this scope opened on compiled, of those asked for here)`; the
    /// difference is compiles no drawable of this scope asked for.
    #[must_use]
    pub fn early_counts(&self) -> (u32, u32) {
        with_open_cache(|cache| cache.early_counts)
    }

    /// Every pipeline built in this scope draws under `light`'s title rig, so
    /// the paths only another title's rig takes compile out of it.
    ///
    /// Omega's nova prelit curve, and the whole authored rig: a light that is not nova is a
    /// title that never is, and a stand-in light never becomes a rig, since nothing mid-race
    /// turns either on - a Zone grade rebuilds the light from this one, carries its flag and
    /// hands a stand-in back untouched (`ZoneGrade::light`).
    /// A drawable built outside the scope keeps `mesh.wesl`'s live default and
    /// shades the same, only without the saving. Call it before the first
    /// `build()`: a pipeline built earlier is cached without the constant.
    pub fn lit_by(&self, light: &super::Light) {
        if light.nova <= 0.5 {
            self.constant("nova_prelit");
        }
        if light.enabled == 0.0 {
            self.constant("light_rig");
        }
        if light.specular_scale == 0.0 {
            self.constant("rig_specular");
        }
        // The other end of the same fact: a rig that is on stays on (a Zone grade carries
        // the flag), which lets a pipeline whose vertices are all lit drop the stand-in
        // result its last mix weighs at zero (`specialise::plain_is_lit`).
        if light.enabled == 1.0 {
            CACHE.with(|cell| {
                if let Some(cache) = cell.borrow_mut().as_mut() {
                    cache.rig_on = true;
                }
            });
        }
    }

    /// Every circuit built in this scope belongs to a Zone race whose frame lights every chunk by
    /// the stage's ambient and sun alone, on every stage it shows (`lit` true): the circuit's
    /// pipelines then state that light outright (`shade.wesl`'s `zone_stage_light`) where their
    /// model allows it (`specialise::zone_light_exact`), so the driver drops the lightmap and
    /// vertex light chain the Zone branches overwrite. Call it before the first `build()`, as
    /// [`Self::lit_by`].
    pub fn zone_stage_light(&self, lit: bool) {
        CACHE.with(|cell| {
            if let Some(cache) = cell.borrow_mut().as_mut() {
                cache.zone_stage_light = lit;
            }
        });
    }

    /// Every fetch of a material picture by a pipeline built in this scope takes `levels` of
    /// LOD bias, the effect programs' own included, whatever the model asks: a title whose
    /// loader biases every texture it loads (`oag_title::Looks::every_texture_lod_bias`).
    /// `0.0`, the default, leaves each model's own `material_lod_bias` and gives the effect
    /// programs none. Call it before the first `build()`, as [`Self::lit_by`].
    pub fn every_texture_lod_bias(&self, levels: f32) {
        CACHE.with(|cell| {
            if let Some(cache) = cell.borrow_mut().as_mut() {
                cache.every_texture_lod_bias = levels;
            }
        });
    }

    /// `(distinct pipelines built with the scope's bias, distinct pipelines whose stages read
    /// it)` so far. A pipeline whose stages never sample with the bias has it left out of its
    /// key ([`Key::constants_of`]) and is in neither count.
    #[must_use]
    pub fn lod_biased_pipeline_counts(&self) -> (usize, usize) {
        const BIAS: &str = "effect_lod_bias";
        with_open_cache(|cache| {
            let readers = cache
                .pipelines
                .keys()
                .filter(|key| read_by(key.vertex_entry, BIAS) || read_by(key.fragment_entry, BIAS));
            let (mut biased, mut all) = (0, 0);
            for key in readers {
                all += 1;
                if key.constants.iter().any(|(name, _)| *name == BIAS) {
                    biased += 1;
                }
            }
            (biased, all)
        })
    }

    /// Every pipeline built in this scope draws a race that has no Zone grade (`zone` false), so
    /// the Zone recolour compiles out of it. The same rules as [`Self::lit_by`].
    pub fn zoned(&self, zone: bool) {
        if !zone {
            self.constant("zone_race");
        }
    }

    /// Every pipeline built in this scope draws a race no spot lamp can reach (`on` false): the
    /// `spot_lamps` override compiles the lamps out of it. The same rules as [`Self::lit_by`].
    pub fn spot_lamps(&self, on: bool) {
        if !on {
            self.constant("spot_lamps");
        }
    }

    /// Every circuit built in this scope shades its plain draws with the player's CIRCUIT
    /// LIGHTING `simplified` (`oag_display::display::CircuitLighting`), where its rig is on: the
    /// `simplified_lighting` override on those pipelines alone. Call it before the first
    /// `build()`, as [`Self::lit_by`].
    pub fn simplified_lighting(&self, on: bool) {
        CACHE.with(|cell| {
            if let Some(cache) = cell.borrow_mut().as_mut() {
                cache.simplified_lighting = on;
            }
        });
    }

    /// Every model built while `on` is a craft hull, drawn under the craft's own scene block
    /// (`ship_scene`): the scope's light with its hull lights, and no Zone. So where the scope's
    /// rig is on and every vertex is lit, its pipelines take `lit_by_rig`, and they always take
    /// `zone_race` off (`docs/rendering/hires-gpu-levers.md`, "The craft pass").
    pub fn craft(&self, on: bool) {
        CACHE.with(|cell| {
            if let Some(cache) = cell.borrow_mut().as_mut() {
                cache.craft = on;
            }
        });
    }

    /// Every model built while `on` keeps its foliage pair as a recipe rather than compiling
    /// it (`super::Built::foliage_later`): a race that does not start under
    /// `ScenerySort::Depth` builds the pair only if the player switches to it.
    pub fn defer_foliage(&self, on: bool) {
        CACHE.with(|cell| {
            if let Some(cache) = cell.borrow_mut().as_mut() {
                cache.defer_foliage = on;
            }
        });
    }

    /// The distinct foliage pairs [`Self::defer_foliage`] left as recipes, for the scene to
    /// build when it is asked for.
    #[must_use]
    pub fn deferred_foliage(&self) -> Vec<super::foliage::Recipe> {
        with_open_cache(|cache| cache.foliage.clone())
    }

    /// Pins the override `name` to `0.0` on every pipeline this scope builds.
    fn constant(&self, name: &'static str) {
        CACHE.with(|cell| {
            if let Some(cache) = cell.borrow_mut().as_mut() {
                cache.constants.push((name, 0.0));
            }
        });
    }

    /// Every pipeline this scope compiles from now on is created on one of `workers` threads
    /// while the build goes on, and read where it is first used ([`Pipeline`]); with 0 (or where
    /// no thread starts, the browser among them) each is created where it is asked for, as
    /// without this call. Call [`Self::finish_compiles`] before the scene draws. A scope opened
    /// on an [`Early`] pass keeps that pass's workers.
    pub fn compile_on_workers(&self, workers: usize) {
        CACHE.with(|cell| {
            if let Some(cache) = cell.borrow_mut().as_mut()
                && cache.pool.is_none()
            {
                cache.pool = compile::Pool::start(workers);
            }
        });
    }

    /// The workers [`Self::compile_on_workers`] would start for a scene build on this system.
    #[must_use]
    pub fn default_workers() -> usize {
        compile::default_workers()
    }

    /// Waits for every pipeline [`Self::compile_on_workers`] handed out and stops the workers;
    /// later misses compile inline. Returns `(pipelines compiled on the workers, reads that
    /// waited for one before this call)`.
    pub fn finish_compiles(&self) -> (u32, u32) {
        let (pool, pending) = CACHE.with(|cell| {
            cell.borrow_mut().as_mut().map_or_else(
                || (None, Vec::new()),
                |cache| (cache.pool.take(), std::mem::take(&mut cache.pending)),
            )
        });
        for pipeline in &pending {
            pipeline.wait();
        }
        pool.map_or((0, 0), |mut pool| {
            let waited = pool.finish();
            (pool.queued, waited)
        })
    }

    /// What this scope met of the pipelines planned in the menus ([`ahead`]).
    #[must_use]
    pub fn planned(&self) -> Planned {
        with_open_cache(|cache| cache.planned)
    }

    /// `(shader module: calls, reused)` over this scope's life so far.
    #[must_use]
    pub fn shader_counts(&self) -> (u32, u32) {
        with_open_cache(|cache| (cache.shader_calls, cache.shader_hits))
    }

    /// `(texture uploads: calls, reused)` over this scope's life so far.
    #[must_use]
    pub fn texture_counts(&self) -> (u32, u32) {
        with_open_cache(|cache| (cache.texture_calls, cache.texture_hits))
    }

    /// `(render pipeline: calls, reused, distinct pipelines built)` over this
    /// scope's life so far. A pipeline a [`Kept`] cache brought in is reused, not built.
    #[must_use]
    pub fn pipeline_counts(&self) -> (u32, u32, usize) {
        with_open_cache(|cache| {
            (
                cache.pipeline_calls,
                cache.pipeline_hits,
                cache.built as usize,
            )
        })
    }

    /// Every pipeline the scope holds, described without its shader module, sorted, and
    /// whether each exists (created, not skipped).
    #[cfg(test)]
    pub(super) fn described_pipelines(&self) -> Vec<(String, bool)> {
        with_open_cache(|cache| {
            let mut all: Vec<(String, bool)> = cache
                .pipelines
                .iter()
                .map(|(key, (pipeline, _))| (key.described(), pipeline.created()))
                .collect();
            all.sort();
            all
        })
    }

    /// How many pipelines the scope holds, those a [`Kept`] cache brought in included.
    #[must_use]
    pub fn pipelines_held(&self) -> usize {
        with_open_cache(|cache| cache.pipelines.len())
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        CACHE.with(|cell| {
            let mut slot = cell.borrow_mut();
            *slot = match slot.take() {
                Some(cache) if cache.kept_outer => Some(Cache {
                    shader: cache.shader,
                    pipelines: cache.pipelines,
                    generation: cache.generation,
                    kept_outer: true,
                    ..Cache::default()
                }),
                _ => None,
            };
        });
    }
}

/// What a [`Scope`] compiled, taken off its thread by [`Scope::detach`] for a later
/// [`Scope::open_with`]. Dropping it leaves its workers to finish on their own.
pub struct Early {
    shader: [Option<wgpu::ShaderModule>; 2],
    pipelines: HashMap<Key, (Pipeline, u64)>,
    pool: Option<compile::Pool>,
    /// The pipelines the early scope compiled itself, not those a [`Kept`] cache brought in.
    built: Vec<Key>,
}

impl Early {
    /// How many pipelines the early pass compiled.
    #[must_use]
    pub fn compiled(&self) -> usize {
        self.built.len()
    }
}

/// A load whose scene is never built (left, or failed) does not wait here for what it asked for:
/// the workers finish on their own.
impl Drop for Early {
    fn drop(&mut self) {
        if let Some(pool) = self.pool.take() {
            pool.release();
        }
    }
}

impl std::fmt::Debug for Early {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Early")
            .field("pipelines", &self.pipelines.len())
            .field("compiled", &self.built.len())
            .finish_non_exhaustive()
    }
}

/// A shader module and the pipelines built with it, kept between separate builds on one device.
///
/// [`Scope`] covers one scene's build and is gone when it drops. A menu builds one preview at a
/// time, each a frame of its own, so nothing is open across them: every selection change used to
/// reparse `mesh.wesl` and recreate its pipelines, about 57 ms on the Steam Deck and 0.7 s on a
/// cold driver cache (`docs/rendering/frame-thread-cpu.md`, 2026-10-31). [`Self::build`] opens a
/// scope on what this holds for one call and takes the shader and pipelines back afterwards.
///
/// The race scenes keep one too, across races (`docs/architecture/load-time.md`, "Twelfth
/// round"): a [`Scope`] opened inside [`Self::build`] starts from what this holds.
///
/// **Textures are not kept**: a texture view stays resident while the cache names it, and a menu
/// that kept every preview's textures would keep every preview it ever showed. Every pipeline was
/// built for one `device`; build with no other.
#[derive(Default)]
pub struct Kept {
    shader: [Option<wgpu::ShaderModule>; 2],
    /// Each pipeline with the generation of the last [`Self::build`] that asked for it.
    pipelines: HashMap<Key, (Pipeline, u64)>,
    /// Bumped by each [`Self::build`].
    generation: u64,
}

impl std::fmt::Debug for Kept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Kept")
            .field("pipelines", &self.pipelines.len())
            .finish_non_exhaustive()
    }
}

impl Kept {
    /// Runs `build` with this cache open on the current thread, keeping what it compiled.
    ///
    /// Where a [`Scope`] is already open on this thread `build` runs in that one and this cache
    /// is left as it was, since scopes do not nest.
    pub fn build<R>(&mut self, build: impl FnOnce() -> R) -> R {
        self.run(true, build)
    }

    /// As [`Self::build`], counting what `build` asks for as the latest build's: for pipelines
    /// that scene compiles later (its foliage, on a worker), so [`Self::trim`]'s `latest_only`
    /// keeps them with the rest of that scene's set.
    pub fn build_more<R>(&mut self, build: impl FnOnce() -> R) -> R {
        self.run(false, build)
    }

    fn run<R>(&mut self, new_generation: bool, build: impl FnOnce() -> R) -> R {
        let installed = CACHE.with(|cell| {
            let mut slot = cell.borrow_mut();
            if slot.is_some() {
                return false;
            }
            if new_generation {
                self.generation += 1;
            }
            *slot = Some(Cache {
                shader: std::mem::take(&mut self.shader),
                pipelines: std::mem::take(&mut self.pipelines),
                generation: self.generation,
                kept_outer: true,
                ..Cache::default()
            });
            true
        });
        if !installed {
            return build();
        }
        // Taken back on unwind too, so a panicking build leaves no scope open behind it.
        struct Restore<'a>(&'a mut Kept);
        impl Drop for Restore<'_> {
            fn drop(&mut self) {
                if let Some(cache) = CACHE.with(|cell| cell.borrow_mut().take()) {
                    self.0.shader = cache.shader;
                    self.0.pipelines = cache.pipelines;
                }
            }
        }
        let _restore = Restore(self);
        build()
    }

    /// How many distinct pipelines this holds.
    #[must_use]
    pub fn pipelines(&self) -> usize {
        self.pipelines.len()
    }

    /// Drops pipelines until at most `most` are held, those the latest [`Self::build`] asked for
    /// last, least recently asked for first; with `latest_only`, also every pipeline the latest
    /// build did not ask for, so what is held is never more than that build itself held. The
    /// shader modules go once no pipeline is left.
    pub fn trim(&mut self, most: usize, latest_only: bool) {
        let latest = self.generation;
        if latest_only {
            self.pipelines.retain(|_, (_, used)| *used == latest);
        }
        if most == 0 {
            self.pipelines.clear();
        } else if self.pipelines.len() > most {
            let mut used: Vec<u64> = self.pipelines.values().map(|(_, used)| *used).collect();
            used.sort_unstable();
            // The oldest generation that survives: pipelines asked for before it go, then as
            // many of that generation as are still over.
            let cut = used[used.len() - most];
            self.pipelines.retain(|_, (_, used)| *used >= cut);
            let mut over = self.pipelines.len().saturating_sub(most);
            self.pipelines.retain(|_, (_, used)| {
                if over > 0 && *used == cut {
                    over -= 1;
                    false
                } else {
                    true
                }
            });
        }
        if self.pipelines.is_empty() {
            self.shader = [None, None];
        }
    }
}

fn with_open_cache<R>(read: impl FnOnce(&Cache) -> R) -> R {
    CACHE.with(|cell| {
        let cache = cell.borrow();
        read(
            cache
                .as_ref()
                .expect("Scope is open for the life of `self`"),
        )
    })
}

/// The constants [`Scope::lit_by`] set, for `build` to append; none with no
/// scope open.
/// Whether the open scope draws under an authored rig that is on ([`Scope::lit_by`]);
/// `false` with no scope open.
pub(crate) fn scope_rig_is_on() -> bool {
    CACHE.with(|cell| cell.borrow().as_ref().is_some_and(|cache| cache.rig_on))
}

/// Whether the open scope asked for [`Scope::simplified_lighting`]; `false` with no scope open.
pub(crate) fn scope_simplified_lighting() -> bool {
    CACHE.with(|cell| {
        cell.borrow()
            .as_ref()
            .is_some_and(|cache| cache.simplified_lighting)
    })
}

/// Whether the open scope is building craft hulls ([`Scope::craft`]); `false` with no scope open.
pub(crate) fn scope_craft() -> bool {
    CACHE.with(|cell| cell.borrow().as_ref().is_some_and(|cache| cache.craft))
}

/// Whether the open scope asked for [`Scope::defer_foliage`]; `false` with no scope open.
pub(crate) fn scope_defers_foliage() -> bool {
    CACHE.with(|cell| {
        cell.borrow()
            .as_ref()
            .is_some_and(|cache| cache.defer_foliage)
    })
}

/// The open scope's recipe for the same pipelines as `recipe`, or `recipe` itself, kept, if it
/// is the first: every model whose pair would be one set of pipelines shares one build.
pub(crate) fn deferred_foliage(recipe: super::foliage::Recipe) -> super::foliage::Recipe {
    CACHE.with(|cell| match cell.borrow_mut().as_mut() {
        None => recipe,
        Some(cache) => {
            if let Some(kept) = cache
                .foliage
                .iter()
                .find(|kept| kept.same_pipelines(&recipe))
            {
                return kept.clone();
            }
            cache.foliage.push(recipe.clone());
            recipe
        }
    })
}

/// Whether the open scope asked for [`Scope::zone_stage_light`]; `false` with no scope open.
pub(crate) fn scope_zone_stage_light() -> bool {
    CACHE.with(|cell| {
        cell.borrow()
            .as_ref()
            .is_some_and(|cache| cache.zone_stage_light)
    })
}

/// The open scope's [`Scope::every_texture_lod_bias`] levels, `0.0` with no scope open.
pub(crate) fn scope_every_texture_lod_bias() -> f32 {
    CACHE.with(|cell| {
        cell.borrow()
            .as_ref()
            .map_or(0.0, |cache| cache.every_texture_lod_bias)
    })
}

pub(crate) fn scope_constants() -> Vec<(&'static str, f64)> {
    CACHE.with(|cell| {
        cell.borrow()
            .as_ref()
            .map_or_else(Vec::new, |cache| cache.constants.clone())
    })
}

/// `build`'s shader module, the default or the `bindless` variant
/// (`super::bindless`): shared for the life of an open [`Scope`], freshly
/// created and uncached with none open.
pub(crate) fn shared_shader_module(device: &wgpu::Device, bindless: bool) -> wgpu::ShaderModule {
    CACHE.with(|cell| match cell.borrow_mut().as_mut() {
        None => create_shader_module(device, bindless),
        Some(cache) => {
            cache.shader_calls += 1;
            let slot = &mut cache.shader[usize::from(bindless)];
            if let Some(shader) = slot {
                cache.shader_hits += 1;
                return shader.clone();
            }
            let shader = create_shader_module(device, bindless);
            *slot = Some(shader.clone());
            shader
        }
    })
}

fn create_shader_module(device: &wgpu::Device, bindless: bool) -> wgpu::ShaderModule {
    let (label, source) = if bindless {
        (
            "mesh bindless",
            include_str!(concat!(env!("OUT_DIR"), "/mesh_bindless.wgsl")),
        )
    } else {
        ("mesh", include_str!(concat!(env!("OUT_DIR"), "/mesh.wgsl")))
    };
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

/// One of `build`'s render pipelines: shared for the life of an open
/// [`Scope`] with every earlier call whose descriptor-affecting state was the
/// same, freshly created and uncached with none open. A miss is created here,
/// or on a worker after [`Scope::compile_on_workers`].
pub(crate) fn cached_pipeline(request: &Request<'_>) -> Pipeline {
    CACHE.with(|cell| match cell.borrow_mut().as_mut() {
        None => Pipeline::ready(request.create()),
        Some(cache) => {
            let key = Key::of(request);
            recorded::note(
                request,
                cache.shader[1].as_ref() == Some(request.shader),
                cache.window,
            );
            cache.pipeline_calls += 1;
            let generation = cache.generation;
            // One a worker gave up on is asked for afresh, so its error is reported here.
            if cache
                .pipelines
                .get(&key)
                .is_some_and(|(pipeline, _)| pipeline.gave_up())
            {
                cache.pipelines.remove(&key);
            }
            if let Some((pipeline, used)) = cache.pipelines.get_mut(&key) {
                cache.pipeline_hits += 1;
                *used = generation;
                if cache.early.remove(&key) {
                    cache.early_counts.1 += 1;
                }
                let pipeline = pipeline.clone();
                if pipeline.claim(compile::Claim::Scene) {
                    // Planned ahead and not begun: this scene compiles it, so it counts as built.
                    cache.planned.untouched += 1;
                    cache.pipeline_hits -= 1;
                    cache.built += 1;
                    cache.built_keys.push(key);
                    match cache.pool.as_mut() {
                        Some(pool) => pool.submit_into(request, &pipeline),
                        None => pipeline.land(Some(request.create())),
                    }
                } else if pipeline.is_compiling_ahead() && !cache.pending.contains(&pipeline) {
                    cache.planned.compiling += 1;
                    cache.pending.push(pipeline.clone());
                    if cache.pool.is_none() {
                        pipeline.wait();
                    }
                }
                return pipeline;
            }
            let pipeline = match cache.pool.as_mut() {
                Some(pool) => pool.submit(request),
                None => Pipeline::ready(request.create()),
            };
            cache.built += 1;
            cache.built_keys.push(key.clone());
            cache.pipelines.insert(key, (pipeline.clone(), generation));
            pipeline
        }
    })
}

/// One texture's view: shared for the life of an open [`Scope`] with every
/// earlier call that named the same decoded texture, uploaded afresh with none
/// open. `upload` runs only on a miss.
///
/// **This is what stops eight craft of three teams uploading eight copies of
/// three liveries.** `mesh_render::build` already uploads once per texture
/// within a model; the scene builds a model per craft, and a team's craft share
/// their decoded textures by `Arc` but not their GPU copies.
pub(crate) fn cached_texture_view(
    texture: &std::sync::Arc<oag_mesh::mesh::ModelTexture>,
    upload: impl FnOnce() -> Option<wgpu::TextureView>,
) -> Option<wgpu::TextureView> {
    CACHE.with(|cell| match cell.borrow_mut().as_mut() {
        None => upload(),
        Some(cache) => {
            let key = std::sync::Arc::as_ptr(texture) as usize;
            cache.texture_calls += 1;
            if let Some((_, view)) = cache.textures.get(&key) {
                cache.texture_hits += 1;
                return Some(view.clone());
            }
            // A texture the device cannot hold is not remembered: asking again
            // is arithmetic, not an upload.
            let view = upload()?;
            cache
                .textures
                .insert(key, (std::sync::Arc::downgrade(texture), view.clone()));
            Some(view)
        }
    })
}

#[cfg(test)]
pub(super) mod tests;
