//! What a craft shows when a weapon hit gets through: its own hull's damage
//! sparks, thrown from one or two of its `Ship Collision Fx` locators.
//!
//! # Recovered (Pulse, PSP)
//!
//! The weapon never spawns this. The struck craft does, from the one place
//! every weapon's damage is spent: `Ship_Damage` (`0x088439ac`), on its weapon
//! branch (`source == 2`), after the subtraction and after the destroyed test.
//!
//! ```c
//! if (FUN_0883e37c(e) && source == 2 && e->fx_count /* +0xca8 */ != 0) {
//!     leach = e->craft->kind /* +0x4c -> +0x138 */ == 7;
//!     i = Psys_RandIntRange(0, e->fx_count - 1);
//!     j = Psys_RandIntRange(0, e->fx_count - 1);
//!     ShipCollisionFx_Trigger(1.0, e->fx[i], leach, 1);
//!     if (i != j) ShipCollisionFx_Trigger(1.0, e->fx[j], leach, 1);
//! }
//! ```
//!
//! `kind 0, damaged 1` is `WO_SHIP_COLL_SPARK_DAMAGE` - the same four-emitter
//! tree a damaging wall contact throws, orange smoke puffs included - and
//! `kind 1` is `WO_SHIP_SPARK_DAMAGE_LEACHBEAM`. Severity is the trigger's
//! `intensity * 2.0 + 0.4` at intensity `1.0`: `2.4`, every time. Each locator
//! then refuses to fire again for `0.8` s (`ShipCollisionFx_Trigger`'s own
//! `instance + 100` gate).
//!
//! **The same call plays `.COLLISIONS`** (`Sound_Play`, return `0x0892486c`),
//! positional at the locator, once per call past that gate: the live
//! `Sound_Play` log at a Quake hit on the player shows `QUAKEHIT` and two
//! `.COLLISIONS`, volume `1.0` (`cannon-quake-leachbeam.md`,
//! confidence 88). So every spark thrown here raises one [`oag_gameplay::cue::Cue::Collision`] on
//! the struck craft, kind 1 (the LeachBeam's) included: `ShipCollisionFx_Trigger`
//! plays it for "each surviving kind-0/1 call" (`contact-response.md`).
//!
//! Measured on PPSSPP: a Cannon-tagged hit posted into the
//! player's pending-damage channel stops at `ShipCollisionFx_Trigger` with
//! `ra = 0x08844050` (inside `Ship_Damage`), kind 0, damaged 1, intensity 1.0,
//! on one of the player's six locators, and the next `Psys_Spawn_q` is
//! `WO_SHIP_COLL_SPARK_DAMAGE`. A `kind 7` hit spawns the LeachBeam variant. And real
//! weapons in a live race reach the same call on AI craft: 29 stops at that
//! `ra` while the player fired Rockets into the grid across GO, 7 while it
//! fired the Cannon. The AI were firing too, and the weapon behind each stop
//! was not recorded, so none is attributed to one weapon. See
//! `docs/ghidra/functions/psp-pulse-usa/shield.md`.
//!
//! **The smoke is per hit, not a state.** The smoke puffs are the damage
//! file's own root emitter; a craft left at 8 energy for three seconds with no
//! hit draws nothing, and no ship-owned `Psys_Spawn_q` caller spawns anything
//! on a shield level.
//!
//! # Chosen, not measured
//!
//! - **The cooldown is this module's own, per locator.** The original's lives
//!   on the locator's `ShipCollisionFx` instance, so a wall contact on the same
//!   locator shares it. Wall sparks here are the player's alone and keep their
//!   own cooldown (`Race::sparks_cooldown`).
//! - **Every craft is drawn.** `FUN_0883e37c`, the gate's first test, is a
//!   display-mask check this project has not read.
//! - **The cue is placed on the struck craft's centre.** The original plays it
//!   at the locator, a few units off the hull's middle.
//! - **A wall contact on the same locator does not share this gate.** The wall
//!   cue keeps its own per-craft re-arm (`RaceSim::raise_contact_cue`), so a
//!   contact and a hit inside 0.8 s of each other can both sound.
//! - **The picks come from a view-side generator**, not the simulation's: the
//!   original draws them from the particle system's own `Psys_RandIntRange`.
//!
//! # Titles
//!
//! Pulse's `Ship_Damage` rule, and Pure inherits it (its `Ship_Damage` is unread; its
//! `WO_SHIP_COLL_SPARK_DAMAGE` gate is Pulse's, `rocket-and-collision-fx.md`), so Pure's weapon
//! hits throw the same sparks, and raise the `.COLLISIONS` cue with them. HD's Cannon throws its
//! own weapon spark from the weapon's side, a different mechanism
//! (`docs/ghidra/functions/ps3-hdfury-eu/ship-collision-fx.md`), which 2048 and Omega take from
//! HD; they keep an empty anchor list here and draw and play nothing from this module.

use super::*;
use crate::stage::Stage;
use oag_mesh::locators::SparkAnchor;
use oag_tables::weapons::{HitShake, Weapon, WeaponStats};

/// The severity every hit spark plays at: `ShipCollisionFx_Trigger`'s
/// `intensity * 2.0 + 0.4` at the hardcoded intensity `1.0`.
pub const HIT_SPARK_SEVERITY: f32 = oag_fx::sparks::SEVERITY_SLOPE + oag_fx::sparks::SEVERITY_FLOOR;

/// One contact spark a posed capture recorded off the original: the locator whose gate stamp
/// (`instance + 100`) says it fired `age` seconds before the frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContactSeed {
    /// The craft's grid slot.
    pub slot: usize,
    /// The locator's index in the hull's `Ship Collision Fx` list.
    pub node: usize,
    /// Seconds between the fire and the frame.
    pub age: f32,
    /// The spawn scale, `intensity * 2 + 0.4`.
    pub severity: f32,
    /// The effect fired: [`Trigger::HitSpark`], or [`Trigger::CollisionSparkNoDamage`] for a contact
    /// whose `ShipCollisionFx_Trigger` call carried no damage.
    pub trigger: Trigger,
}

/// The scale `ShipCollisionFx_Trigger` spawns a contact spark at: `intensity * 2 + 0.4` for the damaged
/// variant only; the no-damage spark spawns without it, at the file's own scale `1.0`
/// (`docs/ghidra/functions/psp-pulse-usa/contact-response.md`, "`ShipCollisionFx_Trigger`", point 3).
pub(super) fn spark_severity(damaged: bool, impulse: f32) -> f32 {
    if damaged {
        oag_fx::sparks::severity(impulse)
    } else {
        1.0
    }
}

/// The loop bound `Ship_GatherCollisionFxNodes` collects up to.
const MAX_NODES: usize = 10;

/// Seed for the locator picks. View-side, like every other effect seed.
pub const HIT_SPARKS_SEED: u64 = 0x5_9a_2b_03;

/// Each slot's `Ship Collision Fx` locators for the hit sparks, or none at all
/// on a title whose weapon-hit path is not the one read here.
pub(super) fn anchors(
    title: &oag_title::Title,
    liveries: &[oag_livery::Livery],
) -> Vec<Vec<SparkAnchor>> {
    if title.effect_on(oag_title::Trigger::HitSpark).is_none() {
        return Vec::new();
    }
    liveries
        .iter()
        .map(|livery| {
            livery
                .collision_fx
                .iter()
                .take(MAX_NODES)
                .copied()
                .collect()
        })
        .collect()
}

/// Each slot's locators for HD's Cannon craft-hit spark, or none on a title
/// that does not throw one. Same ten-slot cap as [`anchors`]: HD's
/// `Ship_DispatchCollisionFx` reads ten pointers at `craft + 0x79d0`.
pub(super) fn weapon_anchors(
    title: &oag_title::Title,
    liveries: &[oag_livery::Livery],
) -> Vec<Vec<SparkAnchor>> {
    if !throws_weapon_spark(title) {
        return Vec::new();
    }
    liveries
        .iter()
        .map(|livery| {
            livery
                .collision_fx
                .iter()
                .take(MAX_NODES)
                .copied()
                .collect()
        })
        .collect()
}

/// Whether `title`'s Cannon throws [`Trigger::WeaponSpark`] on the craft it
/// hits: its [`oag_title::Trigger::WeaponSpark`] entry. Wipeout HD / Fury's
/// `Cannon_ApplyCraftHit` was read; Omega carries the same strings in its
/// executable but its wiring is unread, so it has no entry.
pub(super) fn throws_weapon_spark(title: &oag_title::Title) -> bool {
    title.effect_on(oag_title::Trigger::WeaponSpark).is_some()
}

/// The world position of the locator nearest `contact`, by squared distance -
/// `Ship_DispatchCollisionFx`'s pick (`FUN_002d91e8` is the squared distance).
pub(super) fn nearest_locator(anchors: &[SparkAnchor], model: Mat4, contact: Vec3) -> Option<Vec3> {
    anchors
        .iter()
        .map(|anchor| model.transform_point3(anchor.position))
        .min_by(|a, b| {
            a.distance_squared(contact)
                .total_cmp(&b.distance_squared(contact))
        })
}

/// `Camera_ArmShake`'s magnitude and duration on a weapon hit, as `Ship_Damage`
/// passes them (`0x3f19999a` twice).
const WEAPON_HIT_SHAKE: HitShake = HitShake {
    amount: 0.6,
    seconds: 0.6,
};

/// The title's and the field's say on a weapon hit's camera shake.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitShakeRules {
    /// [`oag_title::weapons::Weapons::leach_hit_shakes`].
    pub leach_shakes: bool,
    /// Each slot's craft's `camera_shake_multiplier`, `1` where it authors none.
    pub craft_scale: [f32; oag_gameplay::MAX_SHIPS],
}

impl Default for HitShakeRules {
    fn default() -> Self {
        Self {
            leach_shakes: true,
            craft_scale: [1.0; oag_gameplay::MAX_SHIPS],
        }
    }
}

impl HitShakeRules {
    /// `title`'s rule, with the player's file's factor on every slot `others` gives none
    /// (a slot that flies the player's tuning).
    pub(super) fn of(
        title: &oag_title::Title,
        player: &oag_tables::handling::Stats,
        others: &[Option<f32>],
    ) -> Self {
        let player = player.camera_shake_multiplier.unwrap_or(1.0);
        Self {
            leach_shakes: title.weapons.leach_hit_shakes.value,
            craft_scale: std::array::from_fn(|slot| {
                others.get(slot).copied().flatten().unwrap_or(player)
            }),
        }
    }
}

impl HitShakeRules {
    /// The size and length a hit by `weapon` arms off `table`, before the craft's
    /// [`Self::craft_scale`], or `None` for no shake.
    ///
    /// A table that authors shakes answers for the weapons it names; one it leaves out, and every
    /// weapon under a table that authors none, gets the program's literal, and so does a hit whose
    /// weapon is not known. A LeachBeam shakes nothing where the title's program steps over its
    /// kind.
    #[must_use]
    pub fn shake(&self, table: Option<&WeaponStats>, weapon: Option<Weapon>) -> Option<HitShake> {
        if weapon == Some(Weapon::LeachBeam) && !self.leach_shakes {
            return None;
        }
        let authored = weapon.and_then(|weapon| table.and_then(|table| table.hit_shake(weapon)));
        Some(authored.unwrap_or(WEAPON_HIT_SHAKE))
    }
}

/// One hit spark riding its locator.
#[derive(Debug, Clone, Copy)]
struct Riding {
    slot: usize,
    node: usize,
    playing: psys::Playing,
}

/// The hit sparks' own state: per-locator cooldowns, the instances riding the
/// hull, and the picks' generator.
#[derive(Debug, Clone)]
pub(super) struct HitSparks {
    /// Model-space locators per slot - see [`anchors`].
    anchors: Vec<Vec<SparkAnchor>>,
    /// `Ship_DispatchCollisionFx`'s locators per slot - see [`weapon_anchors`]: HD's Cannon-hit
    /// spark and a frictionless record's one-shot ([`crate::floor_sparks`]) pick from them.
    /// Empty on every other title.
    weapon_anchors: Vec<Vec<SparkAnchor>>,
    /// Seconds before each slot's locator may fire again.
    cooldown: [[f32; MAX_NODES]; MAX_SHIPS],
    riding: Vec<Riding>,
    rng: Rng,
    /// How many have started, ever - for tests.
    started: u32,
    /// How many Cannon-hit bursts have started, ever - for tests.
    weapon_started: u32,
    /// How many of [`Self::started`] were a collision cage's contact, ever - for tests.
    cage_started: u32,
    /// Whether a frictionless record throws the no-damage spark ([`Self::with_floor_throws`]).
    floor_throws: bool,
    /// How many frictionless records reached the throw, gated or not, ever - for tests.
    floor_records: u32,
    /// The slot of the latest frictionless record - for tests.
    floor_slot: Option<usize>,
    /// How many of [`Self::started`] were a frictionless record's, ever - for tests.
    floor_started: u32,
}

impl HitSparks {
    pub(super) fn new(anchors: Vec<Vec<SparkAnchor>>) -> Self {
        Self {
            anchors,
            weapon_anchors: Vec::new(),
            cooldown: [[0.0; MAX_NODES]; MAX_SHIPS],
            riding: Vec::new(),
            rng: Rng::new(HIT_SPARKS_SEED),
            started: 0,
            weapon_started: 0,
            cage_started: 0,
            floor_throws: false,
            floor_records: 0,
            floor_slot: None,
            floor_started: 0,
        }
    }

    /// Lets a frictionless record throw the no-damage spark (`Title::floor_contact_sparks`).
    pub(super) fn with_floor_throws(mut self, on: bool) -> Self {
        self.floor_throws = on;
        self
    }

    /// Adds HD's Cannon-hit locators.
    pub(super) fn with_weapon_anchors(mut self, anchors: Vec<Vec<SparkAnchor>>) -> Self {
        self.weapon_anchors = anchors;
        self
    }

    /// `slot`'s locators for `Ship_DispatchCollisionFx`'s dispatch, empty on a title that does
    /// not throw the Cannon's craft-hit spark (see [`weapon_anchors`]).
    pub(super) fn dispatch_anchors(&self, slot: usize) -> &[SparkAnchor] {
        self.weapon_anchors.get(slot).map_or(&[], Vec::as_slice)
    }

    /// How many sparks are still riding their locator.
    #[cfg(test)]
    pub(super) fn riding_len(&self) -> usize {
        self.riding.len()
    }
}

impl Race {
    /// Lands a weapon hit on `slot` without a weapon, for `--force-hit`: the
    /// same calls a real one makes, on the shield the craft has now. A running
    /// Shield swallows it, so the shell flashes and no sparks are thrown. A
    /// verification aid and nothing else.
    pub fn force_weapon_hit(&mut self, slot: usize) {
        let shielded = self
            .core
            .sim
            .world
            .ships
            .get(slot)
            .is_some_and(|ship| ship.physics.shield_pickup_timer > 0.0);
        if shielded {
            self.shield_hit(slot);
            return;
        }
        let mut hits = [oag_weapons::projectile::WeaponHit::default(); MAX_SHIPS];
        if let Some(hit) = hits.get_mut(slot) {
            hit.landed = true;
        }
        self.core.lending_cues(|core, cues| {
            crate::stage::stage!(self).throw_hit_sparks(core, cues, &hits, false)
        });
    }

    /// A posed capture's recorded contact sparks: each seed's locator fired `age` seconds before
    /// the frame and the stage run on to it, the hull flying on a straight path at its captured
    /// velocity (`velocities`, slot order) that ends on the pose it holds now - the way
    /// [`Self::warm_up_field`] lays an exhaust trail. A capture runs no tick, so a spark the
    /// original threw a few ticks before its frame would otherwise not exist. Only the effect
    /// stage and the sparks' own gates move; no craft, physics or cue state is touched beyond the
    /// `.COLLISIONS` cue the fire raises. **Chosen, not measured:** the straight path (the
    /// original's hull curved) and each seed's severity when it is not read.
    pub fn warm_up_contact_sparks(&mut self, velocities: &[Vec3], seeds: &[ContactSeed]) {
        let dt = self.core.sim.dt;
        let ticks_before = |seed: &ContactSeed| (seed.age / dt).round() as u32;
        let Some(oldest) = seeds.iter().map(ticks_before).max() else {
            return;
        };
        let count = (self.core.sim.world.ship_count as usize).min(velocities.len());
        let at: Vec<Vec3> = (0..count)
            .map(|slot| self.core.sim.world.ships[slot].physics.body.position)
            .collect();
        for behind in (0..=oldest).rev() {
            for slot in 0..count {
                self.core.sim.world.ships[slot].physics.body.position =
                    at[slot] - velocities[slot] * (dt * behind as f32);
            }
            for seed in seeds.iter().filter(|seed| ticks_before(seed) == behind) {
                if seed.slot < count {
                    self.core.lending_cues(|core, cues| {
                        crate::stage::stage!(self).fire_locator(
                            core,
                            cues,
                            seed.slot,
                            seed.node,
                            seed.trigger,
                            seed.severity,
                        )
                    });
                }
            }
            self.view.advance_hit_sparks(&self.core);
            if behind > 0 {
                self.view.advance_stage(dt);
            }
        }
        for (slot, at) in at.into_iter().enumerate() {
            self.core.sim.world.ships[slot].physics.body.position = at;
        }
    }

    /// How many Cannon-hit bursts have ever started, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn weapon_sparks_started_for_tests(&self) -> u32 {
        self.view.hit_sparks.weapon_started
    }

    /// How many sparks a collision cage's contacts have ever started, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn cage_sparks_started_for_tests(&self) -> u32 {
        self.view.hit_sparks.cage_started
    }

    /// How many frictionless records have reached the throw, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn floor_records_thrown_for_tests(&self) -> u32 {
        self.view.hit_sparks.floor_records
    }

    /// The slot of the latest frictionless record, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn floor_record_slot_for_tests(&self) -> Option<usize> {
        self.view.hit_sparks.floor_slot
    }

    /// How many sparks a frictionless record has ever started, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn floor_hit_sparks_started_for_tests(&self) -> u32 {
        self.view.hit_sparks.floor_started
    }

    /// How many hit sparks have ever started, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn hit_sparks_started_for_tests(&self) -> u32 {
        self.view.hit_sparks.started
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// `Ship_Damage`'s weapon branch, for the local player: `Camera_ArmShake(0.6,
    /// 0.6, camera, 1)` (`Ship_Damage` `0x088439ac`, the end of its
    /// `source == 2` block), beside the spark and gated on `+0x368 == 0` like
    /// it. The mode is `1`, [`Side::Elsewhere`]; a table that authors its own
    /// size and length replaces the two literals ([`HitShakeRules::shake`]). Read,
    /// confidence 85. **The game-mode gate** (not mode 2 or 12) is
    /// not applied: neither mode is one this port races in.
    pub(super) fn arm_weapon_hit_shake(
        &mut self,
        core: &SimRace,
        slot: usize,
        weapon: Option<Weapon>,
    ) {
        use oag_render::camera::shake::Side;
        if let Some(HitShake { amount, seconds }) =
            core.sim.hit_shake.shake(core.sim.weapon_stats(), weapon)
            && let Some(fx) = self.seat_contact_mut(core, slot)
        {
            fx.shake
                .arm_with(amount, seconds, Side::Elsewhere, &mut fx.shake_rng);
        }
        self.arm_cockpit_hit(core, slot);
    }

    /// HD's Cannon on a craft: `Cannon_ApplyCraftHit` (`0x0010f730`) calls
    /// `Ship_DispatchCollisionFx(craft, contact, 1)`, which picks the
    /// `Ship Collision Fx` locator nearest the contact (squared distance, ten
    /// at most) and has `ShipCollisionFx_Trigger` kind 1 spawn
    /// [`Trigger::WeaponSpark`] there as a one-shot.
    ///
    /// **Chosen, not measured:** the burst's severity is `1.0` and it takes
    /// the locator's own up axis. The original rolls the spawn matrix by two
    /// random angles (`U(-pi/2, pi/2)` and `U(-pi, pi)`, constants at TOC
    /// `0x008b3f58`) whose axes were not read, and applies no per-locator
    /// cooldown (Pulse's `instance + 100` gate has no counterpart in that
    /// branch). Nothing fires on a hull with no locators.
    pub(super) fn throw_weapon_spark(&mut self, core: &SimRace, slot: usize, contact: Vec3) {
        let Some(anchors) = self.hit_sparks.weapon_anchors.get(slot) else {
            return;
        };
        let ship = &core.sim.world.ships[slot];
        if anchors.is_empty() || !ship.in_world() {
            return;
        }
        let Some(effect) = self.handles.get(Trigger::WeaponSpark).cloned() else {
            return;
        };
        let Some(at) = nearest_locator(anchors, model_matrix_of(ship), contact) else {
            return;
        };
        if self.stage.play(&effect, at, 1.0).is_some() {
            self.hit_sparks.weapon_started += 1;
        }
    }

    /// Counts the cooldowns down and keeps every emitting spark on its
    /// locator, letting go once it stops emitting. Before `Stage::advance`,
    /// like the absorb bursts.
    pub(super) fn advance_hit_sparks(&mut self, core: &SimRace) {
        let dt = core.sim.dt;
        for slot in &mut self.hit_sparks.cooldown {
            for left in slot {
                *left = (*left - dt).max(0.0);
            }
        }
        let mut riding = std::mem::take(&mut self.hit_sparks.riding);
        riding.retain(|spark| {
            let ship = &core.sim.world.ships[spark.slot];
            if !ship.in_world() || !self.stage.is_emitting(spark.playing) {
                self.stage.detach(spark.playing);
                return false;
            }
            let anchor = self.hit_sparks.anchors[spark.slot][spark.node];
            let model = model_matrix_of(ship);
            self.stage
                .follow(spark.playing, model.transform_point3(anchor.position));
            self.stage.orient(
                spark.playing,
                model.transform_vector3(anchor.up).normalize_or(Vec3::Y),
            );
            true
        });
        self.hit_sparks.riding = riding;
    }
}

#[cfg(feature = "view")]
impl Stage<'_> {
    /// `Ship_Damage`'s weapon branch, for every slot `hits` says a hit landed
    /// on this tick. `leach` selects the LeachBeam's variant.
    pub(super) fn throw_hit_sparks(
        &mut self,
        core: &SimRace,
        cues: &mut Vec<oag_gameplay::cue::CueEvent>,
        hits: &[oag_weapons::projectile::WeaponHit],
        leach: bool,
    ) {
        for (slot, hit) in hits.iter().enumerate() {
            if hit.landed {
                self.view.arm_weapon_hit_shake(core, slot, hit.weapon);
                self.throw_hit_spark(core, cues, slot, leach);
                if !leach {
                    self.view.throw_damage_smoke(core, slot);
                } else if self.view.hit_sparks.anchors.is_empty() {
                    self.view.throw_attached_leach_spark(core, slot);
                }
            }
        }
    }

    fn throw_hit_spark(
        &mut self,
        core: &SimRace,
        cues: &mut Vec<oag_gameplay::cue::CueEvent>,
        slot: usize,
        leach: bool,
    ) {
        let nodes = self.view.hit_sparks.anchors.get(slot).map_or(0, Vec::len);
        if nodes == 0 {
            return;
        }
        let trigger = if leach {
            Trigger::LeachHitSpark
        } else {
            Trigger::HitSpark
        };
        let rng = &mut self.view.hit_sparks.rng;
        let first = rng.below(nodes as u32) as usize;
        let second = rng.below(nodes as u32) as usize;
        for node in [Some(first), (second != first).then_some(second)]
            .into_iter()
            .flatten()
        {
            self.fire_locator(core, cues, slot, node, trigger, HIT_SPARK_SEVERITY);
        }
    }

    /// A craft-to-craft or cage contact on `slot` at `point`, impulse magnitude `impulse`:
    /// `FUN_088418e0`'s contact-ring loop reaching `Ship_DispatchCollisionFx`
    /// (`0x0883de90`) with `min(|p| * 0.0125, 1.0)`. It fires the locator nearest `point`,
    /// the damaged variant (a pair contact's friction is `0.02`, a cage contact's is
    /// positive, so `damaged` holds), with `ShipCollisionFx_Trigger`'s `intensity * 2 + 0.4`.
    /// The locator's own 0.8 s gate is the one a weapon hit shares, so the same call also
    /// raises the `.COLLISIONS` cue.
    ///
    /// **Nothing for a shielded craft** (the loop's `craft + 0x1b8 & 0x10` branch skips the
    /// dispatch, `0x0884255c`). **No distance gate:** the loop tests a value in `(0, 10000)` at
    /// `0x08842614`-`0x0884262c` that `contact-response.md` read as a camera distance, but the
    /// live read of `talons-boost` found the nearest-the-camera craft's locators quiet and a
    /// craft 291 units off with a fresh stamp, so no range from the seat is applied here (the
    /// value is two quads' dot product, not identified).
    pub(super) fn throw_contact_spark(
        &mut self,
        core: &SimRace,
        cues: &mut Vec<oag_gameplay::cue::CueEvent>,
        slot: usize,
        point: Vec3,
        impulse: f32,
        damaged: bool,
    ) {
        let ship = &core.sim.world.ships[slot];
        if !ship.in_world() || ship.physics.shield_pickup_timer > 0.0 {
            return;
        }
        let Some(anchors) = self.view.hit_sparks.anchors.get(slot) else {
            return;
        };
        let model = model_matrix_of(ship);
        let Some(node) = anchors
            .iter()
            .map(|anchor| model.transform_point3(anchor.position))
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                a.distance_squared(point)
                    .total_cmp(&b.distance_squared(point))
            })
            .map(|(node, _)| node)
        else {
            return;
        };
        let severity = spark_severity(damaged, impulse);
        let trigger = if damaged {
            Trigger::HitSpark
        } else {
            Trigger::CollisionSparkNoDamage
        };
        self.fire_locator(core, cues, slot, node, trigger, severity);
    }

    /// The collision cage's contacts on `slot` this tick, each through the same ring-loop dispatch
    /// ([`Self::throw_contact_spark`]) with `damaged` clear: the cage's record carries friction `0`.
    /// Nothing is lost to a shield (the loop's shield branch precedes the dispatch) and nothing is
    /// charged: the damage call is the friction test's.
    pub(super) fn throw_cage_sparks(
        &mut self,
        core: &SimRace,
        cues: &mut Vec<oag_gameplay::cue::CueEvent>,
        slot: usize,
        response: &oag_physics::cage::CageResponse,
    ) {
        if !self.draws() {
            return;
        }
        let before = self.view.hit_sparks.started;
        for contact in &response.resolved[..response.contacts as usize] {
            self.throw_contact_spark(core, cues, slot, contact.point, contact.impulse, false);
        }
        self.view.hit_sparks.cage_started += self.view.hit_sparks.started - before;
    }

    /// The frictionless records (`Floor`, `Mag Floor`) of `slot`'s wall pass this tick, each through
    /// the ring loop's dispatch ([`Self::throw_contact_spark`]) with `damaged` clear: their
    /// combined friction is `0.0` (`contact-response.md`, "A hard landing does not fire it").
    /// Nothing moves: the records are already resolved.
    pub(super) fn throw_floor_sparks(
        &mut self,
        core: &SimRace,
        cues: &mut Vec<oag_gameplay::cue::CueEvent>,
        slot: usize,
        wall: &oag_physics::wall::WallResponse,
    ) {
        if !self.draws() || !self.view.hit_sparks.floor_throws {
            return;
        }
        let records = (wall.floor_contacts as usize).min(wall.frictionless.len());
        let before = self.view.hit_sparks.started;
        for record in &wall.frictionless[..records] {
            self.view.hit_sparks.floor_records += 1;
            self.view.hit_sparks.floor_slot = Some(slot);
            self.throw_contact_spark(core, cues, slot, record.point, record.impulse, false);
        }
        self.view.hit_sparks.floor_started += self.view.hit_sparks.started - before;
    }

    /// `ShipCollisionFx_Trigger` on one locator: the locator's 0.8 s gate (`instance + 100`)
    /// opens the cue and the spark together, so the sound plays whether or not the spark's
    /// particle file loaded.
    fn fire_locator(
        &mut self,
        core: &SimRace,
        cues: &mut Vec<oag_gameplay::cue::CueEvent>,
        slot: usize,
        node: usize,
        trigger: Trigger,
        severity: f32,
    ) {
        let effect = self.view.handles.get(trigger).cloned();
        let sparks = &mut self.view.hit_sparks;
        if sparks.cooldown[slot][node] > 0.0 {
            return;
        }
        sparks.cooldown[slot][node] = oag_gameplay::cue::COLLISION_COOLDOWN;
        if self.draws() && core.sim.contact_cues == oag_title::contact_cue::ContactCues::Rearmed {
            cues.push(oag_gameplay::cue::CueEvent::new(
                oag_gameplay::cue::Cue::Collision,
                slot,
            ));
        }
        let Some(effect) = effect else {
            return;
        };
        let anchor = self.view.hit_sparks.anchors[slot][node];
        let model = model_matrix_of(&core.sim.world.ships[slot]);
        let at = model.transform_point3(anchor.position);
        let up = model.transform_vector3(anchor.up).normalize_or(Vec3::Y);
        let Some(playing) = self.view.stage.play_riding(&effect, at, severity) else {
            return;
        };
        self.view.stage.orient(playing, up);
        let sparks = &mut self.view.hit_sparks;
        sparks.riding.push(Riding {
            slot,
            node,
            playing,
        });
        sparks.started += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_severity_is_the_trigger_law_at_full_intensity() {
        assert!((HIT_SPARK_SEVERITY - 2.4).abs() < 1e-6);
    }
}
