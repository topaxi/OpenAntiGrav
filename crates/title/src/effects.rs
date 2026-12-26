//! What a title throws, and where it does so differently: per-title race
//! behaviour as data, so a generic crate asks the title instead of comparing its
//! name. [ADR-0058] is the decision; this is its first axis.
//!
//! # Differences from the ADR's sketch
//!
//! ADR-0058 section 5 is "a sketch to fix the vocabulary, not a signature". Where
//! the code forced a different shape:
//!
//! - **[`Origin`], not `Provenance`.** [`Provenance`](crate::Provenance) already
//!   names the boot chain's two-valued tag (`Measured` or `Declared`), is
//!   re-exported at this crate's root and matched in `oag-game`; a second enum
//!   under the same name would be a trap. `Origin` is the ADR's `Provenance`
//!   with its three variants.
//! - **[`Effects`] is an array indexed by [`Trigger`], built with
//!   [`Effects::with`], not a slice of `(Trigger, EffectSpec)`.** ADR item 4
//!   wants a title to build its table from another's, and a `const` slice
//!   cannot be updated, only replaced whole; `with` is a `const fn` over a
//!   fixed-size array, so a new [`Trigger`] cannot be added without growing
//!   [`Trigger::COUNT`] and answering it in [`Effects::engine`] or by a title.
//! - **[`EffectSpec::effect`] is one name.** A moment that throws several
//!   effects (a wreck throws three) is several triggers.
//! - **[`Burst`] lives here** (it was `oag_raceplay::AbsorbBurst`): this crate is
//!   below `oag-raceplay`, and a title's table has to be able to hold it.
//!
//! # 2048 and Omega
//!
//! Both carry [`Effects::engine`] plus two entries taken from HD's measured law
//! ([`Origin::InheritedFrom`] `"Wipeout HD"`): the absorb burst ([`Burst::HD`], over the six
//! `absorb` locators every hull ships) and the Cannon's craft-hit spark. Neither throws Pulse's
//! `Ship_Damage` hull spark or its wreck effects: HD's own mechanisms are the nearer lineage,
//! and HD names no wreck effect, so a wrecked 2048 or Omega craft draws none (the loader says
//! so). The trigger sites are unread on both; a string in Omega's executable is not a measured
//! trigger.
//!
//! [ADR-0058]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0058-per-title-behaviour-is-title-data-with-provenance.md

use crate::engine_effects;
use oag_disc::Platform;

/// Where one entry of a title's behaviour table came from.
///
/// The same idea [`Provenance`](crate::Provenance) gave the boot chain, extended
/// to a third answer, and required with no default for the same reason: it is
/// what stops a guess arriving as a measurement by omission. Anything that
/// shows a [`Origin::Chosen`] entry to a person says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Read off this title's own executable or data, or watched running. The
    /// comment beside the entry cites the page that measures it.
    Measured,
    /// The law of the named title, checked and found to apply (or taken to
    /// apply, per the project's rule that an unmeasured title runs Pulse's) and
    /// not re-measured on this one.
    InheritedFrom(&'static str),
    /// Not measured; picked by the project. Carries no confidence score.
    Chosen,
}

/// A moment in a race a title answers with an effect.
///
/// One effect per trigger. A moment that throws several (a wreck throws three)
/// is several triggers, so the effect a firing site wants is an index and a
/// misspelt one is a compile error. [`Self::ALL`] is in the order the loader
/// loads them, which is the order its report reads in.
///
/// Added to per trigger as each is read: one measured on a single title alone
/// would stay a title-local constant until a second corpus exists (ADR-0058).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// A craft's damaging wall contact.
    CollisionSpark,
    /// A contact that cannot damage: the collision cage's, whose contact record carries
    /// friction `0` (`Ship_DispatchCollisionFx`'s `damaged` is `friction > 0`).
    CollisionSparkNoDamage,
    /// A weapon hit lands on a craft, thrown from its own hull's locators.
    HitSpark,
    /// A Rocket in flight.
    RocketFlare,
    /// A Missile in flight, at two anchors.
    MissileFlare,
    /// A Plasma bolt, charging and in flight.
    PlasmaFlare,
    /// A Plasma detonation's flash.
    PlasmaBlast,
    /// HD's Plasma detonation, at the blast.
    PlasmaLightningExpand,
    /// HD's Plasma detonation, 1.3 s later.
    PlasmaLightningCollapse,
    /// HD's Plasma wind-up, started with the head and riding the bolt.
    PlasmaCharging,
    /// HD's Plasma release, riding the firing craft's `Ship Muzzle` node.
    PlasmaLaunch,
    /// A Shuriken in flight.
    ShurikenFlare,
    /// A Shuriken's trail, riding beside its head.
    ShurikenTrail,
    /// A Shuriken glancing off a wall.
    ShurikenBounce,
    /// A Shuriken running out.
    ShurikenExpire,
    /// A Rocket detonating on the track.
    TrackBlast,
    /// A Rocket detonating on a craft.
    CraftBlast,
    /// A Missile detonating.
    MissileExplo,
    /// A Missile glancing off a wall.
    MissileBounce,
    /// A Mine detonating.
    MineExplo,
    /// A Bomb's smoke ring.
    BombSmokering,
    /// A laid Bomb's glow, riding it for as long as it lies (Pure, 2048).
    BombGlow,
    /// What replaces [`Self::BombGlow`] once the Bomb has lain for
    /// [`BombEffects::fast_glow_after`] seconds (2048).
    BombGlowFast,
    /// A laid Mine's glow, riding it for as long as it lies (2048).
    MineGlow,
    /// The fast glow that replaces [`Self::MineGlow`] while less than
    /// [`MineGlow::fast_under`] seconds of its life are left (2048).
    MineGlowFast,
    /// A Disruptor bolt in flight (Pure).
    DisruptorHead,
    /// A Disruptor bolt ending (Pure).
    DisruptorExplo,
    /// A Disruptor leaving the firing craft's `Ship Muzzle` node (Pure).
    DisruptorLaunch,
    /// A Bomb detonation's rays, once: HD's 0.5 s in (`0x001503d8`), 2048's with the smoke
    /// ring ([`Effects::bomb_effects`]).
    BombRays,
    /// A Cannon bolt's impact.
    CannonSparks,
    /// Detonator's mine going off after it was darkened (every mine a craft touches).
    DetonatorMineExploDead,
    /// Detonator's mine going off while still live (laid this stage).
    DetonatorMineExplo,
    /// Detonator's bomb detonating.
    DetonatorBombExplo,
    /// Detonator's pulse cannon round dying on a wall.
    DetonatorCannonSparks,
    /// Detonator's EMP wave, riding its front.
    DetonatorEmp,
    /// A craft's engine flare.
    EngineFlare,
    /// A craft flying through an engine trail (HD).
    TrailHitship,
    /// The same, on a Fury-skinned trail.
    TrailHitshipRed,
    /// The Quake wave.
    Quake,
    /// A Repulser's blast.
    RepulserBlast,
    /// A Repulser's waves.
    Repulser,
    /// A LeachBeam's energy ball.
    LeachbeamEnergy,
    /// A LeachBeam charging.
    LeachbeamCharging,
    /// HD's LeachBeam drain-trip burst.
    LeachbeamAbsorb,
    /// Each ball of a LeachBeam, held, flying, at the strip's two ends and on a drain trip, where
    /// the title raises an effect for it and no model (2048).
    LeachbeamBall,
    /// A LeachBeam leaving the firing craft's muzzle (2048, Omega).
    LeachbeamLaunch,
    /// A LeachBeam's ball landing: on the target, then back on the firing craft (2048, Omega).
    LeachbeamHitTarget,
    /// A LeachBeam letting go, on its strip where the drain ball was (2048, Omega).
    LeachbeamBreak,
    /// A weapon's own hit spark on the craft it strikes, thrown from the
    /// weapon's side rather than the craft's.
    WeaponSpark,
    /// A craft absorbs a pickup.
    ShieldAbsorb,
    /// A landed LeachBeam drain, thrown from the struck hull's locators.
    LeachHitSpark,
    /// The blast at each wreck node as a craft goes out of the race.
    WreckNode,
    /// The sparks beside it.
    WreckSparks,
    /// The big blast after it.
    WreckExplosion,
    /// 2048's big blast of a craft that flies its own hull in a Zone race, in place of
    /// [`Self::WreckExplosion`].
    ZoneWreckExplosion,
    /// Pure's big blast: one at each wreck node when the wreck's state times out.
    WreckBigNode,
    /// Pure's debris cloud at the wreck's matrix beside it.
    WreckDebris,
    /// Pure's smoke beside that.
    WreckSmoke,
    /// HD's death plume, thrown at the flare anchor as a craft goes out of the race.
    WreckPlume,
    /// The fire on the last two pieces a destroyed craft throws, riding each piece
    /// (`DebrisManager_SpawnShipDebris`, `Debris_Launch`).
    DebrisFire,
    /// HD's damage smoke while a struck craft's shield is above its first
    /// threshold.
    DamageMild,
    /// The same between the two thresholds.
    DamageModerate,
    /// The same below the second one; played together with
    /// [`Self::DamageModerate`].
    DamageCritical,
    /// A craft over a magstrip (2048), outside a Zone.
    MagstripSparks,
    /// The same inside a Zone.
    MagstripZone,
    /// The shell casing (and its smoke) a Cannon round throws out as it leaves, in 2048's own
    /// events.
    CannonCasing,
    /// The same for the gifted magazine's rounds.
    CannonSuperCasing,
    /// A moving craft over water: riding the ground under it while it is there (2048's own events
    /// and Omega's).
    WaterTail,
}

impl Trigger {
    /// Whether only Detonator's own events fire it.
    #[must_use]
    pub const fn is_detonator_only(self) -> bool {
        matches!(
            self,
            Self::DetonatorMineExploDead
                | Self::DetonatorMineExplo
                | Self::DetonatorBombExplo
                | Self::DetonatorCannonSparks
                | Self::DetonatorEmp
        )
    }

    /// Whether only a pickup weapon fires it, of the weapons nothing in Detonator stands on:
    /// the mode hands out no pickup. The Repulsor's are absent, as a Detonator EMP with no
    /// effect of its own plays them.
    #[must_use]
    pub const fn is_pickup_only(self) -> bool {
        matches!(
            self,
            Self::PlasmaFlare
                | Self::PlasmaBlast
                | Self::PlasmaLightningExpand
                | Self::PlasmaLightningCollapse
                | Self::PlasmaCharging
                | Self::PlasmaLaunch
                | Self::ShurikenFlare
                | Self::ShurikenTrail
                | Self::ShurikenBounce
                | Self::ShurikenExpire
                | Self::DisruptorHead
                | Self::DisruptorExplo
                | Self::DisruptorLaunch
                | Self::Quake
                | Self::LeachbeamEnergy
                | Self::LeachbeamCharging
                | Self::LeachbeamAbsorb
                | Self::LeachbeamBall
                | Self::LeachbeamLaunch
                | Self::LeachbeamHitTarget
                | Self::LeachbeamBreak
                | Self::LeachHitSpark
        )
    }
}

impl Trigger {
    /// Every trigger, in load order.
    pub const ALL: [Self; 68] = [
        Self::CollisionSpark,
        Self::CollisionSparkNoDamage,
        Self::HitSpark,
        Self::RocketFlare,
        Self::MissileFlare,
        Self::PlasmaFlare,
        Self::PlasmaBlast,
        Self::PlasmaLightningExpand,
        Self::PlasmaLightningCollapse,
        Self::PlasmaCharging,
        Self::PlasmaLaunch,
        Self::ShurikenFlare,
        Self::ShurikenTrail,
        Self::ShurikenBounce,
        Self::ShurikenExpire,
        Self::TrackBlast,
        Self::CraftBlast,
        Self::MissileExplo,
        Self::MissileBounce,
        Self::MineExplo,
        Self::BombSmokering,
        Self::BombGlow,
        Self::BombGlowFast,
        Self::MineGlow,
        Self::MineGlowFast,
        Self::DisruptorHead,
        Self::DisruptorExplo,
        Self::DisruptorLaunch,
        Self::BombRays,
        Self::CannonSparks,
        Self::DetonatorMineExploDead,
        Self::DetonatorMineExplo,
        Self::DetonatorBombExplo,
        Self::DetonatorCannonSparks,
        Self::DetonatorEmp,
        Self::EngineFlare,
        Self::TrailHitship,
        Self::TrailHitshipRed,
        Self::Quake,
        Self::RepulserBlast,
        Self::Repulser,
        Self::LeachbeamEnergy,
        Self::LeachbeamCharging,
        Self::LeachbeamAbsorb,
        Self::LeachbeamBall,
        Self::LeachbeamLaunch,
        Self::LeachbeamHitTarget,
        Self::LeachbeamBreak,
        Self::WeaponSpark,
        Self::ShieldAbsorb,
        Self::LeachHitSpark,
        Self::WreckNode,
        Self::WreckSparks,
        Self::WreckExplosion,
        Self::ZoneWreckExplosion,
        Self::WreckBigNode,
        Self::WreckDebris,
        Self::WreckSmoke,
        Self::WreckPlume,
        Self::DebrisFire,
        Self::DamageMild,
        Self::DamageModerate,
        Self::DamageCritical,
        Self::MagstripSparks,
        Self::MagstripZone,
        Self::CannonCasing,
        Self::CannonSuperCasing,
        Self::WaterTail,
    ];

    /// How many there are: the length of a table indexed by trigger.
    pub const COUNT: usize = Self::ALL.len();

    /// This trigger's position in [`Self::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// How a title staggers a burst over a hull's locators.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Burst {
    /// Node `i` of at most `cap`, `i * stagger` seconds late.
    Sequential {
        /// The loop bound.
        cap: usize,
        /// Seconds between one node and the next.
        stagger: f32,
    },
    /// Six nodes in three mirrored pairs, `stagger` seconds apart - slots 0 and
    /// 5 first, then 1 and 4, then 2 and 3.
    MirroredPairs {
        /// Seconds between one pair and the next.
        stagger: f32,
    },
}

impl Burst {
    /// Wipeout HD's absorb burst (`FUN_000d9398`): the six `absorb` locators in three mirrored
    /// pairs 0.2 s apart (`docs/ghidra/functions/ps3-hdfury-eu/absorb-feedback.md`). 2048 and
    /// Omega take it by inheritance.
    pub const HD: Self = Self::MirroredPairs { stagger: 0.2 };

    /// `(locator index, delay in seconds)` for a hull that carries `nodes`
    /// locators of this title's class, in the order the original spawns them.
    ///
    /// Empty when the hull carries none - and, for the mirrored shape, when it
    /// carries fewer than six, since the original tests the outer pair's two
    /// slots before it spawns anything. It never falls back to the craft's
    /// centre.
    #[must_use]
    pub fn schedule(self, nodes: usize) -> Vec<(usize, f32)> {
        match self {
            Self::Sequential { cap, stagger } => (0..nodes.min(cap))
                .map(|i| (i, i as f32 * stagger))
                .collect(),
            Self::MirroredPairs { stagger } if nodes >= 6 => {
                let late = stagger + stagger;
                vec![
                    (0, 0.0),
                    (5, 0.0),
                    (1, stagger),
                    (4, stagger),
                    (2, late),
                    (3, late),
                ]
            }
            Self::MirroredPairs { .. } => Vec::new(),
        }
    }
}

/// What a title does on one [`Trigger`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectSpec {
    /// The `Data\Psys\<name>.POB` effect it throws, the disc's own. A name
    /// only: the generic particle library resolves it, so no render-side crate
    /// reaches a title package.
    pub effect: &'static str,
    /// How the effect is staggered over the hull's locators, for a trigger
    /// that has one.
    pub burst: Option<Burst>,
    /// Where this entry came from.
    pub origin: Origin,
    /// The platforms whose archives author this effect. [`Platforms::Any`]
    /// unless an entry says otherwise; the loader asks only for what the
    /// platform it is reading can hold, so an absence known to be by design
    /// is not reported as a missing file.
    pub on: Platforms,
}

impl EffectSpec {
    /// An entry with no burst.
    #[must_use]
    pub const fn new(effect: &'static str, origin: Origin) -> Self {
        Self {
            effect,
            burst: None,
            origin,
            on: Platforms::Any,
        }
    }

    /// This entry limited to the platforms that author the effect.
    #[must_use]
    pub const fn with_platforms(self, on: Platforms) -> Self {
        Self { on, ..self }
    }

    /// This entry staggered over the hull's locators by `burst`.
    #[must_use]
    pub const fn with_burst(self, burst: Burst) -> Self {
        Self {
            burst: Some(burst),
            ..self
        }
    }
}

/// Every trigger's answer for one title. `None` means the title draws nothing
/// there: it either does not do it or it is unread, which is visible here and
/// not Pulse's value by the fall through of an `else`.
///
/// How a title's particle update reads an emitter's colour-mode word (`+0xbc`) when it walks the
/// 256-entry colour table over a particle's life.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColourWalk {
    /// Pulse, Pure, 2048 and Omega: forward, `table[age]`, unless the word is 2 (a random entry).
    Forward,
    /// HD: word 3 reads the table's red byte as a weight blending entry 0 toward the scene
    /// light; every other word walks forward.
    LightBlend,
}

/// A title's Quake on a circuit that asks for its VR presentation set
/// (`TrackStartup.xml`'s `<VrFx>`): the effect that replaces [`Trigger::Quake`]'s and the look
/// it is placed with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuakeVr {
    /// The effect the wave plays in place of the title's own.
    pub effect: EffectSpec,
    /// How the wave is placed and washes the screen with it.
    pub look: QuakeLook,
}

/// A title builds its own from [`Self::engine`] or [`Self::NONE`] with
/// [`Self::with`], which stands in for the struct-update syntax ADR-0058 item 4
/// names: an array cannot be updated field by field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Effects {
    table: [Option<EffectSpec>; Trigger::COUNT],
    /// Effects a circuit's own data may name - placed scenery and weather -
    /// loaded for every race so the track's name can find them. A name the
    /// track data supplies cannot be a [`Trigger`], so these stay looked up by
    /// name.
    pub scenery: &'static [&'static str],
    /// Effects whose own sprites are read from the title's separate texture
    /// entries, where the sprite source is not the `.pob` itself: HD's
    /// `/data/psys/tex/<stem>.gtf`, named by each emitter's authored path.
    /// A listed effect's sprites are flipbooks, walked under [`Self::flipbooks`]. An
    /// effect not listed keeps the procedural profile for every emitter, so wiring one is
    /// a decision made per effect against a matched capture, never by extension to the
    /// rest of the title's `.pob` files.
    pub sprites: &'static [&'static str],
    /// Effects whose line, rectangle, box and ring emitters place a particle
    /// by the emitter extent law on a source that is not Pulse on the PSP,
    /// where every effect does. A listed effect is spawned as the law says, and
    /// the effect's own driver feeds it the extent co-factor; an effect not
    /// listed keeps every emitter at its anchor. Wiring one is a decision made per
    /// effect against a matched capture of the original, never by extension to
    /// the rest of the title's `.pob` files - see `oag_fx::psys::spawn`.
    pub extents: &'static [&'static str],
    /// Effects whose emitters' own class-6 particles are drawn as HD's view-space bar
    /// (`oag_fx::psys::streak::StreakDraw::FarBar`) on a source that is not Pulse on the PSP:
    /// the draw HD's `PartRender` job and Omega's CPU twin build for render mode 5, read on
    /// `WO_TRAIL_HITSHIP` alone (`docs/ghidra/functions/ps3-hdfury-eu/engine-trail.md`, "The
    /// class-6 draw law"). An effect not listed keeps the procedural profile for every
    /// streak; wiring one is a decision made per effect, never by extension to the title.
    pub far_bars: &'static [&'static str],
    /// Effects whose emitters' own class-6 particles are drawn as the PSP engine's pool bar
    /// (`oag_fx::psys::streak::StreakDraw::Bar`: both ends on the mean of their two view depths)
    /// on a source that is not Pulse on the PSP: Pure's `FUN_088746c8` is
    /// `ParticleSystem_DrawPoolBars`'s strip law
    /// (`docs/ghidra/functions/psp-pure-usa/particle-bars.md`). An effect not listed keeps the
    /// procedural profile for every streak; wiring one is a decision made per effect against a
    /// matched capture, never by extension to the title. An effect in both this list and
    /// [`Self::far_bars`] draws the far bar.
    pub pool_bars: &'static [&'static str],
    /// Effects whose emitters' own class-7 particles are drawn as the capped bar
    /// (`oag_fx::psys::streak::StreakDraw::Capped`: a head cap, a body and a tail cap, the
    /// sprite's rows `0` to `0.5`, `0.5`, `0.5` to `1`) on a source that is not Pulse on the PSP.
    /// An effect not listed keeps the procedural profile for every class-7 streak; wiring one is a
    /// decision made per effect against a matched capture, never by extension to the title.
    pub capped_bars: &'static [&'static str],
    /// Effects spawned through a matrix whose rows are not of unit length, and that length, which
    /// scales the root's spawn offsets and speeds (`oag_fx::psys::System::set_frame_scale`).
    pub spawn_frames: &'static [(&'static str, f32)],
    /// Effects whose sprite templates (`oag_fx::psys::Effect::add_templates`) play on a source
    /// that is not Pulse on the PSP. An effect not listed keeps its templates muted; wiring one is a
    /// decision made per effect against a matched capture, never by extension to the title.
    pub templates: &'static [&'static str],
    /// Effects the original ends with every live particle when their owner lets go of them, where
    /// Pulse frees only the templates (`oag_fx::psys::Stage::release`).
    pub ends_whole: &'static [&'static str],
    /// Effects whose emitters' noise force (modifier type `0x11`, `oag_fx::psys::Effect::with_turbulence`)
    /// is applied. Read on Pulse's PSP executable and HD's alike; an effect not listed keeps its
    /// particles off it, and wiring one is a decision made per effect against a matched capture.
    pub turbulence: &'static [&'static str],
    /// How this title's executable reads a `.pob` emitter's colour-mode word (`+0xbc`) over a
    /// particle's life, for every effect it plays (`docs/formats/pob.md`, "The colour table is
    /// RGB-only").
    pub colour_walk: ColourWalk,
    /// The particle program, `None` where ours' `texel * colour` is what the title draws or its
    /// program is unread.
    pub particle_program: Option<crate::particle_program::ParticleProgram>,
    /// How the Quake wave is placed and washes the screen: its frame is read
    /// only for a title whose [`Self::extents`] list `WO_QUAKE`.
    pub quake_look: QuakeLook,
    /// The Quake a circuit with `<VrFx>` plays instead of [`Trigger::Quake`]'s; `None` on a title
    /// with no such set. Its effect is loaded with the title's others (`Self::names_on`).
    pub quake_vr: Option<QuakeVr>,
    /// Whether the original fires [`Trigger::TrailHitship`] by itself. `false` on a title that
    /// authors the burst but whose executable never spawns it (2048 and Omega: their CPU ports of
    /// HD's `Trails` SPU job never set the hit bit,
    /// `docs/ghidra/functions/ps4-omega-eu/trail-hits.md`), and whose own burst the race
    /// loader therefore keeps off. See [`Self::trail_hits_never_fired`].
    pub trail_hits_native: bool,
    /// The near-camera law this title's billboard builder runs, `None` on a title whose builder
    /// is unread: its particles draw as authored. The size cap that goes with it is each `.pob`
    /// emitter's own (`+0xc80`). See `docs/ghidra/functions/ps3-hdfury-eu/particle-render.md`.
    pub near_law: Option<NearLaw>,
    /// Whether a Rocket's craft blast ([`Trigger::CraftBlast`]) is handed the struck craft's
    /// velocity as it spawns, so every particle it emits carries that velocity times its own
    /// emitter's `+0x4d0`. The blast is not parented: its emitters stay where it was spawned.
    /// `None` on a title whose spawn hands it none (Pulse on the PSP, whose
    /// `Rocket_SpawnCraftExplosion_q` writes no velocity) or is unread. See
    /// `docs/ghidra/functions/ps3-hdfury-eu/rocket-craft-blast.md`.
    pub craft_blast_carry: Option<Origin>,
    /// Where it was read that a Plasma's head plays at its own size through a matrix of unit
    /// rows, and that the matrix is handed to its spawn by pointer, so its local-space emitters
    /// ride the bolt: HD (`docs/ghidra/functions/ps3-hdfury-eu/plasma.md`, "The head plays at
    /// its own size and rides the bolt"), 2048 and Omega (`docs/formats/pob.md`, "The Plasma's
    /// charging and launch on 2048 and Omega"). `None` scales it by the charge, Pulse's law.
    pub plasma_head_unscaled: Option<Origin>,
    /// Where it was read that a Plasma's release effect stays where it was spawned (the muzzle
    /// node's matrix is copied) and carries the firing craft's velocity, in place of riding the
    /// node (`docs/formats/pob.md`, "The Plasma's charging and launch on 2048 and Omega").
    /// `None` rides the node.
    pub plasma_launch_carried: Option<Origin>,
    /// Whether the craft's own blast as it is destroyed ([`Trigger::WreckExplosion`]) is handed
    /// the wreck's velocity, and how many times over. `None` on a title whose spawn hands it none
    /// (Pulse copies the matrix with no velocity write) or is unread. See
    /// `docs/formats/pob.md`, "The blast carries the wreck's velocity".
    pub wreck_blast_carry: Option<WreckBlastCarry>,
    /// How a Bomb's effects play on 2048's own events: the ring's drop, the rays on the ring's
    /// tick, and the glow's swap. `None` plays the ring at the blast in the world's frame, and
    /// leaves the rays to the title's own blast object.
    pub bomb_effects: Option<BombEffects>,
    /// When a laid Mine's glow gives way to its fast one. `None` on a title whose Mine wears
    /// neither.
    pub mine_glow: Option<MineGlow>,
    /// The shockwave rings this title's events raise, `None` on a title that draws none of this
    /// kind (HD's and Pulse's are models).
    pub shockwaves: Option<&'static crate::shockwave::Shockwaves>,
    /// The rings this title's events raise that bend the picture and draw no colour.
    pub ripples: Option<&'static crate::shockwave::Ripples>,
    /// Whether the original's particle update walks its flipbooks: Pulse's frame advance,
    /// plus the emitter record's own spawn range and hold frame
    /// (`docs/ghidra/functions/ps3-hdfury-eu/particle-render.md` and
    /// `docs/ghidra/functions/vita-2048-eu-v104/particle-flipbooks.md`). `None`
    /// on a title whose update is unread: every particle keeps its spawn frame, drawn from the
    /// whole grid.
    pub flipbooks: Option<Origin>,
    /// Whether the original's particle init scales a particle by the record's own multiplier,
    /// ramped over the emitter's run (`oag_pob::flags::SIZE_RAMP_OVER_RUN`;
    /// `docs/ghidra/functions/ps3-hdfury-eu/particle-render.md`, "The per-particle size
    /// multiplier"). `None` on a title whose init is unread: the size channel alone.
    pub size_ramps: Option<Origin>,
    /// Whether the original's particle update steps a keyframed size block at most one baked
    /// segment per update rather than reading the keys at the particle's age
    /// (`docs/ghidra/functions/ps3-hdfury-eu/particle-channels.md`). `None`: update unread.
    pub stepped_size: Option<Origin>,
    /// Whether particles are emitted, moved and drawn once per 30 Hz frame, so one has moved, with
    /// no streak yet, when first drawn (`docs/ghidra/functions/vita-2048-eu-v104/particle-bars.md`).
    pub half_rate_particles: Option<Origin>,
    /// Whether the original turns and stretches an emitter's camera-facing particle: a rectangle
    /// of half-width `aspect * size` and half-height `size`, turned by the particle's own roll
    /// (`docs/ghidra/functions/vita-2048-eu-v104/particle-near-law.md`, "The roll and the
    /// aspect"). `None` draws an upright square. Pulse on the PSP has its own law.
    pub rolled_quads: Option<Origin>,
    /// The original's particle pool, shared by every effect it plays. `None` where no pool is
    /// read: each instance holds `oag_fx::psys::MAX_PARTICLES` of its own.
    pub particle_pool: Option<ParticlePool>,
    /// Whether a live Detonator mine's blast ([`Trigger::DetonatorMineExplo`]) is drawn in one
    /// colour from the stage's `Detonator Mine Colour`: `DetonatorMine_Explode` overwrites the
    /// spawned tree's every colour table with one entry
    /// (`docs/ghidra/functions/ps3-hdfury-eu/detonator-mine.md`, "The blast's colour").
    pub mine_blast_recolour: Option<Origin>,
}

/// The velocity a destroyed craft's blast is handed as it spawns: each particle it emits adds
/// this many times the wreck's velocity times its own emitter's `+0x4d0`. The blast is not
/// parented, so its emitters stay where it was spawned.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WreckBlastCarry {
    /// Times the wreck's own velocity.
    pub factor: f32,
    /// Where this came from.
    pub origin: Origin,
}

/// A Bomb's effects while it lies and as it detonates
/// (`docs/ghidra/functions/vita-2048-eu-v104/bomb-and-hit-effects.md`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BombEffects {
    /// How far under the blast the smoke ring starts, along the road's normal.
    pub ring_drop: f32,
    /// Seconds lain before [`Trigger::BombGlowFast`] replaces [`Trigger::BombGlow`].
    pub fast_glow_after: f32,
    /// The length of the rows of the bomb's matrix, which the glow's particles are placed through.
    pub glow_frame: f32,
    /// Where this came from.
    pub origin: Origin,
}

/// A laid Mine's glow
/// (`docs/ghidra/functions/vita-2048-eu-v104/bomb-and-hit-effects.md`, "The Mine").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MineGlow {
    /// Seconds of life left under which [`Trigger::MineGlowFast`] replaces [`Trigger::MineGlow`].
    pub fast_under: f32,
    /// Where this came from.
    pub origin: Origin,
}

/// One free list of particles every effect draws from: a new particle takes a slot or is not
/// emitted, and nothing live is ever replaced
/// (`docs/ghidra/functions/ps3-hdfury-eu/particle-pool.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParticlePool {
    /// Particles alive at once, over every effect.
    pub particles: usize,
    /// Where this came from.
    pub origin: Origin,
}

/// A billboard nearer than `cull_depth` world units along the view draws nothing, and one
/// nearer than `fade_depth` is faded by `(depth - cull_depth) / (fade_depth - cull_depth)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearLaw {
    /// Nearer than this, no quad.
    pub cull_depth: f32,
    /// Nearer than this, faded.
    pub fade_depth: f32,
    /// The half size of a sprite template's quad is at most `depth` times this, and where the
    /// factor came from; `None` draws templates uncapped. Not read when
    /// [`Self::authored_template_caps`] is set.
    pub template_cap: Option<(f32, Origin)>,
    /// Set for a title whose templates are each capped by their own record's factor, and where
    /// that reading came from.
    pub authored_template_caps: Option<Origin>,
    /// Where this came from.
    pub origin: Origin,
}

impl NearLaw {
    /// The depths HD's, 2048's and Omega's builders carry, tagged `origin`.
    #[must_use]
    pub const fn one_to_four(origin: Origin) -> Self {
        Self {
            cull_depth: 1.0,
            fade_depth: 4.0,
            template_cap: None,
            authored_template_caps: None,
            origin,
        }
    }

    /// The same law with sprite templates capped at `cap` times their depth, tagged `origin`.
    #[must_use]
    pub const fn with_template_cap(mut self, cap: f32, origin: Origin) -> Self {
        self.template_cap = Some((cap, origin));
        self
    }

    /// The same law with each sprite template capped by its own record's factor, tagged `origin`.
    #[must_use]
    pub const fn with_authored_template_caps(mut self, origin: Origin) -> Self {
        self.authored_template_caps = Some(origin);
        self
    }
}

/// Where a title's Quake wave takes the `+Y` of the frame its `WO_QUAKE` is
/// spawned in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuakeUp {
    /// The track's own up at the wave's midpoint: the negated interpolated
    /// `down` of the record `AiTrack_LocatePosition` fills. Pulse's
    /// `Quake_Update` (`0x0891d268`).
    Track,
    /// World `+Y`, a constant: Pure's `Quake_Update` (`0x08879d54`) loads
    /// `(0, 1, 0)` with `mtv` and calls no track lookup at all.
    World,
}

/// How a title's Quake wave is placed and what else it does on screen: the
/// frame its `WO_QUAKE` is spawned in (the same Gram-Schmidt of
/// `(across, up)` on every title read so far) and its screen wash.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuakeLook {
    /// Where the frame's `+Y` comes from.
    pub up: QuakeUp,
    /// Units the anchor is raised above the midpoint of the span's two edge
    /// points, along `up` made perpendicular to the wave's across. `0.0` puts
    /// it on the road.
    pub lift: f32,
    /// The wave washes the screen on its own, whatever the title does for its
    /// other detonations (Pure: kind 3 of its `ScreenFlash_Start`, numerically
    /// Pulse's kind 4). A title that already draws every flash does not need
    /// it; one that draws none keeps `false` until its own wave is read.
    pub flash: bool,
    /// Where this came from.
    pub origin: Origin,
}

impl QuakeLook {
    /// Pulse's: the track's up, the anchor on the road, no wash of its own.
    #[must_use]
    pub const fn track(origin: Origin) -> Self {
        Self {
            up: QuakeUp::Track,
            lift: 0.0,
            flash: false,
            origin,
        }
    }
}

impl Effects {
    /// A title that throws none of them: every trigger unread.
    pub const NONE: Self = Self {
        table: [None; Trigger::COUNT],
        scenery: &[],
        sprites: &[],
        extents: &[],
        far_bars: &[],
        pool_bars: &[],
        capped_bars: &[],
        spawn_frames: &[],
        templates: &[],
        ends_whole: &[],
        turbulence: &[],
        colour_walk: ColourWalk::Forward,
        particle_program: None,
        quake_look: QuakeLook::track(Origin::InheritedFrom("Wipeout Pulse")),
        quake_vr: None,
        trail_hits_native: false,
        near_law: None,
        craft_blast_carry: None,
        plasma_head_unscaled: None,
        plasma_launch_carried: None,
        wreck_blast_carry: None,
        bomb_effects: None,
        mine_glow: None,
        shockwaves: None,
        ripples: None,
        flipbooks: None,
        mine_blast_recolour: None,
        size_ramps: None,
        stepped_size: None,
        rolled_quads: None,
        half_rate_particles: None,
        particle_pool: None,
    };

    /// The entry for `trigger`.
    #[must_use]
    pub const fn on(&self, trigger: Trigger) -> Option<&EffectSpec> {
        self.table[trigger.index()].as_ref()
    }

    /// This table with `trigger` answered by `spec`.
    #[must_use]
    pub const fn with(mut self, trigger: Trigger, spec: EffectSpec) -> Self {
        self.table[trigger.index()] = Some(spec);
        self
    }

    /// This table with its billboards under the near-camera law `law` ([`Self::near_law`]).
    #[must_use]
    pub const fn with_near_law(mut self, law: NearLaw) -> Self {
        self.near_law = Some(law);
        self
    }

    /// This table with a trail-hit burst its original never fires ([`Self::trail_hits_native`]
    /// `false`). The trigger keeps its own effect, so the title
    /// plays its own file and can still lend it to a title that authors none.
    #[must_use]
    pub const fn trail_hits_never_fired(mut self) -> Self {
        self.trail_hits_native = false;
        self
    }

    /// Whether the title plays its own burst: the table names it and
    /// the original fires it ([`Self::trail_hits_native`]).
    #[must_use]
    pub const fn plays_trail_hits_natively(&self) -> bool {
        self.trail_hits_native && self.on(Trigger::TrailHitship).is_some()
    }

    /// [`Self::triggered_names_on`] for the triggers `fires` keeps: a name stays while any
    /// kept trigger uses it.
    #[must_use]
    pub fn triggered_names_where(
        &self,
        platform: Platform,
        fires: impl Fn(Trigger) -> bool,
    ) -> Vec<&'static str> {
        let mut names: Vec<&'static str> = Vec::new();
        let vr = self.quake_vr.as_ref().filter(|_| fires(Trigger::Quake));
        for spec in Trigger::ALL
            .iter()
            .filter(|&&t| fires(t))
            .filter_map(|&t| self.on(t))
            .chain(vr.map(|vr| &vr.effect))
        {
            if spec.on.applies(platform) && !names.contains(&spec.effect) {
                names.push(spec.effect);
            }
        }
        names
    }

    /// This table with `trigger` answering nothing.
    #[must_use]
    pub const fn without(mut self, trigger: Trigger) -> Self {
        self.table[trigger.index()] = None;
        self
    }

    /// Every effect name this table loads, each once, in [`Trigger::ALL`]
    /// order and then the [`Self::scenery`] names. Order is the loader
    /// report's, so it reads the same way twice.
    #[must_use]
    pub fn names(&self) -> Vec<&'static str> {
        self.names_where(|_| true)
    }

    /// [`Self::names`] without the entries `platform`'s archives do not
    /// author. [`Self::scenery`] names are kept: a circuit's own data decides
    /// those.
    #[must_use]
    pub fn names_on(&self, platform: Platform) -> Vec<&'static str> {
        self.names_where(|spec| spec.on.applies(platform))
    }

    /// [`Self::names_on`] without [`Self::scenery`]: what a race's craft throw.
    #[must_use]
    pub fn triggered_names_on(&self, platform: Platform) -> Vec<&'static str> {
        let mut names: Vec<&'static str> = Vec::new();
        for name in self.triggered(|spec| spec.on.applies(platform)) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    fn triggered(&self, keep: impl Fn(&EffectSpec) -> bool) -> impl Iterator<Item = &'static str> {
        Trigger::ALL
            .iter()
            .filter_map(|&t| self.on(t))
            .chain(self.quake_vr.as_ref().map(|vr| &vr.effect))
            .filter(move |spec| keep(spec))
            .map(|spec| spec.effect)
    }

    fn names_where(&self, keep: impl Fn(&EffectSpec) -> bool) -> Vec<&'static str> {
        let mut names: Vec<&'static str> = Vec::new();
        for name in self.triggered(keep).chain(self.scenery.iter().copied()) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    /// The effects every weapon, craft and circuit of the engine plays, as
    /// Pulse's executable names them, each tagged `origin`.
    ///
    /// Pulse passes [`Origin::Measured`]; another title takes the same names
    /// by inheritance (`Origin::InheritedFrom("Wipeout Pulse")`) because a
    /// name that is on its disc is what its race has always played. An
    /// effect absent from a disc is reported and skipped by the loader, which
    /// is how a name this title does not author costs one report line and
    /// nothing else. The four triggers that vary by title - the weapon-hit
    /// sparks, the weapon spark, the absorb burst and the wreck - are *not*
    /// here: each title answers them itself.
    #[must_use]
    pub const fn engine(origin: Origin) -> Self {
        use Trigger as T;
        use engine_effects as n;
        let mut e = Self::NONE;
        e.quake_look = QuakeLook::track(origin);
        e.trail_hits_native = true;
        e.far_bars = &[n::TRAIL_HITSHIP_EFFECT, n::TRAIL_HITSHIP_RED_EFFECT];
        e.scenery = &[
            n::BLUE_WELDER_EFFECT,
            n::MODESTO_STEAM_EFFECT,
            n::RAIN_EFFECT,
            n::RAIN_LENS_EFFECT,
            n::SNOW_EFFECT,
        ];
        e.with(
            T::CollisionSpark,
            EffectSpec::new(n::COLLISION_SPARK_EFFECT, origin),
        )
        .with(
            T::CollisionSparkNoDamage,
            EffectSpec::new(n::NO_DAMAGE_COLLISION_SPARK_EFFECT, origin),
        )
        .with(
            T::RocketFlare,
            EffectSpec::new(n::ROCKET_FLARE_EFFECT, origin),
        )
        .with(
            T::MissileFlare,
            EffectSpec::new(n::MISSILE_FLARE_EFFECT, origin),
        )
        .with(
            T::PlasmaFlare,
            EffectSpec::new(n::PLASMA_FLARE_EFFECT, origin),
        )
        .with(
            T::PlasmaBlast,
            EffectSpec::new(n::PLASMA_BLAST_EFFECT, origin),
        )
        .with(
            T::PlasmaLightningExpand,
            EffectSpec::new(n::PLASMA_LIGHTNING_EXPAND_EFFECT, origin),
        )
        .with(
            T::PlasmaLightningCollapse,
            EffectSpec::new(n::PLASMA_LIGHTNING_COLLAPSE_EFFECT, origin),
        )
        .with(
            T::ShurikenFlare,
            EffectSpec::new(n::SHURIKEN_FLARE_EFFECT, origin),
        )
        .with(
            T::ShurikenTrail,
            EffectSpec::new(n::SHURIKEN_TRAIL_EFFECT, origin),
        )
        .with(
            T::ShurikenBounce,
            EffectSpec::new(n::SHURIKEN_BOUNCE_EFFECT, origin),
        )
        .with(
            T::ShurikenExpire,
            EffectSpec::new(n::SHURIKEN_EXPIRE_EFFECT, origin),
        )
        .with(
            T::TrackBlast,
            EffectSpec::new(n::TRACK_BLAST_EFFECT, origin),
        )
        .with(
            T::CraftBlast,
            EffectSpec::new(n::CRAFT_BLAST_EFFECT, origin),
        )
        .with(
            T::MissileExplo,
            EffectSpec::new(n::MISSILE_EXPLO_EFFECT, origin),
        )
        .with(
            T::MissileBounce,
            EffectSpec::new(n::MISSILE_BOUNCE_EFFECT, origin),
        )
        .with(T::MineExplo, EffectSpec::new(n::MINE_EXPLO_EFFECT, origin))
        .with(
            T::BombSmokering,
            EffectSpec::new(n::BOMB_SMOKERING_EFFECT, origin),
        )
        .with(
            T::CannonSparks,
            EffectSpec::new(n::CANNON_SPARKS_EFFECT, origin),
        )
        .with(
            T::EngineFlare,
            EffectSpec::new(n::ENGINE_FLARE_EFFECT, origin),
        )
        .with(
            T::TrailHitship,
            EffectSpec::new(n::TRAIL_HITSHIP_EFFECT, origin),
        )
        .with(
            T::TrailHitshipRed,
            EffectSpec::new(n::TRAIL_HITSHIP_RED_EFFECT, origin),
        )
        .with(T::Quake, EffectSpec::new(n::QUAKE_EFFECT, origin))
        .with(
            T::RepulserBlast,
            EffectSpec::new(n::REPULSER_BLAST_EFFECT, origin),
        )
        .with(T::Repulser, EffectSpec::new(n::REPULSER_EFFECT, origin))
        .with(
            T::LeachbeamEnergy,
            EffectSpec::new(n::LEACHBEAM_ENERGY_EFFECT, origin),
        )
        .with(
            T::LeachbeamCharging,
            EffectSpec::new(n::LEACHBEAM_CHARGING_EFFECT, origin),
        )
        .with(
            T::LeachbeamAbsorb,
            EffectSpec::new(n::LEACHBEAM_ABSORB_EFFECT, origin),
        )
        .with(
            T::MagstripSparks,
            EffectSpec::new(n::MAGSTRIP_SPARKS_EFFECT, origin),
        )
        .with(
            T::MagstripZone,
            EffectSpec::new(n::MAGSTRIP_ZONE_EFFECT, origin),
        )
    }
}

/// On which platforms a title does something, as its own archive's platform
/// reports them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platforms {
    /// Never: unread or not done.
    Never,
    /// Whichever platform the disc is.
    Any,
    /// Only these.
    Only(&'static [Platform]),
}

/// One yes-or-no behaviour of a title, where it applies, and where that came
/// from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rule {
    /// The platforms it applies on.
    pub on: Platforms,
    /// Where this entry came from.
    pub origin: Origin,
}

impl Rule {
    /// Not done by this title, because nothing of it has been read there. The
    /// absence is chosen, and says so.
    pub const UNREAD: Self = Self {
        on: Platforms::Never,
        origin: Origin::Chosen,
    };

    /// Whether the rule applies whichever platform the disc is - for a behaviour
    /// no measured title restricts to one.
    #[must_use]
    pub fn applies_everywhere(&self) -> bool {
        self.on == Platforms::Any
    }

    /// Whether the rule applies to a disc of `platform`.
    #[must_use]
    pub fn applies(&self, platform: Platform) -> bool {
        self.on.applies(platform)
    }
}

impl Platforms {
    /// Whether a disc of `platform` is one of them.
    #[must_use]
    pub fn applies(self, platform: Platform) -> bool {
        match self {
            Self::Never => false,
            Self::Any => true,
            Self::Only(list) => list.contains(&platform),
        }
    }
}

/// The depth a selection screen's craft is drawn into, where the original's coarse range shows:
/// its viewport's `ZSCALE` and `ZCENTER`, the screen depth being `scale * z_ndc + centre` for an
/// OpenGL-style `z_ndc` in -1..1, compared as an integer. `2 * |scale|` steps span the whole
/// near-to-far range, so a craft lands in few of them and batches tie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuHullDepth {
    /// Where the coarse depth and the original's draw order are reproduced.
    pub rule: Rule,
    /// The viewport's `ZSCALE`.
    pub scale: i32,
    /// The viewport's `ZCENTER`.
    pub centre: i32,
}

impl MenuHullDepth {
    /// Drawn at the renderer's own depth precision.
    pub const UNREAD: Self = Self {
        rule: Rule::UNREAD,
        scale: 0,
        centre: 0,
    };
}

/// Which shield tint a craft's shell takes. The palettes themselves are the
/// renderer's; a title only names one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShieldPalette {
    /// Pulse's PSP shell tint.
    Pulse,
    /// Pulse's PS2 shell tint.
    Ps2Pulse,
    /// Wipeout HD's.
    Hd,
    /// Omega's and 2048's: HD's, with the target alpha taken from the cockpit
    /// sphere when it is larger.
    Omega,
}

/// Which [`ShieldPalette`] a title's craft takes, by the platform of the
/// archive the craft was loaded from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShieldPalettes {
    /// On a PS2 disc.
    pub ps2: ShieldPalette,
    /// On any other.
    pub elsewhere: ShieldPalette,
    /// Where this entry came from.
    pub origin: Origin,
}

impl ShieldPalettes {
    /// The palette for a craft loaded from a disc of `platform`.
    #[must_use]
    pub fn on(&self, platform: Platform) -> ShieldPalette {
        if platform == Platform::Ps2 {
            self.ps2
        } else {
            self.elsewhere
        }
    }
}

/// What a title draws or does in a race beyond its effect triggers: the flags
/// `oag-raceplay`'s loader used to derive from the title's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Looks {
    /// The weapon-absorb hull overlay.
    pub hull_overlay: Rule,
    /// The hull's specular shine.
    pub hull_shine: Rule,
    /// The same extra pass on the craft a selection screen draws, under the camera's own axes
    /// where a race's are fixed ones.
    pub menu_hull_shine: Rule,
    /// The depth that craft is drawn into: the original's coarse viewport range and draw order,
    /// which make its glints.
    pub menu_hull_depth: MenuHullDepth,
    /// The hull swapping to its `shipwreck.vex` on destruction. Keyed on the
    /// craft's archive.
    pub hull_wreck: Rule,
    /// The absorb shell around the craft (HD's).
    pub absorb_shell: Rule,
    /// A launched weapon's laid-down pose, Pulse's own.
    pub laid_pose: Rule,
    /// A launched charge laid down at its own scale rather than the frozen
    /// craft pose, for a title whose poses are not Pulse's [`Self::laid_pose`]:
    /// the Mine spun at `0.6` (same code as Pulse's, `0x0885bd0c`,
    /// `0x0885bf4c`), the Bomb at `0.4` and tumbling (`Bomb_Init`
    /// `0x088580d8`, `Bomb_UpdateSpin` `0x088583d8`, the scale literal at
    /// `0x08858018`).
    pub laid_pose_scaled: Rule,
    /// A laid Mine at its authored size, turning about the up it was laid with: HD's
    /// `Mine_PoseModels` (`docs/ghidra/functions/ps3-hdfury-eu/mine-halo.md`, "The law").
    pub laid_mine_spins_upright: Rule,
    /// A Mine or Bomb laid at the craft's rear anchor, a fixed distance
    /// behind the body (`oag_raceplay`'s `REAR_ANCHOR_BACK`), rather than at the body itself.
    pub laid_from_rear: Rule,
    /// A Mine laid while others are live lasts longer by a fixed step for each of them
    /// (`oag_raceplay`'s `MINE_LIFE_STEP`), so a volley does not expire at once.
    pub laid_mines_outlive_the_last: Rule,
    /// The draws measured live on the PSP only: the hull's GE lights, the
    /// bloom's glow mask, the quake, weather and track stats.
    /// Keyed on the race's own archive.
    pub measured_draws: Rule,
    /// The launch boost: the title's authored `<Handling><Global><StartBoost>` graded by when
    /// thrust first lands (`docs/physics/launch-boost.md`). Where it applies, its origin names
    /// whose law it is. A title with its own compiled-in boost (`CraftLaws::code_start_boost`)
    /// leaves it unread. See [`Self::start_boost_origin`].
    pub start_boost: Rule,
    /// A second platform's [`Self::start_boost`], for a title whose platforms differ in
    /// provenance (Pulse: PSP measured, PS2 carried over).
    pub start_boost_carried: Rule,
    /// The PSP's glow mask and the bloom over it: every `.vex` model the race draws
    /// stamps the framebuffer's alpha through the stencil, per batch, and the four-pass
    /// bloom reads it (`docs/rendering/glow-mask.md`). Keyed on the race's own archive.
    pub psp_glow_mask: Rule,
    /// The PSP bloom's composite lands before the HUD, so the HUD is not hazed. Pure's
    /// list draws it ahead of every HUD sprite; Pulse's queue key puts it after them, so
    /// Pulse leaves this unread. Only meaningful where [`Self::psp_glow_mask`] applies.
    pub bloom_under_hud: Rule,
    /// Pulse's particle laws, read off the PSP executable: the extent law that
    /// places a spawn over its emitter's shape, the streak strips, the sprite
    /// frame advance, the run law, templates and rotation (`psys::Effect`'s
    /// `without_extents` and `without_pulse_psp_draw` take them away). Keyed on
    /// the race's own archive.
    pub particle_laws: Rule,
    /// The PSP's particle near tests by draw class and the GE's drop of a triangle off its
    /// screen space (`oag_fx::psys::guard`). A title whose billboard builder has its own near
    /// law ([`Effects::near_law`]) leaves this unread. Keyed on the race's own archive.
    pub psp_particle_clip: Rule,
    /// The PS2's bloom glow-mask stamp rule. Keyed on the race's own archive.
    pub ps2_glow_mask: Rule,
    /// The PS2's engine trail: the ribbon's baked vertex colours go out as
    /// they are, at the GS's `128 = 1.0` scale, with no per-frame grey ramp
    /// over them and the widest layer not submitted. The PSP multiplies the
    /// colours by the ramp through the GE's ambient register (zero at rest,
    /// so nothing shows) and draws all three layers. Keyed on the race's own
    /// archive.
    pub ps2_trail: Rule,
    /// What a circuit's own `.vex` authors for the race to play: its placed
    /// `ParticleSystem` nodes and its `Camera` nodes (the destroy camera's
    /// stations). Keyed on the race's own archive.
    pub circuit_effects: Rule,
    /// A circuit's `TrackStartup` `<Weather>` element played: the rain or snow
    /// effect, the lens droplets and the screen mist
    /// (`docs/ghidra/functions/psp-pulse-usa/weather.md`). Separate from
    /// [`Self::circuit_effects`] because a title can author weather without
    /// having its placed nodes or camera stations read. Keyed on the race's own
    /// archive.
    pub circuit_weather: Rule,
    /// The Quake's road ripple: the circuit's `Quake` span table moving the
    /// road's vertices under the wave. Keyed on the race's own archive.
    pub road_ripple: Rule,
    /// The circuit's own `AmbientLight`/`DirectionalLight` nodes lighting a
    /// craft's hull, scaled per craft by the spline's light scale (so it
    /// darkens in a tunnel). Keyed on the race's own archive.
    pub hull_lights: Rule,
    /// The hull's extra pass drawn in the circuit's accumulated light colour
    /// rather than white: the sheen dims and tints where the craft's light
    /// scale is low. Needs `hull_shine` and `hull_lights`. Keyed on the race's
    /// own archive.
    pub hull_shine_lit: Rule,
    /// The sun's lens flare: ten additive quads along the line through the screen
    /// centre, drawn where a circuit authors a `lensflare` node
    /// (`docs/rendering/lens-flare.md`). Pure's. The rule is the law, the node is the
    /// trigger: HD, 2048 and Omega ship a rays texture and a flag instead, and Omega's
    /// archives also carry `lensflare_*` nodes, so a node alone must not switch it on.
    /// Keyed on the race's own archive.
    pub lens_flare: Rule,
    /// A circuit's own chrome-map pass: its `pass_mask & 0x2000` batches drawn a second
    /// time under `TEXMAPMODE` 2 with the circuit's second texture
    /// (`oag_render::shine::build_track`). Keyed on the race's own archive.
    pub track_shine: Rule,
    /// The circuit's chrome-map batches carrying the alpha-weight bit
    /// (`header_flags & 0x02`) weight the pass by their own texture's alpha, as the hull's
    /// extra pass does. Only where the weighted pass was measured on the circuit; a title
    /// whose circuit pass is drawn unweighted leaves this unread. Keyed on the race's own
    /// archive.
    pub track_shine_weighted: Rule,
    /// A circuit's caustic pass: the batches flagged `0x04` redrawn with the sixteen
    /// `Data\Tex\caustics` frames (`oag_mesh::mesh::caustic_pass`,
    /// `docs/ghidra/functions/psp-pulse-usa/caustic-pass.md`). The data decides where it draws;
    /// the player's `graphics.water` of `off` switches it off. Keyed on the race's own archive.
    pub track_caustic: Rule,
    /// The shield tint.
    pub shield_palette: ShieldPalettes,
    /// Our own HD/Fury-style shield, offered as the player's `graphics.own_shield` on a title
    /// whose original draws a different one: Pulse and Pure. Unread on the titles whose original
    /// draws the HD-style shield itself (HD, 2048, Omega), which drop the row.
    pub own_shield: Rule,
    /// The original's FAR rig lifts its eye by the world height of the craft's up axis, so a
    /// title is offered the player's `graphics.chase_camera` (`ORIGINAL`). HD, 2048 and Omega
    /// lift by a ramped sign that only turns over inverted with no hover contact, so they keep
    /// the one rig (`docs/ghidra/functions/psp-pulse-usa/camera.md`, "What each title does with
    /// the lift").
    pub sinking_chase_camera: Rule,
    /// The front end never waits at its language picker on a fresh run: the
    /// original leaves `Language Selection` within milliseconds, so this build
    /// defaults to English instead of stopping there. Not a race look, but the
    /// same yes-or-no-with-origin shape; kept here so a title carries one
    /// table of such rules.
    pub skips_language_picker: Rule,
    /// Every lit fragment program the title draws into its scene target ends
    /// on an instruction whose output scale is `/2`: the scene holds half the
    /// light the program's arithmetic states, so a surface reads half as
    /// bright against the unscaled sky. Wipeout HD's (read off its microcode's
    /// scale field, and confirmed against the live scene target).
    pub lit_output_halved: Rule,
    /// The raised shield shell draws with its own lit fragment program, and with the draw
    /// state read beside it: `ShieldColour * texture * (constant ambient + sun * sat(N.L))`
    /// off the circuit's light, fogged, on the program's `/2`; back faces culled by the
    /// material's state word; the scene's alpha (the bloom's glow mask) left alone; no
    /// shadow. Wipeout HD's
    /// (`docs/ghidra/functions/ps3-hdfury-eu/shield.md`, "The shell's draw state").
    pub shield_shell_lit: Rule,
    /// The circuit's material textures (albedo, normal, lightmap) are sampled
    /// trilinear with a LOD bias of [`MATERIAL_LOD_BIAS`] levels, so a distant
    /// floor reads sharper than the sampler's own selection gives. Wipeout HD's
    /// (the RSX filter word `0x02063e80` on every material unit).
    pub material_lod_bias: Rule,
    /// Every disc texture a race binds is sampled at the same bias, over the file's own mip
    /// chain: pads, weapon models, shields, adverts, effect programs, particles and trails as
    /// well as the circuit. Wipeout 2048's, whose one GXT loader asks it of everything it
    /// loads (`docs/ghidra/functions/vita-2048-eu-v104/gxt-loader.md`). The Zone track skins
    /// are sampled from one level (`crate::race::ZoneStageTextures::track_single_level`).
    pub every_texture_lod_bias: Rule,
    /// A circuit material's render-state word is honoured beyond its blend and
    /// alpha-test bits: a state with bit 7 draws unblended, among the cutouts,
    /// writing depth (the original's alpha-to-coverage path), and a blended
    /// state with bit 2 writes depth. Wipeout HD's, read off
    /// `Material_ApplyRenderState` and a live race frame.
    pub material_render_state: Rule,
    /// A `.vex` circuit's batch is drawn single-sided when its own `pass_mask`
    /// bit `0x20` is clear (`GU_CULL_FACE` on), so the back-to-back front and
    /// back copies of a trackside board never fight for one plane. Wipeout
    /// Pulse PSP's, read off `Mesh_SetBatchDrawState` and a matched Moa Therma
    /// frame (`docs/rendering/batch-cull.md`).
    pub batch_back_face_cull: Rule,
    /// [`Self::batch_back_face_cull`] on a disc that carries the same `.vex` batch
    /// state but was not measured: the platform's law is the measured one.
    pub batch_back_face_cull_carried: Rule,
    /// The race scene stores display-encoded values, so a blended draw adds or
    /// mixes encoded values rather than linear light. Wipeout HD's: every scene
    /// draw of three live race frames has `SET_SHADER_PACKER` 1 into an
    /// `A8R8G8B8` target, and an additive grill's lift is grey and independent
    /// of what is behind it (`docs/rendering/hd-track-tone.md`, "HD's blends
    /// combine encoded values").
    pub blends_encoded: Rule,
    /// The race scene decodes a gamma-authored texel with the piecewise sRGB curve (the
    /// texture unit's, for an sRGB-typed texture) while storing the value as computed.
    /// Omega's: 3,115 of the 3,234 circuit pictures of `data01` and `data02` are
    /// `ChannelType::Srgb` GNF (`docs/rendering/hd-track-tone.md`, "Omega's texels decode with
    /// the sRGB curve").
    pub texels_srgb: Rule,
    /// The race's final composite reads the scaled scene half a source texel
    /// off, `(0.5 / width, 0.5 / height)` of the scaled source (so it follows the
    /// dynamic width), bilinearly: each output pixel is the mean of four source
    /// texels in linear light. Wipeout HD's
    /// (`docs/ghidra/functions/ps3-hdfury-eu/menu-backdrop.md`, "A race's final
    /// composite is the same quad").
    pub final_composite_half_texel: Rule,
    /// The race draws a screen-space target ahead of the main view that a circuit's glass or
    /// sea reads: HD's behind-the-glass target (Vineta K's tunnel glass) and its planar sea
    /// reflection, and 2048's and Omega's refraction target. Offers the player's
    /// `graphics.reflection_resolution` row; a title without the target drops it.
    pub screen_space_target: Rule,
    /// The refraction target ([`Self::screen_space_target`]) takes the circuit's sky only
    /// while the eye is above the circuit's `Water.Water plane height`: at or below it the
    /// original's refraction job draws meshes over a black clear and no sky. Wipeout 2048's
    /// (`docs/ghidra/functions/vita-2048-eu-v104/refraction-pass.md`, "The job that draws
    /// it"). Where it does not apply the target always takes the sky.
    pub glass_sky_only_above_water: Rule,
    /// The race frame ends in the `wo_*` post chain: the scene lit in the
    /// gamma-2 space its programs square a texel into, a quarter-resolution
    /// gate and two diagonal blurs, and `wo_composite_nocc_fp` at an exposure
    /// adapted to the circuit's `Lighting.Exposure*` keys. Wipeout 2048's
    /// (`docs/ghidra/functions/vita-2048-eu-v104/exposure.md`); Omega registers
    /// the same programs and runs none of them.
    pub wo_composite: Rule,
    /// The circuit's dome is drawn at `Lighting.Sky brightness` times its texture in
    /// linear light: the dome's pixel program multiplies the sampled texel by its
    /// `SkyBrightness` constant and by nothing else (no fog, no vertex colour). Omega's
    /// (`docs/formats/omega-status.md`, "The sky dome's pixel program").
    pub sky_brightness: Rule,
    /// This title's own bloom has a form drawn at half size
    /// (`oag_display::display::BloomLevel::Reduced`): Wipeout HD's `FunkLayerBloom` chain.
    /// Elsewhere the `graphics.bloom` row offers `original` and
    /// `off` only (`docs/rendering/bloom-setting.md`, "Which titles have a reduced form").
    pub reduced_bloom: bool,
    /// The stereo 3D eye law a race is drawn with in 3D, `None` for a title that has none yet:
    /// stereo then draws mono (`docs/rendering/stereo.md`).
    pub stereo: Option<crate::StereoLaw>,
}

/// The LOD bias [`Looks::material_lod_bias`] applies, in levels. HD's is the RSX filter
/// word's bias field `0x1e80` as a signed 5.8 fixed-point number, `-384 / 256`; 2048's is
/// the GXT loader's `sceGxmTextureSetLodBias(19)`, `(19 - 31) / 8`. Both read -1.5.
pub const MATERIAL_LOD_BIAS: f32 = -1.5;

impl Looks {
    /// Where this title's authored launch boost comes from on a disc of `platform`, or `None`
    /// where the title does not fly one.
    #[must_use]
    pub fn start_boost_origin(&self, platform: Platform) -> Option<Origin> {
        [self.start_boost, self.start_boost_carried]
            .into_iter()
            .find(|rule| rule.applies(platform))
            .map(|rule| rule.origin)
    }

    /// The LOD bias this title's circuit materials are sampled with, in levels:
    /// [`MATERIAL_LOD_BIAS`] where [`Self::material_lod_bias`] applies, else `0.0`
    /// (the sampler's own selection).
    #[must_use]
    pub fn material_lod_levels(&self) -> f32 {
        if self.material_lod_bias.applies_everywhere() {
            MATERIAL_LOD_BIAS
        } else {
            0.0
        }
    }

    /// The bias every other disc texture of a race takes, in levels: [`MATERIAL_LOD_BIAS`]
    /// where [`Self::every_texture_lod_bias`] applies, else `0.0`.
    #[must_use]
    pub fn every_texture_lod_levels(&self) -> f32 {
        if self.every_texture_lod_bias.applies_everywhere() {
            MATERIAL_LOD_BIAS
        } else {
            0.0
        }
    }

    /// A title none of whose race looks are read, but which still needs a shield
    /// tint: every rule [`Rule::UNREAD`], so it draws none of them, with
    /// `shield_palette` as given. Build a title's own table from this with
    /// struct-update syntax and override only what that title does.
    #[must_use]
    pub const fn unread(shield_palette: ShieldPalettes) -> Self {
        Self {
            hull_overlay: Rule::UNREAD,
            hull_shine: Rule::UNREAD,
            menu_hull_shine: Rule::UNREAD,
            menu_hull_depth: MenuHullDepth::UNREAD,
            hull_wreck: Rule::UNREAD,
            absorb_shell: Rule::UNREAD,
            laid_pose: Rule::UNREAD,
            laid_pose_scaled: Rule::UNREAD,
            laid_mine_spins_upright: Rule::UNREAD,
            laid_from_rear: Rule::UNREAD,
            laid_mines_outlive_the_last: Rule::UNREAD,
            measured_draws: Rule::UNREAD,
            start_boost: Rule::UNREAD,
            start_boost_carried: Rule::UNREAD,
            psp_glow_mask: Rule::UNREAD,
            bloom_under_hud: Rule::UNREAD,
            particle_laws: Rule::UNREAD,
            psp_particle_clip: Rule::UNREAD,
            ps2_glow_mask: Rule::UNREAD,
            ps2_trail: Rule::UNREAD,
            circuit_effects: Rule::UNREAD,
            circuit_weather: Rule::UNREAD,
            road_ripple: Rule::UNREAD,
            hull_lights: Rule::UNREAD,
            hull_shine_lit: Rule::UNREAD,
            lens_flare: Rule::UNREAD,
            track_shine: Rule::UNREAD,
            track_shine_weighted: Rule::UNREAD,
            track_caustic: Rule::UNREAD,
            shield_palette,
            own_shield: Rule::UNREAD,
            sinking_chase_camera: Rule::UNREAD,
            skips_language_picker: Rule::UNREAD,
            lit_output_halved: Rule::UNREAD,
            shield_shell_lit: Rule::UNREAD,
            material_lod_bias: Rule::UNREAD,
            every_texture_lod_bias: Rule::UNREAD,
            material_render_state: Rule::UNREAD,
            batch_back_face_cull: Rule::UNREAD,
            batch_back_face_cull_carried: Rule::UNREAD,
            blends_encoded: Rule::UNREAD,
            texels_srgb: Rule::UNREAD,
            final_composite_half_texel: Rule::UNREAD,
            screen_space_target: Rule::UNREAD,
            glass_sky_only_above_water: Rule::UNREAD,
            wo_composite: Rule::UNREAD,
            sky_brightness: Rule::UNREAD,
            reduced_bloom: false,
            stereo: None,
        }
    }
}
