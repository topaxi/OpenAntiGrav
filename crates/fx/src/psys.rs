//! The particle interpreter: plays a `.pob` emitter tree the original
//! authored, from the user's own disc.
//!
//! Every number this module acts on comes out of
//! [`oag_pob::Emitter`] - schedules, shapes, speeds, lifetimes, the
//! 256-entry colour tables, the keyframed size and alpha channels, the drag
//! modifier, the child/sibling tree. Nothing is transcribed. That is the
//! whole point of it: the previous pass hand-copied one file's four emitters
//! into a `const` table, which was accurate (the parser reproduces it) but
//! neither re-derivable nor usable for the other 34 effects on the disc.
//!
//! # What runs here and what does not
//!
//! [`System`] is the live half - a fixed pool of particles and emitter
//! states, no `wgpu` in it, advanced on the caller's fixed tick. [`Effect`]
//! is the parsed asset it plays, built once at load. The split matters
//! because an [`Effect`] is a kilobyte per emitter (the colour tables) and
//! is shared by every [`System`] playing it, while a [`System`] is fixed
//! arrays a caller can keep one of per ship and reset by assignment.
//!
//! Render-only, like [`crate::exhaust`]: none of this enters `World` or a
//! determinism hash.
//!
//! # The original's units, converted once
//!
//! The interpreter runs on a tick-count `dt`: speeds are world units per
//! **tick**, gravity units per tick², lifetimes and schedules integer
//! **ticks**. [`TICK_HZ`] is the only conversion, and it happens where a
//! value is used, not where it is parsed.
//!
//! # Deliberately not implemented
//!
//! Each of these is authored in files this module already parses, and each
//! would be a visible difference on some effect:
//!
//! - **Sprites on HD.** A PSP `.pob`'s own sprite is sampled, and 2048's
//!   `.gxt` and the PS2's `.pct` ones through [`Effect::parse_with`] - see
//!   [`sprite`] and [`streak`]. HD's `.gtf` load only for the effects its title
//!   lists; the rest draw the procedural falloff in `psys.wesl`.
//! - The animated-attribute selectors `1`, `3`, `4` and `6`, which nothing on
//!   the Pulse discs authors.

use oag_core::Rng;
use oag_core::math::Vec3;
use oag_pob::{self as pob, Channel, ChannelMode, ParticleSystem};

mod colour;
mod distort;
mod emitter_state;
mod error;
pub mod field;
pub mod frames;
pub mod guard;
mod layers;
mod library;
mod near;
pub mod parametric;
mod path;
pub mod playback;
mod pool;
mod pre_age;
pub mod small_sheet;
pub mod spawn;
pub mod sprite;
pub use near::{Cull, NearEye, NearLaw, ViewCone};
pub use path::{effect_path, effect_path_in};
pub mod streak;
pub use colour::{ColourLaw, ColourMode, LIGHT, detonator_mine_blast_entry, light_blend};
use emitter_state::EmitterState;
pub use error::Error;
use frames::FrameAdvance;
pub use library::Library;
use spawn::Spawn;
use sprite::{Atlas, Sheet, Sprite};
use streak::StreakDraw;

/// The original's fixed simulation rate, ticks per second.
///
/// How much life still counts as spent: `life -= dt` can land a rounding error
/// either side of zero. The spawn order is measured, see [`Particle::fresh`].
const LIFE_EPSILON: f32 = 1e-5;

/// Emitter schedules, speeds and lifetimes in a `.pob` are all expressed in
/// ticks; this is the one conversion constant between them and seconds.
pub const TICK_HZ: f32 = 60.0;

/// Particles one [`System`] can hold at once, unless its effect draws from a shared pool
/// ([`Effect::share_pool`]).
///
/// Sized from the corpus rather than tuned: the heaviest tree on the disc,
/// `WO_ROCKET_EXPLO`, schedules about 100 concurrent particles across its
/// seven emitters, and the collision sparks about 57 across four. An
/// emission that would overflow replaces the particle nearest death (see
/// [`particle::expendable_slot`]) rather than being dropped.
pub const MAX_PARTICLES: usize = 256;

/// Sprite template particles one [`System`] holds beside [`MAX_PARTICLES`]. The original
/// allocates each template's particle on its own when the instance starts (HD
/// `Psys_PrepareInstance_q`, `0x00287560`), so a template never takes an emitted particle's
/// place in a full pool (`docs/ghidra/functions/ps3-hdfury-eu/rocket-craft-blast.md`, "The
/// screen wash"). Past this many, templates replace each other.
pub const MAX_TEMPLATE_PARTICLES: usize = 8;

/// Every particle slot of one [`System`]: the emitted pool and the templates' reserve.
pub const PARTICLE_SLOTS: usize = MAX_PARTICLES + MAX_TEMPLATE_PARTICLES;

/// Emitter states one [`System`] can run at once.
///
/// One per emitter in the effect, plus one per live child instance: a
/// per-particle child means an emitter state per *particle* of its parent,
/// which is what needs the headroom.
pub const MAX_EMITTER_STATES: usize = 64;

/// How a particle picks its initial direction.
///
/// The original chooses by emitter shape **and** velocity mode together -
/// `ParticleSystem_SpawnBurst` dispatches the shape, and the sphere shapes
/// then ignore the aim fields entirely. See
/// `docs/ghidra/functions/psp-pulse-usa/particle-system.md`, "The emit frame
/// and the velocity dispatch, settled".
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Direction {
    /// Away from the emitter, along the spawn offset's own direction -
    /// what a sphere or hemisphere shape does for velocity modes 0 and 1
    /// alike. `hemisphere` forces the emitter-local up component positive
    /// (shape 7).
    Radial {
        /// Shape 7 rather than shape 4.
        hemisphere: bool,
    },
    /// A random tangent to the spawn direction - a sphere shape under
    /// velocity mode 2.
    Tangent {
        /// Shape 7 rather than shape 4.
        hemisphere: bool,
    },
    /// `ParticleSystem_AimedVelocity`: elevation over the emitter's
    /// horizontal plane, azimuth added to the spawn heading, both jittered
    /// by the cone half-angle.
    Aimed {
        /// Radians, `+0x50`.
        elevation: f32,
        /// Radians, `+0x54`, added to a uniform heading and so absorbed by
        /// it - kept because it is authored.
        azimuth: f32,
        /// Radians, `+0x58` converted from degrees.
        jitter: f32,
    },
    /// `ParticleSystem_ConeVelocity`: an angle `U(-a, a)` about the
    /// emitter's up axis with `a` the cone half-angle, uniform in azimuth.
    Cone {
        /// Radians, `+0x58` converted from degrees.
        half_angle: f32,
    },
}

/// How a particle is turned into geometry - the draw class the executable's
/// blend table maps the emitter's render-mode index to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Render {
    /// A camera-facing quad at one point: draw classes 1, 2 and 3. Class 3
    /// also carries a roll, which this module does not apply.
    Billboard,
    /// A quad spanned between two points, classes 6 and 7. `from_spawn`
    /// keeps the second point at the spawn position (resource flag
    /// `0x2000000`), which makes a burst radiate; otherwise it is refreshed
    /// every tick and the particle trails its own motion.
    Streak {
        /// Resource flag `0x2000000`.
        from_spawn: bool,
    },
}

/// A particle's blend class - `+0xc0`, dispatched by
/// `ParticleSystem_ApplyBlendClass`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blend {
    /// Class 2: `src_alpha, one`. What every bright emitter uses.
    Additive,
    /// Class 3: `src_alpha, one_minus_src_alpha`. What smoke uses, and why
    /// a dark smoke colour is visible at all - added, it would vanish.
    ///
    /// Class 1 is an alpha-*test* path with no blend at all; it is drawn
    /// here as alpha-over, which is the closer of the two available
    /// pipelines. No corpus emitter uses it.
    AlphaOver,
    /// Class 8: the shock-distortion and heat-haze emitters Omega authors.
    /// Their `psys_normal_heathaze` program writes a signed screen-space
    /// **offset** that the final composite moves the scene by, not a colour:
    /// see [`distort`] and `docs/ghidra/functions/ps4-omega-eu/heat-haze.md`.
    /// Not in either of [`System::extend_vertices`]'s lists.
    Distort,
}

/// What byte value an emitter's colour table and alpha channel treat as
/// fully bright.
///
/// **The two releases author the same effects at different colour scales**,
/// and it is the one thing in a `.pob` that cannot be read out of the file.
/// Measured over both corpora on 2026-08-12:
///
/// | release | RGB reaches | alpha channel reaches |
/// | --- | --- | --- |
/// | PSP, 35 systems | `255` | `255` |
/// | PS2, 41 systems | **`127`, never more** | **`127.5`, never more** |
///
/// The same effect differs by exactly a factor of two: `WO_ROCKET_FLARE`'s
/// first palette entry is `[255, 255, 255, 255]` on the PSP and caps at
/// `127` on the PS2. That is the PS2 GS's convention, where `0x80` rather
/// than `0xff` is 1.0 - and `127.5` is exactly half of `255`.
///
/// **It cannot be detected per file.** One PSP effect's brightest channel is
/// `40` and another's is `216`, so "nothing above 127, therefore PS2" would
/// misread a legitimately dark PSP effect and draw it twice as bright. The
/// container header carries no version or platform word either - both
/// releases write the same `+0x0a` and `+0x0c`. So the caller says, from the
/// source it opened.
///
/// Confidence **80**: the corpus split is total on both discs and the
/// same-effect factor of two is exact, but nothing in the PS2 executable has
/// been read to confirm how it consumes these bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColourScale {
    /// `0..=255`, the PSP GE's convention.
    Full,
    /// `0..=127.5`, the PS2 GS's.
    Half,
}

impl ColourScale {
    /// What to divide an authored byte by to get `0..=1`.
    #[must_use]
    pub fn divisor(self) -> f32 {
        match self {
            Self::Full => 255.0,
            Self::Half => 127.5,
        }
    }
}

/// One emitter of an [`Effect`], in the original's own units.
///
/// A translation of [`oag_pob::Emitter`], not a re-reading of it:
/// the fields this module cannot yet act on are left behind in the parsed
/// record rather than carried here (see the module doc comment).
#[derive(Debug, Clone, PartialEq)]
pub struct EmitterSpec {
    /// The record's authored name, for tests and diagnostics.
    pub name: String,
    /// Ticks the emitter emits for. Ignored under [`EmitterSpec::looping`].
    pub duration_ticks: f32,
    /// The emitter runs until its owner stops it, and
    /// [`EmitterSpec::duration_ticks`] is not a countdown -
    /// [`oag_pob::flags::LOOPING`].
    ///
    /// This is what separates an effect a caller *attaches* - the rocket's
    /// flare, a craft's engine flare, the rain - from one it *fires*. An
    /// attached effect authors a duration anyway (the flare's is 100 ticks,
    /// under three seconds of a ten-second flight) and it means nothing;
    /// reading it as a countdown makes the effect stop halfway through and
    /// invites inventing a re-trigger to cover the gap.
    pub looping: bool,
    /// Ticks between emissions, min and max.
    ///
    /// **Both are at least 1**, which [`Effect::parse`] clamps and the emission
    /// loop depends on: a `(0, 0)` interval never advances `until_next`, so the
    /// loop that drains it spawns for ever and hangs the frame. No disc asset
    /// can produce one, but this is a `pub` struct with `pub` fields and
    /// hand-building an emitter is an invitation the type should not extend -
    /// finding R1 of the 2026-08-18 review. [`Emitters::step`] clamps at the use
    /// site too, so a hand-built `(0, 0)` emits once a tick rather than looping.
    pub interval_ticks: (u32, u32),
    /// Particles per emission, min and max.
    pub per_emission: (u32, u32),
    /// Particle lifetime centre and spread, ticks: `centre + spread * U(-1, 1)`.
    pub lifetime_ticks: (f32, f32),
    /// Ejection speed centre and spread, world units per tick, before the
    /// system's scale.
    pub speed_per_tick: (f32, f32),
    /// Direction law.
    pub direction: Direction,
    /// Per-axis exponential velocity decay applied once per tick; `ONE`
    /// where the emitter authors no drag modifier.
    pub drag_per_tick: Vec3,
    /// Downward acceleration, world units per tick², already gated on the
    /// emitter's `0x200` flag: zero where the flag is clear, however the
    /// field is authored.
    pub gravity_per_tick2: f32,
    /// Modifier type `0x11`, see [`turbulence`].
    pub turbulence: Option<turbulence::Turbulence>,
    /// The emitter's own live-particle cap; an emission that would exceed it
    /// is skipped whole.
    pub live_cap: usize,
    /// Drawn half-size in world units, over the particle's life, before the
    /// system's scale.
    pub size: Channel,
    /// Alpha over the particle's life, in the source's own byte scale -
    /// divide by [`EmitterSpec::colour_divisor`] rather than by 255.
    pub alpha: Channel,
    /// What [`EmitterSpec::alpha`] treats as fully opaque, from the source's
    /// [`ColourScale`]. The palette is already normalised at parse; this is
    /// the alpha channel's share of the same conversion.
    pub colour_divisor: f32,
    /// The emitter's 256 RGBA entries, premultiplied to `0..=1`. **Read
    /// from the user's disc at runtime and never committed** - see
    /// ADR-0006.
    pub palette: Box<[[f32; 4]; 256]>,
    /// Which of them a particle takes.
    pub colour_mode: ColourMode,
    /// The file's own `+0xbc` word, which [`Effect::with_colour_law`] reads.
    pub authored_colour_mode: u32,
    /// Geometry class.
    pub render: Render,
    /// Which of the PSP's pool routines draws the particles, read by [`guard`]'s tests.
    pub draw_class: guard::DrawClass,
    /// Which strip a [`Render::Streak`] builds - see [`streak`].
    pub streak: StreakDraw,
    /// Blend class.
    pub blend: Blend,
    /// A [`Blend::Distort`] emitter's strength, [`pob::Emitter::distort_strength`].
    pub distort_strength: f32,
    /// A class 6 emitter's `kColourScale`, [`pob::Emitter::colour_scale`]; applied only to a
    /// [`StreakDraw::FarBar`], whose effect a title lists
    /// (`oag_title::Effects::far_bars`).
    pub colour_scale: f32,
    /// The near law's size cap, [`pob::Emitter::near_cap`]; read only under [`Effect::near`].
    pub near_cap: Option<f32>,
    /// [`pob::Emitter::frame_range`] as the record holds it; played only through
    /// [`Self::frame_range`].
    pub authored_frame_range: Option<pob::FrameRange>,
    /// The spawn and hold frames this emitter plays, `None` unless the effect is loaded with
    /// [`streak::Kept::flipbooks`].
    pub frame_range: Option<pob::FrameRange>,
    /// The record's size multiplier bounds, when its flags ramp them over the emitter's run
    /// ([`pob::flags::SIZE_RAMP_OVER_RUN`]); played only through [`Self::size_ramp`].
    pub authored_size_ramp: Option<(f32, f32)>,
    /// A particle born `a` of the way through the emitter's run is drawn
    /// `lo + (hi - lo) * (1 - a)` times its size channel: [`streak::Kept::size_ramps`].
    pub size_ramp: Option<(f32, f32)>,
    /// The record's size block baked onto the merged timeline; played only through
    /// [`Self::size_steps`].
    pub authored_size_steps: Option<stepped::SizeSteps>,
    /// The size block stepped one segment per update: [`streak::Kept::stepped_size`].
    pub size_steps: Option<stepped::SizeSteps>,
    /// A system attached to each particle this emitter spawns, as an index
    /// into [`Effect::emitters`].
    pub particle_child: Option<usize>,
    /// A system spawned once where a particle of this emitter dies.
    pub death_child: Option<usize>,
    /// The probability the parent particle actually spawns this emitter, if
    /// it is a child.
    pub spawn_probability: f32,
    /// How much of the parent particle's velocity this emitter's own
    /// particles inherit, if it is a child.
    pub velocity_inherit: f32,
    /// Where in the emitter a particle is born - see [`spawn`].
    pub spawn: Spawn,
    /// `+0x858`, over the emitter's own run: a multiplier on the extent.
    pub emission_scale: Channel,
    /// The selector-2 attribute record, over the emitter's run: the extent's co-factor.
    pub extent_animation: Option<Channel>,
    /// The emitter's clock and burst laws - see [`playback`].
    pub playback: playback::Playback,
    /// The emitter's own sprite, decoded off a PSP disc - see [`sprite`].
    pub sprite: Option<Sprite>,
    /// How [`EmitterSpec::sprite`] divides into frames.
    pub atlas: Atlas,
    /// How a particle walks those frames - see [`frames`].
    pub frames: FrameAdvance,
    /// Where [`EmitterSpec::sprite`] sits on its [`Library`]'s [`Sheet`],
    /// `[u0, v0, u1, v1]`; `None` until a library places it, and for every
    /// emitter drawn with the procedural profile.
    pub sheet_rect: Option<[f32; 4]>,
    /// Pulse PSP's run law: an emitter emits on its first update and then only while
    /// more than one tick of its duration is left, so a `duration` of `d` ticks emits
    /// `d - 1` times (and once for `1`), and a sprite template's particle dies with
    /// one tick of its life left, so a `6`-tick `Glow` is drawn at ages `0..=4`. Read
    /// live on `WO_SHIP_EXPLOSION` (smoke `10` ticks, 18 particles; fire `20`, 19;
    /// spikes `4`, 9; the glow's five draws). `false` for every other source -
    /// [`Effect::without_pulse_psp_draw`].
    pub short_run: bool,
    /// Drawn in the layer before the alpha-over particles instead of with the
    /// additive ones ([`System::extend_underlay_vertices`]), for the one
    /// emitter whose draw the original issues ahead of an alpha-over draw of
    /// its own effect ([`Effect::draw_root_under_alpha`]).
    pub under_alpha: bool,
    /// The place in the race's `oag_fx_render::mod_shader::Stage` that draws this emitter's
    /// particles, each a quad with a `0..1` uv, instead of either blend class
    /// ([`System::extend_shaded`]). A mod's alone.
    pub shader: Option<u16>,
    /// Spawn offsets and velocities skip the emitter node's matrix -
    /// [`pob::flags::WORLD_SPACE`], so [`System::set_frame_scale`] does not reach them.
    pub world_space: bool,
    /// Built from a sprite template, not an emitter record - see [`template`].
    pub template: bool,
    /// A template's rotating, stretched quad - see [`roll::Rotation`].
    pub rotation: Option<roll::Rotation>,
}

/// A parsed `.pob` ready to play: the root emitter first, then the tree
/// depth-first, exactly as [`oag_pob::ParticleSystem::emitters`]
/// returns it.
#[derive(Debug, Clone, PartialEq)]
pub struct Effect {
    /// The resource's own name, e.g. `WO_SHIP_COLL_SPARK_DAMAGE`.
    pub name: String,
    /// The emitter tree.
    pub emitters: Vec<EmitterSpec>,
    /// The wrapping box a weather effect fills - see [`field`].
    pub field: Option<pob::field::FieldBox>,
    /// The root's `+0x98`, how far ahead of the lens a weather effect sits.
    pub view_depth: f32,
    /// The near-camera law this effect's billboards run under, set by the load for a title
    /// that has it (`near`).
    pub near: Option<NearLaw>,
    /// The PSP's near tests and screen-range drop, set by the load for a source that has
    /// them ([`guard`]).
    pub psp_clip: bool,
    /// The size of the particle pool this effect shares, set by the load for a title that has
    /// one ([`pool`]).
    pub pool: Option<usize>,
    /// Which emitters start on [`System::ignite`]: the root and its sibling
    /// chain, but not a child, which starts when its parent's particle does.
    roots: Vec<usize>,
    /// Whether a local-space root (flag `0x2`) rides the frame of whatever the effect is attached
    /// to, as the original's node does. Pulse on the PSP only - [`Self::without_pulse_psp_draw`].
    pub rides_owner_frame: bool,
    /// The length of the rows of the matrix the title spawns this effect through, which
    /// [`System::ignite`] starts from ([`System::set_frame_scale`]).
    pub frame_scale: f32,
    /// Whether the title updates its particles at 30 Hz ([`half_rate`]).
    pub half_rate: bool,
    /// Whether [`Stage::release`] ends an instance with every particle it holds ([`release`]).
    pub ends_whole: bool,
    /// See [`Effect::skipped_templates`].
    skipped_templates: usize,
}

impl Effect {
    /// Parses `data`, a whole `.pob` blob, into a playable effect.
    ///
    /// # Errors
    ///
    /// The blob failing to parse, or an emitter using a draw class, blend class or channel mode
    /// with no traced consumer, which would otherwise reach the pool as a silent no-draw.
    pub fn parse(data: &[u8], scale: ColourScale) -> Result<Self, Error> {
        Self::parse_with(data, scale, &mut |_| None)
    }

    /// [`Self::parse`], taking a sprite the file embeds none of from `external`
    /// (given the authored texture path): 2048's `.gxt` files.
    ///
    /// # Errors
    /// As [`Self::parse`].
    pub fn parse_with(
        data: &[u8],
        scale: ColourScale,
        external: &mut dyn FnMut(&str) -> Option<Sprite>,
    ) -> Result<Self, Error> {
        Self::parse_listed(data, scale, false, external)
    }

    /// [`Self::parse_with`], and with `template_paths` a sprite template whose file embeds
    /// no pixels also asks `external` for the sprite its own record names (Wipeout HD): for
    /// an effect a title lists for its templates.
    ///
    /// # Errors
    /// As [`Self::parse`].
    pub fn parse_listed(
        data: &[u8],
        scale: ColourScale,
        template_paths: bool,
        external: &mut dyn FnMut(&str) -> Option<Sprite>,
    ) -> Result<Self, Error> {
        let system = ParticleSystem::parse(data)?;
        let records = system.emitters(data)?;
        if records.len() > MAX_EMITTER_STATES {
            return Err(Error::TooManyEmitters {
                count: records.len(),
            });
        }

        let emitters = records
            .iter()
            .map(|record| {
                let sprite = Sprite::of_record(&system, data, record, external);
                EmitterSpec::from_record(record, scale, sprite)
            })
            .collect::<Result<Vec<_>, _>>()?;

        let roots = Self::roots_of(&emitters);

        let mut effect = Self {
            name: system.name.clone(),
            emitters,
            field: records.first().and_then(|root| system.field_box(root)),
            view_depth: records
                .first()
                .and_then(|root| system.view_depth(data, root))
                .unwrap_or(0.0),
            near: None,
            psp_clip: false,
            pool: None,
            roots,
            rides_owner_frame: true,
            frame_scale: 1.0,
            half_rate: false,
            ends_whole: false,
            skipped_templates: 0,
        };
        effect.add_templates(&system, data, &records, scale, template_paths, external);
        Ok(effect)
    }

    /// The names of the emitters that play but draw nothing: a [`Blend::Distort`] emitter whose
    /// sprite did not read, since the program displaces by it and a procedural one invents it.
    pub fn undrawn_emitters(&self) -> impl Iterator<Item = &str> {
        self.emitters
            .iter()
            .filter(|spec| spec.blend == Blend::Distort && spec.sprite.is_none())
            .map(|spec| spec.name.as_str())
    }

    /// The emitters [`System::ignite`] starts.
    #[must_use]
    pub fn roots(&self) -> &[usize] {
        &self.roots
    }
}

/// A live instance of an [`Effect`]: one pool of particles and the emitters
/// filling it.
///
/// Render-only state with no `wgpu` in it and no reference to the effect it
/// plays, so a caller can keep one per ship or per projectile and reset it
/// by assignment. Emitter states are a fixed array, as in the simulation (ADR-0003); particles
/// are a `Vec` only so a shared pool's effect can grow it ([`pool`]).
#[derive(Debug, Clone, PartialEq)]
pub struct System {
    /// Empty until the first ignition, then [`PARTICLE_SLOTS`] or more ([`pool`]).
    particles: Vec<Particle>,
    /// How many more newborns a shared pool will take this tick ([`Stage::advance`]).
    room: usize,
    /// The first slot a shared pool's next newborn may take, this tick.
    cursor: usize,
    /// [`System::alive_count`], kept by every write that starts or ends a particle so a shared
    /// pool's room costs no walk over the slots.
    live: usize,
    /// [`System::is_emitting`], kept by every write that starts or stops an emitter so
    /// [`System::is_running`] costs no walk over [`Self::emitters`].
    active_emitters: usize,
    emitters: [EmitterState; MAX_EMITTER_STATES],
    /// The original's severity: multiplies ejection speed and drawn size,
    /// never particle counts.
    scale: f32,
    count_scale: f32, // each emission's count multiple, `1.0`: `System::ignite_counting`
    /// The instance's extent co-factor, `+0x2c` - `1.0` unless a caller
    /// stretches it, which only the Quake does. See [`spawn`].
    extent_scale: f32,
    /// The uniform scale of the matrix the instance was spawned with, which
    /// multiplies every root emitter's spawn offset and ejection velocity
    /// and nothing else - see [`System::set_frame_scale`].
    frame_scale: f32,
    /// The row length of the matrix local-space particles are drawn through, see
    /// [`System::set_ride_scale`].
    ride_scale: f32,
    /// World-space direction the emitter frame's `X` points along - what a
    /// [`Spawn::Line`] spreads its particles over. Unit length and
    /// perpendicular to `up` once [`System::advance`] has run.
    across: Vec3,
    anchor: Vec3,
    /// World-space direction the emitter frame's authored `+Y` currently
    /// maps to - see [`System::advance`]'s own `up` parameter. Always a unit
    /// vector; `new()`'s default is world up, unrotated.
    up: Vec3,
    /// `res+0x54` as a caller holds it for the instance - see [`System::set_azimuth`].
    azimuth: Option<f32>,
    /// The frame local-space particles were last carried to, while they ride it.
    ridden: Option<playback::Frame>,
    /// Whether every particle draws at the instance's current severity rather than the
    /// one it spawned with - see [`System::set_draws_live_severity`].
    live_severity: bool,
    ignitions: u32,
    /// Seconds advanced, the clock a [`turbulence`] force drifts with.
    clock: f32,
    /// The scene light a [`ColourMode::LightBlend`] emitter blends toward: [`LIGHT`] until a
    /// caller samples one ([`Stage::relight`]).
    light: [f32; 3],
}

impl Default for System {
    fn default() -> Self {
        Self::new()
    }
}

impl System {
    /// No live particles, no running emitters.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            particles: Vec::new(),
            room: usize::MAX,
            cursor: 0,
            live: 0,
            active_emitters: 0,
            emitters: [EmitterState::IDLE; MAX_EMITTER_STATES],
            scale: 1.0,
            count_scale: 1.0,
            extent_scale: 1.0,
            frame_scale: 1.0,
            ride_scale: 1.0,
            across: Vec3::X,
            anchor: Vec3::ZERO,
            up: Vec3::Y,
            azimuth: None,
            ridden: None,
            live_severity: false,
            ignitions: 0,
            clock: 0.0,
            light: LIGHT,
        }
    }

    /// Starts `effect`'s root emitters at `point`.
    ///
    /// `scale` is the original's severity - the instance field that
    /// multiplies every emitter's ejection speed and every particle's drawn
    /// size, and nothing else. `1.0` is the neutral value; the collision
    /// sparks derive theirs from the impact (see [`crate::sparks`]).
    ///
    /// Nothing spawns here: the first particles appear on the next
    /// [`System::advance`], exactly like the original's first emitter
    /// update. Unconditional - a caller wanting one burst per contact owns
    /// that discipline.
    pub fn ignite(&mut self, effect: &Effect, point: Vec3, scale: f32) {
        self.prepare_slots();
        self.cursor = 0;
        self.scale = scale;
        self.count_scale = 1.0;
        self.frame_scale = effect.frame_scale;
        self.anchor = point;
        for &root in effect.roots() {
            let spec = &effect.emitters[root];
            self.start(root, spec.run_ticks(), point, Vec3::ZERO, Vec3::ZERO);
        }
        self.ignitions += 1;
    }

    /// Sets the scene light this instance's [`ColourMode::LightBlend`] emitters blend toward,
    /// once per update the way HD's `Psys_BuildUpdateContext` samples it: every live particle
    /// takes the current light, not the one it spawned under.
    pub fn set_light(&mut self, light: [f32; 3]) {
        self.light = light;
    }

    /// The severity the system plays at - see [`Self::ignite`]'s `scale`.
    #[must_use]
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Changes this system's own severity - see [`Self::ignite`]'s own
    /// `scale` argument for what it multiplies. Every particle already alive
    /// keeps the size and speed it spawned with; only particles emitted
    /// *after* this call read the new value, the same way [`Self::ignite`]'s
    /// own assignment only ever affected what came after it.
    ///
    /// For an effect the caller re-scales every tick to something the
    /// original itself recomputes continuously - the Quake's own wave, whose
    /// width tracks the track's own as it travels - rather than one fixed at
    /// spawn. See [`Stage::rescale`].
    pub fn rescale(&mut self, scale: f32) {
        self.scale = scale;
    }

    /// Sets the extent co-factor and the frame's `X` - what the Quake does
    /// to its `WO_QUAKE` every tick, and nothing else. See [`spawn`]: only
    /// where particles are born changes, never their size or speed.
    pub fn stretch(&mut self, extent_scale: f32, across: Vec3) {
        self.extent_scale = extent_scale;
        self.across = across;
    }

    /// Stops every emitter without touching the live particles.
    ///
    /// What the owner of an attached effect calls when it goes away: a
    /// rocket that detonates takes its flare's *emission* with it and
    /// leaves the flare's last particles to finish their own lives, which
    /// is why smoke can outlive the thing that made it.
    ///
    /// A [`EmitterSpec::looping`] effect ends no other way.
    pub fn stop(&mut self) {
        for state in &mut self.emitters {
            state.active = false;
        }
        self.active_emitters = 0;
    }

    /// Emits due particles, then ages, moves and expires live ones, by `dt`
    /// seconds.
    ///
    /// `anchor` is where the effect's *root* emitters are now - the
    /// original's emitter node rides whatever it is parented to, so moving
    /// it is the caller's job and a burst from a moving scrape strings out
    /// along the hull's path. Child instances keep their own anchors.
    ///
    /// `up` is the world-space direction the emitter frame's authored `+Y`
    /// currently maps to - what [`Direction::Aimed`]'s elevation is measured
    /// from, [`Direction::Cone`]'s axis, and the component
    /// [`Direction::Radial`]'s hemisphere forces positive. Like `anchor`, a
    /// caller supplies it fresh every tick rather than once at
    /// [`System::ignite`]: nothing spawns before the first `advance`, and an
    /// attach point that rotates (a banking hull) needs the *live* frame, not
    /// the one it had when the emitter first fired. `Vec3::Y` is the
    /// original's own default - every `Ship Collision Fx` locator measured
    /// authors an identity rotation (`docs/formats/pob.md`, "the authored
    /// emitter-node frame") - and is what every caller but the collision
    /// sparks passes.
    pub fn advance(&mut self, effect: &Effect, dt: f32, anchor: Vec3, up: Vec3, rng: &mut Rng) {
        self.hold_still();
        let dt_ticks = dt * TICK_HZ;
        let moved = anchor - self.anchor;
        self.anchor = anchor;
        self.up = up.try_normalize().unwrap_or(Vec3::Y);
        self.across = spawn::frame_x(self.across, self.up);
        self.ride(effect);
        self.cursor = 0;
        self.emit(effect, dt_ticks, moved, rng);
        self.clock += dt;
        self.integrate(effect, dt, dt_ticks, rng);
    }

    /// Runs every active emitter's schedule for one tick.
    ///
    /// Child instances a spawn asks for are started **after** the whole
    /// loop, for the same reason [`System::integrate`] defers its death
    /// children: starting one mid-loop can claim the very slot being
    /// updated (`start_at` recycles the active instance nearest its end
    /// once the pool saturates), and the write-back would then either lose
    /// the child or run the child's state under the parent's spec. It also
    /// matches the original, whose freshly attached instance first updates
    /// on the *next* `ParticleSystem_Update`.
    fn emit(&mut self, effect: &Effect, dt_ticks: f32, moved: Vec3, rng: &mut Rng) {
        let mut children: Vec<(usize, Vec3, Vec3)> = Vec::new();
        let mut templates_rng: Option<Rng> = None;
        for index in 0..self.emitters.len() {
            if !self.emitters[index].active {
                continue;
            }
            // A root instance follows the caller's anchor; a child rides
            // the parent particle it was spawned off.
            let state = &mut self.emitters[index];
            let before = state.anchor;
            if state.is_child {
                state.anchor += state.drift * (dt_ticks / TICK_HZ);
            } else {
                state.anchor += moved;
            }

            // The schedule is advanced in place and only the three values a
            // spawn needs are copied out, so nothing here can be clobbered
            // by a spawn.
            let (spec_index, anchor, inherited, is_child) = {
                let state = &self.emitters[index];
                (state.spec, state.anchor, state.inherited, state.is_child)
            };
            let pull_back = before - anchor;
            // A child instance is attached with a matrix of unit rows, so only a
            // root carries the frame's scale.
            let frame_scale = if is_child { 1.0 } else { self.frame_scale };
            let spec = &effect.emitters[usize::from(spec_index)];
            let run = spec.run_ticks();
            let burst = spec.burst(self.emitters[index].ticks_left, frame_scale);
            let dt_ticks = dt_ticks * spec.playback.rate;
            // The templates draw from one copy of the shared stream, taken at the first: each
            // takes the values it would have taken, and every other particle what it would have
            // without them.
            let rng: &mut Rng = if spec.template {
                templates_rng.get_or_insert_with(|| rng.clone())
            } else {
                &mut *rng
            };
            loop {
                let state = &mut self.emitters[index];
                // `short_run`: past the first update, the last tick of a finite run
                // does not emit.
                let spent = spec.short_run && run.is_finite() && state.ticks_left < run;
                if state.until_next > 0.0
                    || state.ticks_left <= 0.0
                    || (spent && state.ticks_left <= dt_ticks)
                {
                    break;
                }
                // **`max(1)` here as well as in `Effect::parse`.** A zero
                // interval leaves `until_next` where it was and this loop
                // never terminates - see [`EmitterSpec::interval_ticks`]. The
                // parser cannot produce one; a caller constructing the pub
                // struct by hand can, and a hung frame is a bad way to find
                // out.
                state.until_next += random_range(rng, spec.interval_ticks).max(1.0);
                let count = self.emission_count(random_range(rng, spec.per_emission));
                if spec.live_cap > 0 && self.live_for(spec_index) + count > spec.live_cap {
                    continue;
                }
                let (start, pull_back) = spec.playback.burst_draws(pull_back, rng);
                for i in 0..count {
                    let burst = burst.particle((i, count), start, pull_back);
                    children.extend(self.spawn(effect, spec_index, anchor, inherited, burst, rng));
                }
            }
            let state = &mut self.emitters[index];
            state.until_next -= dt_ticks;
            state.ticks_left -= dt_ticks;
            if state.ticks_left <= 0.0 {
                state.active = false;
                self.active_emitters -= 1;
            }
        }

        for (child, anchor, velocity) in children {
            self.start_child(effect, child, anchor, velocity, rng);
        }
    }

    /// Ages and moves every live particle.
    fn integrate(&mut self, effect: &Effect, dt: f32, dt_ticks: f32, rng: &mut Rng) {
        // Deaths are collected first: spawning a death child inside the
        // loop would borrow the pool twice, and a child spawned this tick
        // must not also be advanced by it.
        let mut deaths: Vec<(usize, Vec3, Vec3)> = Vec::new();
        for particle in &mut self.particles {
            if !particle.alive() {
                continue;
            }
            let spec = &effect.emitters[usize::from(particle.spec)];
            // `+0xc` and `DAT_08b6207c`: every consumer runs on the emitter's own rate.
            let (dt, dt_ticks) = (dt * spec.playback.rate, dt_ticks * spec.playback.rate);
            template::ride(spec, particle, self.anchor);
            if std::mem::take(&mut particle.fresh) && !effect.half_rate {
                if let Some(rotation) = &spec.rotation {
                    particle.roll = rotation.advance(particle, 0.0, 0.0, dt_ticks);
                }
                continue;
            }
            if !matches!(spec.render, Render::Streak { from_spawn: true }) {
                particle.origin = particle.position;
            }
            // `pow(k, dt_ticks)` per axis, as `ParticleSystem_Update` precomputes it.
            let drag = Vec3::new(
                spec.drag_per_tick.x.powf(dt_ticks),
                spec.drag_per_tick.y.powf(dt_ticks),
                spec.drag_per_tick.z.powf(dt_ticks),
            );
            particle.velocity *= drag;
            particle.velocity.y += spec.gravity_per_tick2 * TICK_HZ * TICK_HZ * dt;
            turbulence::apply(spec, particle, self.clock, dt_ticks);
            particle.position += particle.velocity * dt;
            if effect.half_rate {
                half_rate::after_move(spec, particle);
            }
            let before = 1.0 - (particle.life / particle.max_life).clamp(0.0, 1.0);
            particle.life -= dt;
            let after = 1.0 - (particle.life / particle.max_life).clamp(0.0, 1.0);
            if let Some(rotation) = &spec.rotation {
                particle.roll = rotation.advance(particle, before, after, dt_ticks);
            }
            if let Some(steps) = &spec.size_steps {
                let step = dt / particle.max_life;
                steps.advance(particle, (before, after), step, effect.half_rate);
            }
            let frames = spec.atlas.frames();
            let hold = spec.frame_range.map(|range| range.hold);
            spec.frames
                .step(particle, before, after, dt_ticks, frames, hold);
            let last_tick = match (spec.template, spec.short_run, effect.half_rate) {
                (true, true, _) => dt,
                (false, _, true) => -half_rate::grace_ticks(particle) * dt,
                _ => 0.0,
            };
            if particle.life <= LIFE_EPSILON + last_tick {
                let (position, velocity) = (particle.position, particle.velocity);
                *particle = Particle::DEAD;
                self.live -= 1;
                if let Some(child) = spec.death_child {
                    deaths.push((child, position, velocity));
                }
            }
        }

        for (child, position, velocity) in deaths {
            self.start_child(effect, child, position, velocity, rng);
        }
    }

    /// One new particle for emitter `spec_index`, at `anchor`.
    ///
    /// Returns the per-particle child the emitter asks for, if any, for the
    /// caller to start once it is done walking the emitter pool.
    fn spawn(
        &mut self,
        effect: &Effect,
        spec_index: u16,
        anchor: Vec3,
        inherited: Vec3,
        burst: playback::Burst,
        rng: &mut Rng,
    ) -> Option<(usize, Vec3, Vec3)> {
        let spec = &effect.emitters[usize::from(spec_index)];
        let frame_scale = if spec.world_space {
            if self.ridden.is_some() {
                self.ride_scale
            } else {
                1.0
            }
        } else {
            burst.frame_scale
        };
        let (direction, offset) = spawn::place(
            spec.spawn,
            (spec.direction, self.azimuth),
            self.scale * self.extent_scale * burst.extent * frame_scale,
            (self.across, self.up),
            burst.phi,
            rng,
        );
        let anchor = anchor + offset + burst.shift;
        // `centre + spread * U(-1, 1)`, the original's `Psys_RandSpread`,
        // units per tick converted to per second once.
        let speed = (spec.speed_per_tick.0 + spec.speed_per_tick.1 * signed_unit(rng))
            * self.scale
            * frame_scale
            * TICK_HZ;
        let life_ticks = spec.lifetime_ticks.0 + spec.lifetime_ticks.1 * signed_unit(rng);
        if effect.half_rate && life_ticks <= 0.0 {
            return None;
        }
        let life_ticks = life_ticks.max(1.0) * burst.lifetime;
        let life = life_ticks / TICK_HZ;

        let mut particle = Particle {
            position: anchor,
            before: anchor,
            velocity: direction * speed + inherited,
            origin: anchor,
            life,
            max_life: life,
            spec: spec_index,
            colour_index: (rng.next_u32() & 0xff) as u8,
            size_sample: rng.next_f32(),
            alpha_sample: rng.next_f32(),
            scale: self.scale,
            ramp: burst.size,
            // `Psys_RandIntRange(0, frames - 1)` under the random-frame
            // flag, drawn only when a sprite on the sheet shows it, so the
            // procedural profile (every PS2 and HD effect) draws what it did.
            frame: spec.random_frame(rng),
            frame_at: 0.0,
            fresh: true,
            roll: 0.0,
            turn: 1.0,
            spin_sample: 0.0,
            stepped_size: 0.0,
            size_segment: 0,
            updates: 0,
            two_ticks_ago: anchor,
        };
        particle.frame_at = f32::from(particle.frame);
        if let Some(steps) = &spec.size_steps {
            steps.seed(&mut particle);
        }
        if let Some(rotation) = &spec.rotation {
            rotation.start(&mut particle, rng);
        }
        let slot = self.slot_for(effect, spec.template)?;
        self.put(slot, particle);

        spec.particle_child
            .map(|child| (child, particle.position, particle.velocity))
    }

    /// Starts a child instance if its probability says so.
    ///
    /// `velocity` is the parent particle's, unscaled: it is what the child
    /// instance *rides*. The child's own `+0x4d0` scales only what the
    /// child's particles inherit on top of their own ejection - a
    /// `SMOKEMUSHROOM` at `0.03` still travels with the debris it is
    /// attached to, while its smoke barely carries any of that motion.
    fn start_child(
        &mut self,
        effect: &Effect,
        child: usize,
        anchor: Vec3,
        velocity: Vec3,
        rng: &mut Rng,
    ) {
        let spec = &effect.emitters[child];
        if spec.spawn_probability < 1.0 && rng.next_f32() >= spec.spawn_probability {
            return;
        }
        self.start_at(
            child,
            spec.run_ticks(),
            anchor,
            velocity,
            velocity * spec.velocity_inherit,
            true,
        );
    }

    /// Claims an emitter slot, replacing the one nearest its own end when
    /// every slot is busy.
    fn start(&mut self, spec: usize, ticks: f32, anchor: Vec3, drift: Vec3, inherited: Vec3) {
        self.start_at(spec, ticks, anchor, drift, inherited, false);
    }

    fn start_at(
        &mut self,
        spec: usize,
        ticks: f32,
        anchor: Vec3,
        drift: Vec3,
        inherited: Vec3,
        is_child: bool,
    ) {
        let mut slot = 0;
        let mut shortest = f32::INFINITY;
        for (index, state) in self.emitters.iter().enumerate() {
            if !state.active {
                slot = index;
                break;
            }
            if state.ticks_left < shortest {
                shortest = state.ticks_left;
                slot = index;
            }
        }
        if !self.emitters[slot].active {
            self.active_emitters += 1;
        }
        self.emitters[slot] = EmitterState {
            spec: spec as u16,
            ticks_left: ticks,
            until_next: 0.0,
            anchor,
            drift,
            inherited,
            is_child,
            active: true,
        };
    }

    /// Live particles authored by one emitter - what its `+0xa0` cap counts.
    ///
    /// **Counted across every live instance of that emitter, where the
    /// original's cap is per instance.** It binds identically for a root,
    /// which only ever has one instance; it is stricter than the original
    /// for a per-particle child that runs several at once with a tight cap.
    /// Making it exact needs a particle to remember which *instance* spawned
    /// it, and an instance slot is recycled, so that is a generation counter
    /// rather than a field - not worth it until an effect is seen to need
    /// it.
    fn live_for(&self, spec: u16) -> usize {
        self.particles
            .iter()
            .filter(|particle| particle.alive() && particle.spec == spec)
            .count()
    }

    /// How many particles are currently live.
    #[must_use]
    pub fn alive_count(&self) -> usize {
        self.particles.iter().filter(|p| p.alive()).count()
    }

    /// Whether any emitter is still running - the part of an effect that
    /// reads its anchor. Particles already out live on without it.
    #[must_use]
    pub fn is_emitting(&self) -> bool {
        self.active_emitters > 0
    }

    /// Whether anything is still emitting or alive.
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.live > 0 || self.active_emitters > 0
    }

    /// How many times [`System::ignite`] has fired, ever - for trigger-discipline
    /// tests, which particle counts cannot serve once a burst spans tens of ticks.
    #[must_use]
    pub fn ignitions(&self) -> u32 {
        self.ignitions
    }
}

/// Effects a [`Stage`] plays at once.
///
/// A [`System`] is one effect's pool, so a second rocket needs a second
/// [`System`], not a bigger one: `WO_ROCKET_EXPLO` alone schedules about 150
/// concurrent particles and four of its seven emitters author a `2000` cap
/// that never binds, so two explosions sharing a pool would evict each
/// other's particles rather than queue.
///
/// **Sixty-four, sized by a measured peak.** A wrecked craft holds about
/// twenty instances for as long as it burns, ten attached `WO_SHIP_DEATH_SPARKS`
/// and ten `WO_SHIP_FXNODE_EXPLO`, and [`Stage::attach`] refuses with fewer than
/// [`RESERVED_FOR_BURSTS`] left. Eleven headless stock Pulse races of eight
/// craft peaked at 16 to 29 instances that are not trail hits, with one wreck;
/// two wrecks and the reserve put the need near 55, and a run with two mods
/// loaded reached 56. Trail hits are [`Stage::play_expendable`] and take what is
/// left (up to 112 at once in those runs). The pool is 26,784 bytes an
/// instance, 1.7 MB in all (a shared-pool effect grows its own past that), and [`MAX_VERTICES`] sizes three
/// 100-byte-vertex buffers at `MAX_INSTANCES * PARTICLE_SLOTS * 6`, 29.0 MiB on
/// the GPU. `docs/formats/pulse-absent-effects.md`, "Trail-hit burst budget".
pub const MAX_INSTANCES: usize = 64;

/// Instances [`Stage::attach`] refuses to take, so a detonation always has
/// somewhere to play.
///
/// Without it a full grid's engine flares plus a volley of rockets would own
/// every instance and the explosions - the effect the player is actually
/// looking at - would be the ones dropped.
const RESERVED_FOR_BURSTS: usize = 6;

/// How many instances [`Stage::play_held`] keeps at once; past it, it is [`Stage::play`].
const MAX_HELD: usize = 4;

/// A [`Stage`] instance a caller still owns.
///
/// Carries the instance's generation, so a handle kept past
/// [`Stage::detach`] is inert rather than aimed at whatever took the slot
/// next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Playing {
    index: u16,
    generation: u32,
}

/// One slot of a [`Stage`].
#[derive(Debug, Clone)]
struct Instance {
    /// `None` on a slot that has never been used.
    effect: Option<std::sync::Arc<Effect>>,
    system: System,
    /// Where the root emitters are. Fixed for a burst; the owner's current
    /// position for an attached instance.
    anchor: Vec3,
    /// Set while a caller owns this instance. An attached instance is never
    /// recycled out from under its owner.
    attached: bool,
    /// Not recycled by a burst while it runs: see [`Stage::play_held`].
    held: bool,
    /// Yields its slot to any other effect: see [`Stage::play_expendable`].
    expendable: bool,
    /// [`Stage::claims`] when the slot was last claimed; the oldest expendable instance goes first.
    claimed: u64,
    /// Bumped every time the slot is claimed.
    generation: u32,
    /// The emitter frame's `+Y` in world space - see [`Stage::orient`].
    up: Vec3,
}

impl Instance {
    const IDLE: Self = Self {
        effect: None,
        system: System::new(),
        anchor: Vec3::ZERO,
        attached: false,
        held: false,
        expendable: false,
        claimed: 0,
        generation: 0,
        up: Vec3::Y,
    };

    fn busy(&self) -> bool {
        self.attached
            || self
                .effect
                .as_deref()
                .is_some_and(|_| self.system.is_running())
    }
}

/// Several [`Effect`]s playing at once, each in its own [`System`].
///
/// This is the general mechanism the whole `Data\Psys` set wants and the
/// reason no effect needs a hand-authored stand-in any more: an effect is
/// either **fired** ([`Stage::play`]) - a detonation, an impact burst, one
/// position for its whole life - or **attached** ([`Stage::attach`]) to
/// something that moves, followed every tick ([`Stage::follow`]) and stopped
/// when its owner goes away ([`Stage::detach`]). The two cases are the
/// original's own: `Rocket_Init` attaches `WO_ROCKET_FLARE` to the rocket
/// while `Rocket_Update` fires `WO_ROCKET_EXPLO_TRACK` where it hits.
///
/// Render-only state, like the [`System`]s in it. What is *not* here is any
/// decision about which effect plays when - that is per-effect
/// reverse-engineering and lives with the caller that recovered it.
#[derive(Debug, Clone)]
pub struct Stage {
    instances: Box<[Instance]>,
    /// How many times an instance has been claimed.
    claims: u64,
}

impl Default for Stage {
    fn default() -> Self {
        Self::new()
    }
}

impl Stage {
    /// An empty stage, with every pool allocated up front.
    ///
    /// Boxed rather than inline: [`MAX_INSTANCES`] pools is a few hundred
    /// kilobytes and the owner of a stage is itself often moved.
    #[must_use]
    pub fn new() -> Self {
        let mut instances = vec![Instance::IDLE; MAX_INSTANCES].into_boxed_slice();
        for instance in &mut instances {
            instance.system.particles.reserve_exact(PARTICLE_SLOTS);
        }
        Self {
            instances,
            claims: 0,
        }
    }

    /// Fires `effect` at `point` and forgets it.
    ///
    /// `scale` is the original's severity - see [`System::ignite`]. Returns
    /// `None` only when every instance is attached, which
    /// [`RESERVED_FOR_BURSTS`] is there to prevent.
    ///
    /// Recycles the *unattached* instance with the fewest live particles
    /// when nothing is free, an [`Self::play_expendable`] one before any
    /// other: a burst that has thinned out is the least visible thing to cut
    /// short.
    pub fn play(
        &mut self,
        effect: &std::sync::Arc<Effect>,
        point: Vec3,
        scale: f32,
    ) -> Option<Playing> {
        let index = self.free_slot().or_else(|| self.victim(false))?;
        Some(self.claim(index, effect, point, scale, false))
    }

    /// [`Self::play`] for a surface that stands somewhere, a mod's portal or marker: it holds
    /// its slot until it ends. A burst recycles the live instance with the fewest particles,
    /// which is the one lone quad a surface is, and a pool full of a title's sparks would take
    /// it on the next tick. At most [`MAX_HELD`], so bursts always have the rest.
    pub fn play_held(
        &mut self,
        effect: &std::sync::Arc<Effect>,
        point: Vec3,
        scale: f32,
    ) -> Option<Playing> {
        let held = self
            .instances
            .iter()
            .filter(|instance| instance.held && instance.system.is_running())
            .count();
        let playing = self.play(effect, point, scale)?;
        self.instances[usize::from(playing.index)].held = held < MAX_HELD;
        Some(playing)
    }

    /// Starts `effect` at `point` and hands the caller a handle to keep it
    /// there.
    ///
    /// The caller must [`Stage::follow`] it every tick and [`Stage::detach`]
    /// it when whatever carries it goes away; an attached instance is never
    /// recycled, so a handle that is never detached leaks its slot for as
    /// long as the stage lives.
    ///
    /// Returns `None` when fewer than [`RESERVED_FOR_BURSTS`] instances
    /// would be left free, an [`Self::play_expendable`] one counting as free.
    /// A caller that gets `None` draws nothing rather than something
    /// invented.
    pub fn attach(
        &mut self,
        effect: &std::sync::Arc<Effect>,
        point: Vec3,
        scale: f32,
    ) -> Option<Playing> {
        if self.free_count() + self.expendable_count() <= RESERVED_FOR_BURSTS {
            return None;
        }
        let index = self.free_slot().or_else(|| self.victim(true))?;
        Some(self.claim(index, effect, point, scale, true))
    }

    /// Moves an attached instance's root emitters to `point`.
    ///
    /// A no-op on a stale handle. Particles already emitted stay where they
    /// were, which is what strings a flare out behind a moving rocket.
    pub fn follow(&mut self, playing: Playing, point: Vec3) {
        if let Some(instance) = self.get_mut(playing) {
            instance.anchor = point;
        }
    }

    /// Points an attached instance's emitter-frame `+Y` along `up` - the
    /// Rocket's flare frame is quarter-turned so its `+Y` is the direction of
    /// travel (`rocket-visuals.md`, 2026-09-24). A no-op on a stale handle.
    pub fn orient(&mut self, playing: Playing, up: Vec3) {
        if let Some(instance) = self.get_mut(playing) {
            instance.up = up;
        }
    }

    /// [`Self::orient`] for a fired or held handle (`orient` addresses attached instances
    /// alone): a wall-glance burst leaning off its wall, a mod's marker square to the road.
    /// A no-op on a stale handle.
    pub fn orient_surface(&mut self, playing: Playing, up: Vec3) {
        if let Some(instance) = self
            .instances
            .get_mut(usize::from(playing.index))
            .filter(|instance| instance.generation == playing.generation)
        {
            instance.up = up;
        }
    }

    /// Changes an attached instance's own severity - see [`System::rescale`].
    ///
    /// A no-op on a stale handle, the same shape [`Self::follow`] takes.
    pub fn rescale(&mut self, playing: Playing, scale: f32) {
        if let Some(instance) = self.get_mut(playing) {
            instance.system.rescale(scale);
        }
    }

    /// Sets an attached instance's extent co-factor and frame `X` - see
    /// [`System::stretch`].
    pub fn stretch(&mut self, playing: Playing, extent_scale: f32, across: Vec3) {
        if let Some(instance) = self.get_mut(playing) {
            instance.system.stretch(extent_scale, across);
        }
    }

    /// Stops an attached instance emitting and releases the slot back to the
    /// stage; live particles finish their own lives - see [`System::stop`] -
    /// so the slot stays busy a moment longer. [`Stage::kill`] ends them.
    pub fn detach(&mut self, playing: Playing) {
        if let Some(instance) = self.get_mut(playing) {
            instance.attached = false;
            instance.system.stop();
        }
    }

    /// Advances every playing instance by `dt` seconds.
    ///
    /// Each instance's own `up` - world `+Y` unless [`Stage::orient`] set one,
    /// which the Rocket's flare does: its frame is the rocket's, turned so
    /// `+Y` runs down the flight path. See [`System::advance`]'s own `up`
    /// parameter for what it steers.
    pub fn advance(&mut self, dt: f32, rng: &mut Rng) {
        let mut room = self.pool_room();
        for instance in &mut self.instances {
            let Some(effect) = instance.effect.as_deref() else {
                continue;
            };
            if !instance.attached && !instance.system.is_running() {
                instance.system.release_slots();
                continue;
            }
            let shared = room.filter(|_| effect.pool.is_some());
            if let Some(room) = shared {
                instance.system.room = room;
            }
            instance
                .system
                .advance(effect, dt, instance.anchor, instance.up, rng);
            if shared.is_some() {
                room = Some(instance.system.room);
            }
        }
    }

    /// Samples `light` at every playing instance whose effect has a [`ColourMode::LightBlend`]
    /// emitter, at its position, and hands it to the instance ([`System::set_light`]). The
    /// caller owns the scene's lighting; an instance it never relights keeps [`LIGHT`].
    pub fn relight(&mut self, mut light: impl FnMut(Vec3) -> [f32; 3]) {
        for instance in &mut self.instances {
            let Some(effect) = instance.effect.as_deref() else {
                continue;
            };
            if !instance.busy() || !effect.is_lit() {
                continue;
            }
            instance.system.set_light(light(instance.anchor));
        }
    }

    /// How many instances are emitting or still hold live particles.
    #[must_use]
    pub fn playing_count(&self) -> usize {
        self.instances.iter().filter(|i| i.busy()).count()
    }

    /// Live particles across the whole stage - what
    /// `oag_fx_render::psys::Pipeline::upload`'s buffer has to hold.
    #[must_use]
    pub fn alive_count(&self) -> usize {
        self.instances
            .iter()
            .map(|instance| instance.system.alive_count())
            .sum()
    }

    /// Whether `playing` still names the instance it was handed out for.
    #[must_use]
    pub fn is_playing(&self, playing: Playing) -> bool {
        self.instance(playing).is_some()
    }

    fn free_slot(&self) -> Option<usize> {
        self.instances.iter().position(|instance| !instance.busy())
    }

    fn free_count(&self) -> usize {
        self.instances.iter().filter(|i| !i.busy()).count()
    }

    fn claim(
        &mut self,
        index: usize,
        effect: &std::sync::Arc<Effect>,
        point: Vec3,
        scale: f32,
        attached: bool,
    ) -> Playing {
        self.claims += 1;
        let instance = &mut self.instances[index];
        instance.claimed = self.claims;
        instance.generation = instance.generation.wrapping_add(1);
        instance.effect = Some(effect.clone());
        instance.system.reset();
        instance.anchor = point;
        instance.attached = attached;
        instance.held = false;
        instance.expendable = false;
        instance.up = Vec3::Y;
        instance.system.ignite(effect, point, scale);
        Playing {
            index: index as u16,
            generation: instance.generation,
        }
    }

    fn instance(&self, playing: Playing) -> Option<&Instance> {
        self.instances
            .get(usize::from(playing.index))
            .filter(|instance| instance.generation == playing.generation && instance.attached)
    }

    fn get_mut(&mut self, playing: Playing) -> Option<&mut Instance> {
        self.instances
            .get_mut(usize::from(playing.index))
            .filter(|instance| instance.generation == playing.generation && instance.attached)
    }
}

mod counted;
mod direction;
mod expendable;
mod sample;
use direction::{direction_for, signed_unit};
use sample::{channel_sample, random_range};
mod draw_limits;
mod frame;
mod half_rate;
pub use draw_limits::{BLEND, BLEND_ALPHA_OVER, MAX_VERTICES};

mod between_ticks;
mod carried;
mod particle;
mod record;
mod release;
mod riding;
mod tint;
use particle::Particle;
pub use tint::Tint;
mod quad;
use quad::{billboard, quad};

mod roll;
pub mod stepped;
mod template;
pub mod turbulence;

#[cfg(test)]
mod frame_tests;
#[cfg(test)]
mod running_tests;
#[cfg(test)]
mod tests;
