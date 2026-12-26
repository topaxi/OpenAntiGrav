//! Things a weapon puts in the air, and what they hit.
//!
//! Each weapon adds a launch rule and an impact rule, not a second flight
//! model. The Mine is the exception: it has no flight model, takes an early
//! return at the top of [`Projectiles::advance`] and shares only the array and
//! the blast. See [`mine`].
//!
//! # What is recovered and what is ours
//!
//! This module is mostly ours.
//!
//! **Recovered.** `<Weapon type="Rocket"><Stats>` authors `damage`,
//! `blastforce`, `blastradius`, `launchSpeed`, `spread` and a flight speed per
//! speed class (confidence 92, `docs/formats/weapon-stats.md`).
//! `Weapon_FireRocket` (`0x0886e104`) spawns three at once, straight and
//! `+-spread` (confidence 88,
//! `docs/ghidra/functions/psp-pulse-usa/weapon-fire.md`). `Ship_Damage`
//! (`0x088439ac`) takes a `source` whose value 2 is a weapon; the weapons-off
//! halving and the clamp are its own (`.../shield.md`).
//!
//! **A projectile follows the floor.** `Rocket_Update` (`0x0885d2a8`) probes
//! [`SURFACE_PROBE_LENGTH`] units toward the surface every tick, rides
//! [`RIDE_HEIGHT`] above it, and falls at [`FALL_ACCELERATION`] when it finds
//! nothing (`.../rocket-visuals.md`). Confirmed in PPSSPP frames. Flying
//! straight, a volley died in the tick it was fired.
//!
//! **Wall versus floor is the surface class of the hit, never its angle.** The
//! original's query returns `0` wall, `1` floor, `3` mag floor, `4` outside
//! the collision cage, `0x7f` nothing; this raycaster returns the first three in
//! `RaycastHit::surface`, and `4` comes from the track's
//! [`oag_physics::cage::Containment`]. See `docs/gameplay/projectile-floor.md`.
//!
//! **Ours.**
//!
//! - Turning the velocity parallel to the surface rather than reflecting it.
//!   The original recomputes velocity from a corrected position; this keeps
//!   speed and follows the track.
//! - The rule is weapon-agnostic, in [`Projectiles::advance`]. A maintainer's
//!   account puts the Missile on the floor too and is less sure about the
//!   Cannon; nothing here has read either, so a Cannon that fires flat needs a
//!   per-weapon flag here.
//! - The axis the fan rotates about. See [`launch`].
//! - A sphere for a hull, wider than the hull on two axes. See [`hull_radius`].
//! - Full damage everywhere inside `blastradius`, with no falloff. See
//!   [`Impact`].
//! - The launch offset and the lifetime cap.
//!
//! # Fixed-size
//!
//! [`MAX_PROJECTILES`] slots of plain `Copy` data inside
//! `oag_gameplay::World`, no `Vec`, so a snapshot stays `memcpy`-shaped
//! (`docs/architecture/adr/0003-no-ecs.md`). A full array drops the shot.

mod blast;
pub mod cannon;
pub mod disruptor;
mod flight;
mod geometry;
mod hit;
pub mod launch_normal;
pub mod leach_beam;
pub mod mine;
pub mod missile;
pub mod plasma;
pub mod quake;
pub mod repulser;
mod rocket;
pub mod shuriken;

pub use geometry::{OwnCraftProbe, any_box_blocks, hull_radius, own_box_blocks};
use geometry::{SweepHit, nearest_hit, nearest_hull};
pub use hit::WeaponHit;

pub use blast::{BlastPush, BlastStats, BombReach, blast, blast_stats};
pub use mine::TriggerRadii;
pub use rocket::{
    LAUNCH_SPEED_SCALE as ROCKET_LAUNCH_SPEED_SCALE, LIFETIME_SECONDS as ROCKET_LIFETIME_SECONDS,
    ROCKET_SHOTS, Volley, fire as fire_rocket, launch,
};

use crate::Craft;
use oag_core::math::{Quat, Vec3};
use oag_physics::Raycaster;
use oag_tables::weapons::Weapon;

/// The most projectiles that can be in the air at once.
///
/// **Ours, deliberately larger than the original's.** The original's pool caps
/// at 48 (`Weapon_FireRocket` checks `live < 0x2e` before three more). A full
/// grid's simultaneous Rocket volley is 24 and surface-following flight keeps
/// shots alive longer, so 16 silently dropped shots. 128 is eight craft with
/// sixteen apiece.
///
/// A laid mine holds its slot for `timetodie` (seven seconds) whatever the craft
/// does: eight craft laying [`mine::CLUSTER`] apiece is forty, a second round
/// inside seven seconds eighty. Re-check against any longer-lived weapon (the
/// Bomb's `timetodie` is twenty seconds). About 48 bytes a slot, 6 KiB total.
pub const MAX_PROJECTILES: usize = 128;

/// How long a projectile flies before it gives up, in seconds.
///
/// **The number is ours; that there is a cap is not.** A shot that leaves the
/// track through a collision gap would hold its slot all race. The slowest
/// class authors `800` km/h, `222` units a second (see [`launch`]), so ten
/// seconds is over two kilometres.
///
/// The original caps a rocket at `5.0` (`RocketPool_Update`, `5.0 < self+0x48`),
/// adopted as [`rocket::LIFETIME_SECONDS`], and the Cannon at `1.0`
/// ([`cannon::LIFETIME_SECONDS`], `CannonPool_Update`). This is the ceiling for
/// weapons with no recovered cap.
pub const MAX_FLIGHT_SECONDS: f32 = 10.0;

/// One thing in the air.
///
/// A free slot has [`Self::kind`] `None`; its other fields are stale and must
/// not be read.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Projectile {
    /// Which weapon fired it, or `None` for a free slot.
    pub kind: Option<Weapon>,
    /// Where it is, in world space.
    pub position: Vec3,
    /// Where it is going, in world units a second. Turned parallel to the surface
    /// each tick it finds one (speed preserved) and pulled down by
    /// [`FALL_ACCELERATION`] each tick it does not. **Not the Cannon**, which
    /// flies straight (`Cannon_UpdateRound` has no probe or fall) and reflects
    /// off a floor instead.
    pub velocity: Vec3,
    /// The surface normal the projectile is riding, normalised.
    ///
    /// The original keeps one at `self+0x100`, seeded from the firing craft and
    /// re-probed every tick (`Rocket_Update`, `0x0885d2a8`); it is what makes a
    /// projectile follow a banked track.
    ///
    /// [`Projectiles::spawn`] seeds [`Vec3::Y`] (**ours**), which only the Cannon,
    /// that reads no normal, and tests use. The Rocket
    /// ([`Projectiles::spawn_riding`]), Missile ([`Projectiles::spawn_guided`]),
    /// Shuriken ([`Projectiles::throw`]) and Plasma (at release) are seeded from
    /// the craft's up: `Rocket_Init`, `Missile_Init`, `Shuriken_Init` and
    /// `Plasma_Launch` each write the negated `craft+0xb10`. Whether that is the
    /// craft's up or its contact normal was not separated.
    pub surface: Vec3,
    /// Which ship slot fired it. The shot cannot hit its own launcher in flight, and
    /// an [`Impact`] carries it.
    pub owner: u8,
    /// Seconds left before [`MAX_FLIGHT_SECONDS`] reaps it.
    pub lifetime: f32,
    /// Seconds a laid Mine or Bomb has sat since it was laid; `0.0` for every other
    /// weapon, which never raise it. [`mine::triggered_by`] reads it for the owner's
    /// exemption window ([`mine::OWNER_EXEMPT_SECONDS`]).
    pub age: f32,
    /// The ship slot a guided projectile is chasing, or `None`.
    ///
    /// A slot index where the original keeps a pointer (`Missile_Init` copies it to
    /// `self+0xe0`), so it survives a `Copy` snapshot and can be hashed. Set once
    /// at launch and never re-evaluated: `Missile_Update` never writes `+0xe0`, so
    /// there is no re-targeting or give-up. See [`missile::lock`].
    pub target: Option<u8>,
    /// How many walls a Missile has glanced off ([`missile::Endings::glances`]), or walls and
    /// craft a Shuriken has.
    pub bounces: u8,
    /// The speed this projectile left the rail at, in km/h.
    ///
    /// The base a Missile's or Plasma's speed ramp blends away from over
    /// [`missile::SPEED_RAMP_SECONDS`] (see [`missile::speed_kmh`]). Per shot, as
    /// it carries the firing craft's speed at launch (for the Plasma, when the
    /// charge ends). `0.0` for every other weapon.
    pub launch_speed_kmh: f32,
    /// The pose a laid charge is drawn with, frozen at landing (see
    /// [`mine::frozen_pose`]). A flying projectile is drawn from its velocity, so
    /// here it is `Quat::IDENTITY` until a wall glance, then [`Self::bounce_normal`]'s
    /// half turn. Presentation only, so excluded from `oag_gameplay::hash`'s reference.
    pub orientation: Quat,
    /// Seconds of wind-up left before this one leaves the craft, `0.0` once
    /// flying.
    ///
    /// Only the Plasma holds one, recovered: see [`plasma::CHARGE_SECONDS`]. A
    /// charging bolt occupies its slot and rides the craft's nose; it does not
    /// fly, sweep, collide or age. `Weapon_FirePlasma` (`0x0886a868`) takes the
    /// slot and `Plasma_Init` (`0x0885bd18`) marks it charging.
    ///
    /// Hashed, unlike [`Self::orientation`]: it decides when a bolt starts flying.
    pub charge: f32,
    /// The control effect this bolt lands on whoever it hits. Only a Disruptor
    /// carries one: `Disruptor_Init` (`0x08859010` on `psp-pure-usa`) copies the
    /// craft's primed kind into `bolt+0x114`. See [`disruptor`].
    pub effect: Option<oag_tables::weapons::DisruptorEffectKind>,
}

/// What a projectile did when it stopped.
///
/// # Who it damages, and who it pushes
///
/// The craft it struck takes the full `damage`, whatever the distance, and no other does.
/// Every craft inside `blastradius` of [`Self::point`] is pushed, by an impulse that falls off
/// as `1.0 - d / blastradius`; the firer is spared, except by a Bomb on most titles
/// ([`BombReach`]). Two weapons differ: a Mine pushes its tripper alone, and a Shuriken hits
/// the craft it passes, flies on, and spends a blast on everyone but its thrower where it ends
/// ([`Self::ended`]). See `docs/gameplay/weapon-lineage.md`, "Who a hit damages, and who it
/// pushes".
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Impact {
    /// Where the blast is centred.
    pub point: Vec3,
    /// Which weapon it was, so the caller can look its stats back up.
    pub kind: Weapon,
    /// The ship slot that fired it.
    pub owner: u8,
    /// The ship slot it struck directly, or `None` for a hit on geometry.
    ///
    /// The craft that pays; see `blast::apply_impacts`.
    pub struck: Option<u8>,
    /// Whether this detonation spends a blast, or only shows one.
    ///
    /// `false` for a missile that ran out of time ([`missile::Endings::life_seconds`]),
    /// recovered at confidence 88, or of walls ([`missile::Endings::glances`]). The
    /// original's damage (`Missile_HitCraft`, `0x08869054`) and blast force
    /// (`Missile_ApplyBlastForce`, `0x08868ea4`) each have exactly two callers, by
    /// operand search: `MissilePool_TestCraftHits` (`0x088690fc`, the swept-segment test
    /// against each craft) and `MissilePool_DestroyRemote` (`0x08868a10`, the network
    /// "somebody else's missile died" handler). The pool's expiry teardown in `Projectiles_Update_q`
    /// (`0x08869588`) calls neither, only `FUN_08868d50`, which spawns the `MIEX`
    /// explosion. Open: `FUN_08868a10`'s `craft == -1` branch does call the blast
    /// force (`docs/ghidra/functions/psp-pulse-usa/missile.md`).
    ///
    /// **The Plasma has three endings.** A wall hit and the `10.0 < age` timeout are
    /// `false`: `Plasmas_Update`'s (`0x0886b490`) teardown is `Psys_Release_q`,
    /// `Plasma_SpawnDetonation`, `PLASMAHITWALL` and nothing else, reaching neither
    /// `Weapon_PostBlastImpulse` (`0886794c`, the Mine's only caller) nor
    /// `entity+0x110`. A direct craft hit is `true`: `Plasma_SweepCraftHit`
    /// (`0x0886afb8`), a per-tick hull-cylinder sweep, calls `Plasma_HitCraft`
    /// (`0x0886ad60`, full `damage`/`slowdown_time` to the struck craft off
    /// `WeaponStats_ParsePlasma`'s `+0xa0`/`+0xc4`) and `Plasma_ApplyBlastForce`
    /// (`0x0886ae08`, a `(1 - d/blastradius) * blastforce` push on every craft but
    /// the firer). See the "a craft hit is the third ending" section of
    /// `docs/ghidra/functions/psp-pulse-usa/plasma.md`.
    ///
    /// A flag rather than a second array: `oag_game`'s tick still plays the
    /// explosion for a `false` one.
    pub blast: bool,
    /// The effect a Disruptor bolt carried, for the craft it struck. `None` for
    /// other weapons and for a wall hit. Read by `blast::apply_impacts`, which
    /// routes it through [`crate::disruption::land`].
    pub effect: Option<oag_tables::weapons::DisruptorEffectKind>,
    /// What a Missile's ending sounds like.
    pub sound: ImpactSound,
}

impl Impact {
    /// Whether the projectile stopped here. A Shuriken that hit a craft flies on.
    #[must_use]
    pub fn ended(&self) -> bool {
        !(self.kind == Weapon::Shuriken && self.struck.is_some())
    }

    /// Whether this is what damages a craft in `slot` at `position`, for a weapon whose blast
    /// reaches `radius`: the craft it struck, or one inside a blast that struck nobody.
    #[must_use]
    pub fn damages(&self, slot: usize, position: Vec3, radius: f32) -> bool {
        match self.struck {
            Some(struck) => usize::from(struck) == slot,
            None => {
                self.blast
                    && usize::from(self.owner) != slot
                    && (position - self.point).length() <= radius
            }
        }
    }
}

/// What an [`Impact`] plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImpactSound {
    /// What its weapon plays for that ending.
    Ending,
    /// What a glance off a wall plays ([`missile::WallEnding::GlanceCue`]).
    Glance,
    /// Nothing, though it shows its explosion: a Missile a laid charge ended
    /// ([`missile::LaidCharge::Ends`]).
    Silent,
}

impl Projectile {
    /// The normal of the wall last glanced off, on the side the projectile came from;
    /// `None` before any glance. What a bounce burst is turned by: nothing in the
    /// simulation reads it.
    ///
    /// Carried in [`Self::orientation`] as a half turn about the normal, so a slot,
    /// 128 of which are copied with every `World`, does not grow for it.
    #[must_use]
    pub fn bounce_normal(&self) -> Option<Vec3> {
        let o = self.orientation;
        (self.bounces > 0).then(|| Vec3::new(o.x, o.y, o.z))
    }

    /// Records a wall glance's `normal` (unit) for [`Self::bounce_normal`].
    pub fn set_bounce_normal(&mut self, normal: Vec3) {
        self.orientation = Quat::from_xyzw(normal.x, normal.y, normal.z, 0.0);
    }

    /// Seconds since this one was fired or laid, where the shot itself says: what a laid
    /// Mine or Bomb has sat ([`Self::age`]), and for a shot that starts with
    /// [`MAX_FLIGHT_SECONDS`] what it has used of them. `None` for the Shuriken, which starts
    /// with its table's fuse and does not carry it, and for a Plasma still charging, whose
    /// clock has not started.
    #[must_use]
    pub fn seconds_since_fired(&self) -> Option<f32> {
        match self.kind? {
            Weapon::Mine | Weapon::Bomb => Some(self.age),
            Weapon::Shuriken => None,
            _ if self.charge > 0.0 => None,
            _ => Some(MAX_FLIGHT_SECONDS - self.lifetime),
        }
    }
}

/// Everything in the air, in one fixed-size array.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projectiles {
    /// The slots. Public because `oag_gameplay::hash` and the renderer walk them;
    /// test [`Projectile::kind`] before reading any other field.
    pub slots: [Projectile; MAX_PROJECTILES],
}

/// The slots of a [`Projectiles`] that held something when it was asked
/// ([`Projectiles::occupied`]), a bit each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Occupied([u32; MAX_PROJECTILES / 32]);

impl Occupied {
    /// Whether `slot` is one of them.
    #[must_use]
    pub fn has(&self, slot: usize) -> bool {
        self.0[slot / 32] >> (slot % 32) & 1 != 0
    }

    /// Counts `slot` in or out.
    pub fn set(&mut self, slot: usize, held: bool) {
        let bit = 1 << (slot % 32);
        if held {
            self.0[slot / 32] |= bit;
        } else {
            self.0[slot / 32] &= !bit;
        }
    }

    fn first_free(&self) -> Option<usize> {
        let word = self.0.iter().position(|word| *word != u32::MAX)?;
        Some(word * 32 + self.0[word].trailing_ones() as usize)
    }

    /// The slots of either.
    #[must_use]
    pub fn or(self, other: Self) -> Self {
        Self(std::array::from_fn(|word| self.0[word] | other.0[word]))
    }

    /// Their numbers, in order.
    pub fn slots(self) -> impl Iterator<Item = usize> {
        let words = self.0.into_iter().enumerate();
        words.flat_map(|(word, mut left)| {
            std::iter::from_fn(move || {
                let bit = (left != 0).then(|| left.trailing_zeros() as usize)?;
                left &= left - 1;
                Some(word * 32 + bit)
            })
        })
    }
}

impl Default for Projectiles {
    fn default() -> Self {
        Self::new()
    }
}

impl Projectiles {
    /// An empty array.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            slots: [Projectile {
                kind: None,
                position: Vec3::ZERO,
                velocity: Vec3::ZERO,
                owner: 0,
                lifetime: 0.0,
                age: 0.0,
                surface: Vec3::Y,
                target: None,
                bounces: 0,
                launch_speed_kmh: 0.0,
                orientation: Quat::IDENTITY,
                charge: 0.0,
                effect: None,
            }; MAX_PROJECTILES],
        }
    }

    /// Which slots are in use, for a caller that goes through them more than once.
    #[must_use]
    pub fn occupied(&self) -> Occupied {
        let mut occupied = Occupied::default();
        for (index, slot) in self.slots.iter().enumerate() {
            occupied.0[index / 32] |= u32::from(slot.kind.is_some()) << (index % 32);
        }
        occupied
    }

    /// Counts in what was put in the air since `occupied` was asked for.
    ///
    /// Everything takes the first free slot, so what is new follows on in the first ones
    /// `occupied` leaves out. One emptied since stays in it.
    pub fn count_in(&self, occupied: &mut Occupied) {
        while let Some(slot) = occupied.first_free()
            && self.slots[slot].kind.is_some()
        {
            occupied.set(slot, true);
        }
    }

    /// The slots `occupied` names, in index order. One emptied since is still handed out,
    /// so test [`Projectile::kind`]; one filled since is not.
    pub fn among(&self, occupied: Occupied) -> impl Iterator<Item = &Projectile> {
        occupied.slots().map(|slot| &self.slots[slot])
    }

    /// How many slots are in use.
    #[must_use]
    pub fn live(&self) -> usize {
        self.slots.iter().filter(|p| p.kind.is_some()).count()
    }

    /// Empties every slot.
    ///
    /// Nothing calls this today by design: `oag_raceplay::Race::start` builds a new
    /// `World`. It is for a caller that reuses a `World` (replay keyframe, restart).
    /// A respawn does not call it: a craft put back on the track has not unfired
    /// anything.
    pub fn clear(&mut self) {
        *self = Self::new();
    }

    /// Puts one in the air, or does nothing if every slot is taken.
    ///
    /// Takes the first free slot in index order: which slot a shot lands in is
    /// simulation state, so a scan by age or distance would make it depend on the
    /// whole history. A full array drops the shot silently rather than evicting the
    /// oldest (only a bug reaches it today). Returns whether the shot was taken.
    pub fn spawn(&mut self, kind: Weapon, position: Vec3, velocity: Vec3, owner: u8) -> bool {
        self.spawn_guided(kind, position, velocity, owner, None, 0.0, Vec3::Y)
    }

    /// The same, for a projectile that carries a lock and a launch speed.
    ///
    /// [`Self::spawn`] is this with both empty, so an unguided weapon lands in the
    /// same slot with the same fields as always.
    ///
    /// `surface` is the normal the round is born riding: the firing craft's up for
    /// the Missile (`Missile_Init` stores `-craft+0xb10` at `+0xd0`), where
    /// [`Self::spawn`] passes world up.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_guided(
        &mut self,
        kind: Weapon,
        position: Vec3,
        velocity: Vec3,
        owner: u8,
        target: Option<u8>,
        launch_speed_kmh: f32,
        surface: Vec3,
    ) -> bool {
        let Some(projectile) = self.place(
            kind,
            position,
            velocity,
            owner,
            target,
            launch_speed_kmh,
            MAX_FLIGHT_SECONDS,
        ) else {
            return false;
        };
        projectile.surface = surface;
        true
    }

    /// The same as [`Self::spawn_guided`], seeding the surface normal: the original's
    /// first probe goes along the craft's normal, not world up. Its own entry point
    /// for [`Self::lay`]'s reason.
    pub fn spawn_riding(
        &mut self,
        kind: Weapon,
        position: Vec3,
        velocity: Vec3,
        owner: u8,
        surface: Vec3,
        launch_speed_kmh: f32,
    ) -> bool {
        let Some(projectile) = self.place(
            kind,
            position,
            velocity,
            owner,
            None,
            launch_speed_kmh,
            MAX_FLIGHT_SECONDS,
        ) else {
            return false;
        };
        projectile.surface = surface;
        true
    }

    /// Throws one blade, with its own authored `fuse`.
    ///
    /// Its own entry point for [`Self::lay`]'s reason. Running out ends it with a blast on
    /// everyone but the thrower ([`Impact::ended`]).
    ///
    /// `surface` is the firing craft's up: `Shuriken_Init` stores `-craft+0xb10` at
    /// `+0x150` as the blade's ridden normal.
    pub fn throw(
        &mut self,
        position: Vec3,
        velocity: Vec3,
        owner: u8,
        fuse: f32,
        surface: Vec3,
    ) -> bool {
        let Some(blade) = self.place(Weapon::Shuriken, position, velocity, owner, None, 0.0, fuse)
        else {
            return false;
        };
        blade.surface = surface;
        true
    }

    /// Fires one plasma bolt, held on the firing craft's nose for its wind-up.
    ///
    /// Its own entry point for [`Self::lay`]'s reason. `charge` is
    /// [`plasma::CHARGE_SECONDS`]; [`Self::advance`] reseats the bolt on the craft
    /// each tick, so it leaves along where the craft points when the wind-up ends.
    /// `velocity`'s length is a hold-time visual only; [`Self::advance`] overwrites
    /// both from the craft's velocity then (see [`Projectile::launch_speed_kmh`]).
    pub fn charge_up(&mut self, position: Vec3, velocity: Vec3, owner: u8, charge: f32) -> bool {
        let Some(slot) = self.place(
            Weapon::Plasma,
            position,
            velocity,
            owner,
            None,
            0.0,
            MAX_FLIGHT_SECONDS,
        ) else {
            return false;
        };
        slot.charge = charge;
        true
    }

    /// Lays one mine or bomb, with its own authored fuse.
    ///
    /// A separate entry point so other weapons keep landing in the same slot with
    /// the same fields, or a determinism reference stops being about the weapon that
    /// changed. `fuse` is `<Weapon type="Mine"><Stats timetodie>`; running out
    /// **detonates** a mine rather than reaping it (see [`Self::advance`]'s expiry
    /// branch). `orientation` is the pose it is drawn with, see [`mine::frozen_pose`].
    pub fn lay(
        &mut self,
        kind: Weapon,
        position: Vec3,
        owner: u8,
        fuse: f32,
        orientation: Quat,
    ) -> bool {
        let Some(slot) = self.place(kind, position, mine::at_rest(), owner, None, 0.0, fuse) else {
            return false;
        };
        slot.orientation = orientation;
        true
    }

    /// The one place a slot is filled; returns it so callers can set more fields
    /// without a second scan.
    #[allow(clippy::too_many_arguments)]
    fn place(
        &mut self,
        kind: Weapon,
        position: Vec3,
        velocity: Vec3,
        owner: u8,
        target: Option<u8>,
        launch_speed_kmh: f32,
        lifetime: f32,
    ) -> Option<&mut Projectile> {
        let slot = self.slots.iter_mut().find(|p| p.kind.is_none())?;
        *slot = Projectile {
            kind: Some(kind),
            position,
            velocity,
            owner,
            lifetime,
            age: 0.0,
            orientation: Quat::IDENTITY,
            surface: Vec3::Y,
            target,
            bounces: 0,
            launch_speed_kmh,
            // Flying from this tick on; only `charge_up` raises it.
            charge: 0.0,
            effect: None,
        };
        Some(slot)
    }

    /// Fires one Disruptor bolt carrying `effect`, homing on `target` if any.
    ///
    /// Its own entry point for [`Self::throw`]'s reason. The ten-second life is
    /// [`MAX_FLIGHT_SECONDS`] exactly (`DisruptorPool_Update` reaps at `age > 10.0`,
    /// see [`disruptor::MAX_FLIGHT_SECONDS`]). `velocity` is [`disruptor::launch`]'s
    /// 500 km/h along forward; `surface` is seeded from its up, because
    /// `Disruptor_Update` never writes `bolt+0x100`.
    pub fn fire_disruptor(
        &mut self,
        position: Vec3,
        velocity: Vec3,
        surface: Vec3,
        owner: u8,
        target: Option<u8>,
        effect: oag_tables::weapons::DisruptorEffectKind,
    ) -> bool {
        let Some(slot) = self.place(
            Weapon::Disruptor,
            position,
            velocity,
            owner,
            target,
            0.0,
            MAX_FLIGHT_SECONDS,
        ) else {
            return false;
        };
        slot.surface = surface;
        slot.effect = Some(effect);
        true
    }
}

/// How a projectile's floor arms write its velocity: the probe's, when the surface under it is a
/// floor, and the travel sweep's, when its segment crosses one.
///
/// Pulse's laws are the decompile's (`docs/ghidra/functions/psp-pulse-usa/rocket-visuals.md`,
/// "The probe-hit arm" and "By-catch in the flight arms"; `shuriken.md`; `missile.md`;
/// `plasma.md`). `Weapons::floor_arms_steer_to_ride_point` picks per title.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloorArms {
    /// Pulse's. The Missile's probe arm steers to the ride point as the Rocket's and the
    /// Plasma's do; the Shuriken's probe arm and the Rocket's and Shuriken's sweep arm write
    /// `(ride point - start) / dt` raw, with no rescale; the Plasma's sweep arm only moves.
    SteerToRidePoint,
    /// HD's, and Omega's and 2048's own. The Rocket's, Missile's and Plasma's probe arms turn the
    /// velocity parallel to the floor, and all three re-pin their speed on every arm (the
    /// Missile's speed step reads the ramp after the tick,
    /// `docs/ghidra/functions/ps3-hdfury-eu/open-air-arms.md`, "The speed step"). Their travel sweeps end on a wall class and run no floor arm at all; the Missile's
    /// only moves; the Shuriken's two arms write `(ride point - start) / dt` raw (HD's and its
    /// lineage build none).
    /// `docs/ghidra/functions/ps3-hdfury-eu/projectile-floor-arms.md`.
    ParallelToFloor,
    /// Pure's: the Rocket and the Plasma sweep first, then probe and ride along the normal they
    /// were launched with, which they never change ([`launch_normal`]). Every other weapon
    /// takes [`Self::SteerToRidePoint`]'s arms (Pure's `Missile_Update` is unread).
    LaunchNormal,
}

impl FloorArms {
    /// The arms a weapon without its own law here takes.
    #[must_use]
    pub fn for_other_weapons(self) -> Self {
        match self {
            Self::LaunchNormal => Self::SteerToRidePoint,
            arms => arms,
        }
    }
}

/// How far along its carried normal each flyer's surface probe reaches, in world units. A title
/// picks it (`oag_title::weapons::ProbeLengths`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProbeLengths {
    /// The Rocket's.
    pub rocket: f32,
    /// The Missile's.
    pub missile: f32,
    /// The Plasma bolt's.
    pub plasma: f32,
    /// The Shuriken's.
    pub shuriken: f32,
}

impl ProbeLengths {
    /// Pulse's.
    pub const PULSE: Self = Self {
        rocket: SURFACE_PROBE_LENGTH,
        missile: missile::SURFACE_PROBE_LENGTH,
        plasma: missile::SURFACE_PROBE_LENGTH,
        shuriken: missile::SURFACE_PROBE_LENGTH,
    };

    /// The length `kind`'s probe casts. A weapon that is none of the four takes the Missile's.
    #[must_use]
    pub fn for_weapon(self, kind: Weapon) -> f32 {
        match kind {
            Weapon::Rocket => self.rocket,
            Weapon::Plasma => self.plasma,
            Weapon::Shuriken => self.shuriken,
            _ => self.missile,
        }
    }
}

/// What a Rocket does on an update its surface probe finds nothing
/// (`oag_title::weapons::RocketOpenAir`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RocketOpenAir {
    /// It falls, `velocity.y -= 50 * dt` (Pulse).
    Falls,
    /// It turns parallel to its carried normal at the class speed and does not fall (HD,
    /// `docs/ghidra/functions/ps3-hdfury-eu/own-craft-box.md`, "The Rocket on `0x7f`"; Omega
    /// and 2048, `projectile-floor-arms.md`, "Omega and 2048").
    TurnsAlongNormal,
}

/// The axis a Plasma bolt falls along on an update its probe finds nothing
/// (`oag_title::weapons::PlasmaFall`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlasmaFall {
    /// `velocity -= surface * 50 * dt` (Pulse).
    AlongCarriedNormal,
    /// `velocity.y -= 50 * dt` (HD, Omega, 2048;
    /// `docs/ghidra/functions/ps3-hdfury-eu/projectile-floor-arms.md`).
    WorldY,
}

/// A title's laws for its projectiles. A bare [`FloorArms`] converts to those
/// arms with Pulse's probe lengths and open-air falls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlightLaws {
    /// How a floor arm writes the velocity.
    pub floor_arms: FloorArms,
    /// How far each probe reaches.
    pub probes: ProbeLengths,
    /// The Rocket's arm when its probe finds nothing.
    pub rocket_open_air: RocketOpenAir,
    /// The Plasma bolt's fall when its probe finds nothing.
    pub plasma_fall: PlasmaFall,
    /// What ends a Missile that strikes no craft.
    pub missile_endings: missile::Endings,
    /// Whom a tripped Bomb pushes.
    pub bomb_reach: BombReach,
}

impl From<FloorArms> for FlightLaws {
    fn from(floor_arms: FloorArms) -> Self {
        Self {
            floor_arms,
            probes: ProbeLengths::PULSE,
            rocket_open_air: RocketOpenAir::Falls,
            plasma_fall: PlasmaFall::AlongCarriedNormal,
            missile_endings: missile::Endings::PULSE,
            bomb_reach: BombReach::Everyone,
        }
    }
}

/// Whether a projectile leaves with the craft's display scale in its launch matrix, flying
/// slower than its authored speed until its first floor ride.
///
/// `Weapons::plasma_release_at_display_scale` picks it per title for the Plasma bolt and
/// `Weapons::rocket_launch_at_display_scale` for the Rocket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchScale {
    /// Pulse's: `Plasma_Launch` and `Rocket_Init` take the matrix with the craft's display
    /// scale in it, so the shot leaves at [`rocket::LAUNCH_SPEED_SCALE`] x its speed.
    DisplayScaled,
    /// HD's: the caller orthonormalises the matrix before either reads it, so the shot
    /// leaves at its speed from the first tick (`docs/ghidra/functions/ps3-hdfury-eu/plasma.md`,
    /// "Measured live" and "The Rocket's launch scale").
    Unscaled,
}

impl LaunchScale {
    /// What the launch speed is multiplied by.
    #[must_use]
    pub fn scale(self) -> f32 {
        match self {
            Self::DisplayScaled => rocket::LAUNCH_SPEED_SCALE,
            Self::Unscaled => 1.0,
        }
    }
}

/// Flies the world's projectiles and detonates whatever stopped, in one call.
///
/// Returns the impacts so a caller can put a spark where each landed. `hits` is
/// [`blast`]'s out-parameter, passed through: one [`WeaponHit`] per ship slot.
///
/// `weapons` is `None` for a race whose weapon table did not load: an impact
/// then only frees its slot, as a blast with no authored radius or damage would
/// be invented. The same holds per weapon (no authored Missile, no missile
/// blast); the blast is looked up by `Impact::kind`, never by the Rocket's stats.
///
/// Every projectile is flown before any blast is applied, so two simultaneous
/// impacts see the pre-blast poses and array index is not part of the physics.
#[allow(
    clippy::too_many_arguments,
    reason = "the facts of a tick and the title's flight laws, with the pool and the occupied craft passed in place of the `World` that held both"
)]
pub fn step<R: Raycaster + ?Sized, S: Craft>(
    projectiles: &mut Projectiles,
    ships: &mut [S],
    dt: f32,
    raycaster: &R,
    cage: Option<&dyn oag_physics::cage::Containment>,
    weapons: Option<&oag_tables::weapons::WeaponStats>,
    class: &str,
    laws: impl Into<FlightLaws>,
    own_craft: OwnCraftProbe,
    plasma_release: LaunchScale,
    push: BlastPush,
    rules: oag_physics::DamageRules,
    hits: &mut [WeaponHit],
) -> [Option<Impact>; MAX_PROJECTILES] {
    let laws = laws.into();
    let missile_stats = weapons.and_then(oag_tables::weapons::WeaponStats::missile);
    let plasma_stats = weapons.and_then(oag_tables::weapons::WeaponStats::plasma);
    let disruptor_stats = weapons.and_then(oag_tables::weapons::WeaponStats::disruptor);
    let impacts = projectiles.advance(
        dt,
        raycaster,
        cage,
        ships,
        missile_stats.as_ref(),
        plasma_stats.as_ref(),
        disruptor_stats.as_ref(),
        TriggerRadii::from_table(weapons),
        class,
        laws,
        own_craft,
        plasma_release,
    );

    blast::apply_impacts(ships, weapons, &impacts, push, laws.bomb_reach, rules, hits);

    impacts
}

/// How many km/h one world unit per second is, for the authored weapon speeds.
///
/// **Recovered, confidence 84**, the divisor both of `Rocket_SpeedForClass`'s
/// callers apply (see [`launch`]); [`oag_core::math::SPEED_TO_KMH`] named for
/// this direction. Kept a division, as `Rocket_Update` does, not a baked
/// reciprocal.
pub const KMH_PER_UNIT_PER_SECOND: f32 = oag_core::math::SPEED_TO_KMH;

/// How far a projectile looks toward the surface for something to ride.
///
/// **Recovered, confidence 82.** `Rocket_Update` (`0x0885d2a8`) casts
/// `6.0 * normal` every tick, first. See
/// `docs/ghidra/functions/psp-pulse-usa/rocket-visuals.md`.
pub const SURFACE_PROBE_LENGTH: f32 = 6.0;

/// How far above the surface a projectile rides.
///
/// **Recovered, confidence 82.** The same function pushes out along the hit
/// normal by `3.0` after a surface hit.
pub const RIDE_HEIGHT: f32 = 3.0;

/// How fast a projectile with nothing under it falls, in units per second squared.
///
/// **Recovered, confidence 82.** `velocity.y -= dt * 50.0` where the probe finds
/// nothing.
pub const FALL_ACCELERATION: f32 = 50.0;

#[cfg(test)]
mod tests;
