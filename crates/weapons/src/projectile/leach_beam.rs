//! The LeachBeam: a link held open between two craft, draining one into the other.
//!
//! Nothing here flies. Like [`super::quake`], it has no entry in
//! [`super::Projectiles`]: `Weapon_FireLeachBeam` (`0x08866658`) spawns no body, it
//! resolves a link to a craft the Missile's lock picked and transfers energy each
//! tick. See `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`;
//! the instances live in `oag_gameplay::World::leach_beams`, at most [`POOL_SIZE`].
//!
//! # What is recovered and what is ours
//!
//! **Recovered.**
//!
//! - A whole-race limit: `Weapon_FireLeachBeam`'s `if (pool->live != 0) return;` on a
//!   world cursor (one beam on Pulse and HD; eight on 2048 and Omega). A press at the
//!   limit spends the pickup and fires nothing.
//! - Firing without a lock does nothing: `LeachBeam_InitUnlocked` (`0x08872da8`)
//!   builds `kind = 2` targeting the shooter, and `LeachBeam_UpdatePool`
//!   (`0x08866b08`) gives it no distance test, drain or damage, only expiry at
//!   [`UNLOCKED_FIZZLE_SECONDS`]. The pickup is spent and a cue plays.
//! - The transfer: `LeachBeam_Drain` (`0x08866804`), `LeachBeam_DrainRate`
//!   (`0x08872edc`), `LeachBeam_RepairRate` (`0x08872f18`): the victim's
//!   [`LeachBeamStats::damage`] out and the shooter's [`LeachBeamStats::repair`]
//!   in each tick, each times [`LeachBeamStats::energy_multiplier`] on its own
//!   first tick.
//! - Both accumulators' consumers: `Ship_ApplyPendingWeaponDamage` (`0x0883f13c`)
//!   through `Ship_Damage`, `Ship_ApplyPendingWeaponRepair` (`0x0883f228`) through
//!   `Ship_AddShield` (`0x0883ddc8`).
//! - The lifetime [`LeachBeamStats::active_time`], from `LeachBeam_Advance`
//!   (`0x08873fa0`).
//! - Disconnect: past [`LeachBeamStats::range`], or against an invulnerable or
//!   shielded target, the link is marked disconnected and
//!   `LeachBeam_LingerExpired` (`0x088730a4`) retires it
//!   [`DISCONNECT_LINGER_SECONDS`] later.
//! - A shielded shooter suppresses both halves: `LeachBeam_Drain`'s first line.
//!
//! **Ours.**
//!
//! - **The drain runs every tick the link holds. Chosen, not measured.** The
//!   original gates each tick on `LeachBeam_PulseStrength` (`0x08873020`) being
//!   positive (ramps `0.0` to `2.0` over the second after each re-arm, zero on the
//!   re-arm tick), re-armed on the ribbon cursor's first wrap once a second has
//!   passed (1.17 s apart in play), so it stops draining up to `segment_count`
//!   ticks each second. That needs the ribbon cursor, which is render-side
//!   (`oag_fx::beam::Ribbon`). This build transfers slightly more per second.
//! - [`LeachBeamStats::slow_ship_factor`] is spent as the original does:
//!   `LeachBeam_Drain` copies it to the victim and `Ship_ApplyPendingWeaponDamage`
//!   writes it to `+0x31c`, the one-shot thrust scale `Ship_UpdateEngine` reads.
//!   [`Beam::drain`] arms `oag_gameplay::Ship::pending_thrust_scale` on each
//!   unabsorbed drain of a racing victim; the composition root hands it to
//!   `oag_physics::Environment::thrust_scale` next step. Not a slowdown timer
//!   (see `oag_physics::slowdown`). One tick of latency at each end is the
//!   recovered ordering.
//! - Per-tick, not per-second: neither rate function nor `LeachBeam_Drain` scales
//!   by `dt`, so the original is frame-rate dependent and this build is tied to
//!   60 Hz (`docs/architecture/adr/0007-fixed-timestep-vs-original.md`).

use crate::{Craft, MAX_SHIPS};
use oag_physics::damage::CraftState;
use oag_tables::weapons::LeachBeamStats;

/// Seconds a beam fired with no lock lasts before it gives up.
///
/// **Recovered, confidence 78.** `LeachBeam_UnlockedExpired` (`0x08873068`) is
/// `return 0.75 < instance->age;` on the `kind == 2` arm. A fixed engine literal,
/// not [`LeachBeamStats::active_time`], which governs a locked beam.
pub const UNLOCKED_FIZZLE_SECONDS: f32 = 0.75;

/// Seconds a disconnected beam lingers before the pool retires it.
///
/// **Recovered, confidence 80.** `LeachBeam_LingerExpired` (`0x088730a4`) is
/// `return instance->disconnected_at + 0.5 < instance->age;`, so the visual can
/// fade instead of vanishing.
pub const DISCONNECT_LINGER_SECONDS: f32 = 0.5;

/// What a fired beam is: locked onto somebody, or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `LeachBeam_InitLocked`'s `kind = 1`: a real link to another craft.
    Locked,
    /// `LeachBeam_InitUnlocked`'s `kind = 2`: no target, does nothing; see
    /// [`UNLOCKED_FIZZLE_SECONDS`].
    Unlocked,
}

/// What a running Shield does to a beam.
///
/// 2048's executable branches on `GameMode_IsHdLineage`, and its own events raise the firer's
/// Shield with the beam, so there a Shield cannot be what stops it
/// (`docs/ghidra/functions/vita-2048-eu-v104/shield.md`, "The beam under its own Shield").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShieldLaw {
    /// The target's breaks the link, and the firer's stops the drain.
    EndsLink,
    /// The target's stops the drain while the link holds, and the firer's does nothing.
    HoldsLink,
}

/// How many LeachBeams a race can hold at once at most: the pool 2048 and Omega
/// measure (`LeachBeamManager_Update`'s eight entries, confidence 85). The
/// per-title limit (`oag_title::weapons::Weapons::leach_beams`) is at or under it.
pub const POOL_SIZE: usize = 8;

/// One LeachBeam in flight, an entry of `oag_gameplay::World::leach_beams`
/// (`Weapon_FireLeachBeam`'s pool), so a beam is not a [`super::Projectiles`]
/// slot, as for [`super::quake::Wave`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beam {
    /// Which ship slot fired it.
    pub owner: u8,
    /// Which ship slot it is fastened to. On [`Kind::Unlocked`] it is
    /// [`Self::owner`], as `LeachBeam_InitUnlocked` targets the shooter.
    pub target: u8,
    /// Locked onto a craft, or fired at nothing.
    pub kind: Kind,
    /// Seconds since it was fired: the original's `instance+0x134`.
    pub age: f32,
    /// The age at which the link broke, or `None`. The original's `instance+0x148`
    /// from `LeachBeam_MarkDisconnected` (`0x08873090`) plus a flag at `+0x144`,
    /// which one `Option` replaces.
    pub disconnected_at: Option<f32>,
    /// Whether the victim's half still owes its one-shot
    /// [`LeachBeamStats::energy_multiplier`]: the original's `instance+0x58`.
    pub first_drain: bool,
    /// The same for the shooter's half, a separate byte (`instance+0x59`).
    pub first_repair: bool,
    /// [`LeachBeamStats::damage`], copied at launch (as [`super::quake::Wave`]
    /// does) so a `Beam` can be built in a test without a disc.
    pub damage: f32,
    /// [`LeachBeamStats::repair`], copied at launch.
    pub repair: f32,
    /// [`LeachBeamStats::range`], copied at launch.
    pub range: f32,
    /// [`LeachBeamStats::active_time`], copied at launch.
    pub active_time: f32,
    /// [`LeachBeamStats::energy_multiplier`], copied at launch.
    pub energy_multiplier: f32,
    /// [`LeachBeamStats::slow_ship_factor`], copied at launch: the one-shot
    /// thrust scale [`Self::drain`] arms on the victim each tick it lands.
    pub slow_ship_factor: f32,
    /// HD's drain trip: seconds since the last arrival, or `None` for Pulse's
    /// drain every tick. See [`trip`] and [`Self::per_trip`].
    pub trip: Option<f32>,
}

/// Wipeout HD's LeachBeam drain cadence: one transfer per ball trip, not one
/// per tick.
///
/// Read off `EBOOT.elf` (`docs/ghidra/functions/ps3-hdfury-eu/weapons.md`,
/// confidence 80). `LeachBall_Advance` (`0x00114c78`) adds `dt` to its
/// accumulator and wraps it against [`period`]; it returns `10 * wraps`, which
/// `LeachBeam_Update` stores at `beam+0xc938`, and
/// `LeachBeamManager_Update_q` (`0x0013d7a8`) runs the transfer only while that
/// is above zero. So `damage` and `repair` (times `energy_multiplier` on the
/// first) move once a trip. HD's pending damage reaches the shield unscaled
/// (`Ship_ApplyPendingDamage_q`, `0x000e8de0`).
pub mod trip {
    /// Track gap at or under which a trip takes [`PERIOD_MIN_SECONDS`]
    /// (`DAT_008a9c88`). The length the period reads is the [`gap`] between
    /// the two craft along the course, not the beam's drawn length.
    pub const PERIOD_MIN_LENGTH: f32 = 20.0;
    /// Track gap at or over which a trip takes [`PERIOD_MAX_SECONDS`]
    /// (`DAT_008a9c8c`).
    pub const PERIOD_MAX_LENGTH: f32 = 100.0;
    /// The shortest trip, seconds (`DAT_008a9c80`).
    pub const PERIOD_MIN_SECONDS: f32 = 0.3;
    /// The longest trip, seconds (`DAT_008a9c90`).
    pub const PERIOD_MAX_SECONDS: f32 = 1.0;
    /// The beam's age at which the ball starts its trips: `LeachBall_Advance`
    /// runs only in `LeachBeam_Update`'s state 4, entered after the 0.4 s ball
    /// flight (state 2, `2.5 * clock`, TOC `-0x22c8`) and the 0.3 s reveal
    /// (state 3, `3.3333 * clock`, TOC `-0x22c0`). Live, the ball's clock read
    /// 0.2 after one 0.3 s wrap at 0.5 s into state 4
    /// (`docs/ghidra/functions/ps3-hdfury-eu/weapons.md`, "The ball rides the
    /// strip").
    pub const HELD_AFTER_SECONDS: f32 = 0.7;

    /// The signed distance along the course from the shooter to the target,
    /// folded into half a lap either way: `0x000d0398`, which `BeamPath_Rebuild`
    /// stores at `strip + 0x140` and `LeachBall_Advance` reads as its length
    /// (`docs/ghidra/functions/ps3-hdfury-eu/weapons.md`, "The ball rides the
    /// strip"; live, the stored gap equals the two craft's `+0x7010` difference).
    /// A craft not yet located gives the course length, as the original's
    /// does, so the trip takes its longest period.
    #[must_use]
    pub fn gap(shooter: Option<f32>, target: Option<f32>, course_length: f32) -> f32 {
        let (Some(shooter), Some(target)) = (shooter, target) else {
            return course_length;
        };
        let mut gap = target - shooter;
        if course_length > 0.0 {
            let half = course_length * 0.5;
            while gap > half {
                gap -= course_length;
            }
            while gap < -half {
                gap += course_length;
            }
        }
        gap
    }

    /// `LeachBall_Advance`'s remap: `|length|` clamped to
    /// `[PERIOD_MIN_LENGTH, PERIOD_MAX_LENGTH]` and mapped linearly onto
    /// `[PERIOD_MIN_SECONDS, PERIOD_MAX_SECONDS]`.
    #[must_use]
    pub fn period(length: f32) -> f32 {
        let t = ((length.abs() - PERIOD_MIN_LENGTH) / (PERIOD_MAX_LENGTH - PERIOD_MIN_LENGTH))
            .clamp(0.0, 1.0);
        PERIOD_MIN_SECONDS + t * (PERIOD_MAX_SECONDS - PERIOD_MIN_SECONDS)
    }

    /// Advances `elapsed` by `dt` and wraps it against [`period`]; returns
    /// whether the ball arrived this tick. One wrap at most: at 60 Hz a tick is
    /// under a fifth of the shortest period, and the original transfers once
    /// per call whatever the count.
    pub fn advance(elapsed: &mut f32, dt: f32, length: f32) -> bool {
        *elapsed += dt;
        let period = period(length);
        if *elapsed >= period {
            *elapsed -= period;
            true
        } else {
            false
        }
    }
}

/// What one tick of a beam did, for the composition root to draw and play: a
/// per-tick output, never state (`docs/architecture/adr/0018-audio-mixer-architecture.md`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Report {
    /// The link transferred energy this tick.
    pub drained: bool,
    /// The link broke this tick, having held at least one tick.
    pub disconnected: bool,
    /// The beam retired this tick; its `oag_gameplay::World::leach_beams` entry is now `None`.
    pub retired: bool,
    /// A hit landed on a target whose Shield pickup swallowed it: the only thing
    /// that makes the shell react. The same out-parameter shape as
    /// [`super::blast::blast`], narrowed to the one victim.
    pub absorbed: bool,
    /// A drain got through, see [`super::WeaponHit::landed`]. The LeachBeam is
    /// `craft+0x138 == 7`, the one weapon throwing
    /// `WO_SHIP_SPARK_DAMAGE_LEACHBEAM` instead of `WO_SHIP_COLL_SPARK_DAMAGE`.
    pub landed: bool,
    /// What the drain asked of the target, see [`super::WeaponHit::amount`].
    pub asked: f32,
}

impl Beam {
    /// A beam fired with a lock, onto `target`.
    #[must_use]
    pub fn locked(owner: u8, target: u8, stats: &LeachBeamStats) -> Self {
        Self {
            owner,
            target,
            kind: Kind::Locked,
            age: 0.0,
            disconnected_at: None,
            first_drain: true,
            first_repair: true,
            damage: stats.damage,
            repair: stats.repair,
            range: stats.range,
            active_time: stats.active_time,
            energy_multiplier: stats.energy_multiplier,
            slow_ship_factor: stats.slow_ship_factor,
            trip: None,
        }
    }

    /// This beam on HD's cadence: a transfer per ball trip ([`trip`]), the
    /// accumulator starting at zero when it locks.
    #[must_use]
    pub fn per_trip(self) -> Self {
        Self {
            trip: Some(0.0),
            ..self
        }
    }

    /// A beam fired with no lock: does nothing and expires. Kept because
    /// `Weapon_FireLeachBeam` branches on the lock after claiming the pool slot
    /// and clearing the fire bit, so the pickup is spent either way.
    #[must_use]
    pub fn unlocked(owner: u8, stats: &LeachBeamStats) -> Self {
        Self {
            kind: Kind::Unlocked,
            ..Self::locked(owner, owner, stats)
        }
    }

    /// Whether this beam is still transferring, as of its current age.
    #[must_use]
    pub fn connected(&self) -> bool {
        self.kind == Kind::Locked && self.disconnected_at.is_none()
    }

    /// One tick: age the beam, test the link, move the energy, say whether it is
    /// finished.
    ///
    /// Returns `true`-style via [`Report::retired`] when the caller should set
    /// its `oag_gameplay::World::leach_beams` entry to `None`. The order is
    /// `LeachBeam_UpdatePool`'s: age, link test, drain, retire.
    pub fn advance<S: Craft>(
        &mut self,
        ships: &mut [S; MAX_SHIPS],
        ship_count: u8,
        rules: oag_physics::DamageRules,
        course_length: f32,
        dt: f32,
        shields: ShieldLaw,
    ) -> Report {
        let mut report = Report::default();
        let held_before = self.age >= trip::HELD_AFTER_SECONDS;
        self.age += dt;

        if self.kind == Kind::Unlocked {
            report.retired = self.age >= UNLOCKED_FIZZLE_SECONDS;
            return report;
        }

        if let Some(broken_at) = self.disconnected_at {
            report.retired = self.age >= broken_at + DISCONNECT_LINGER_SECONDS;
            report.absorbed = !report.retired && self.shell_swallows(ships, ship_count);
            return report;
        }

        if self.link_broken(ships, ship_count, shields) {
            self.disconnected_at = Some(self.age);
            report.disconnected = true;
            report.absorbed = self.shell_swallows(ships, ship_count);
            return report;
        }

        if let Some(elapsed) = self.trip.as_mut() {
            // The ball's clock runs from the first tick the beam starts
            // already held, as state 4's does from the tick after its entry.
            if !held_before {
                return report;
            }
            let length = trip::gap(
                slot(ships, ship_count, self.owner).and_then(Craft::progress),
                slot(ships, ship_count, self.target).and_then(Craft::progress),
                course_length,
            );
            if !trip::advance(elapsed, dt, length) {
                return report;
            }
        }
        let hit = self.drain(ships, rules, shields);
        report.absorbed = hit.absorbed;
        report.landed = hit.landed();
        report.asked = hit.asked;
        report.drained = true;
        report
    }

    /// Whether the link should break this tick, per `LeachBeam_UpdatePool`'s
    /// chain: lifetime out, either craft left the race, the target shielded,
    /// either craft not in `Ship_State` 1 (racing), or further apart than
    /// [`Self::range`]. The original also breaks on a positive `entity+0x120`
    /// leach accumulator; one beam per race means nothing writes it.
    ///
    /// The target's invulnerability bit (`target+0x860 & 0x1000`) is not
    /// reproduced: it is the respawn/rescue state, checked here through
    /// `oag_gameplay::Ship::active` and the craft state.
    fn link_broken<S: Craft>(
        &self,
        ships: &[S; MAX_SHIPS],
        ship_count: u8,
        shields: ShieldLaw,
    ) -> bool {
        if self.age >= self.active_time {
            return true;
        }
        let (Some(owner), Some(target)) = (
            slot(ships, ship_count, self.owner),
            slot(ships, ship_count, self.target),
        ) else {
            return true;
        };
        if !owner.active() || !target.active() {
            return true;
        }
        if shields == ShieldLaw::EndsLink && target.physics().shield_pickup_timer > 0.0 {
            return true;
        }
        // A craft that is exploding, eliminated or waiting to respawn lets go; a
        // broken link never re-forms, so a respawned target is not drained.
        if owner.physics().craft_state != CraftState::Racing
            || target.physics().craft_state != CraftState::Racing
        {
            return true;
        }
        let separation = owner.physics().body.position - target.physics().body.position;
        separation.length() > self.range
    }

    /// Whether the shell of a target that holds a Shield reacts to a link that is
    /// broken or lingering. `LeachBeam_UpdatePool` marks a link disconnected
    /// when the target runs a Shield, then falls through to `LeachBeam_Drain`
    /// on that tick and on every tick of the linger (`LeachBeam_Drain` gates on
    /// the owner's Shield only), so the target's pending damage is posted and
    /// `Ship_ApplyPendingWeaponDamage` answers a running Shield with
    /// `ShipShield_Hit` (`docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`,
    /// "A shielded target's shell under a broken link"). A reaction only: the
    /// drain itself still stops at the break.
    ///
    /// Pulse's every-tick cadence alone; the per-trip beam's linger drain is unread.
    fn shell_swallows<S: Craft>(&self, ships: &[S; MAX_SHIPS], ship_count: u8) -> bool {
        if self.trip.is_some() {
            return false;
        }
        let (Some(owner), Some(target)) = (
            slot(ships, ship_count, self.owner),
            slot(ships, ship_count, self.target),
        ) else {
            return false;
        };
        target.active()
            && target.physics().craft_state == CraftState::Racing
            && target.physics().shield_pickup_timer > 0.0
            && owner.physics().shield_pickup_timer <= 0.0
    }

    /// One tick of the transfer; returns what `Ship_Damage` did to the victim.
    ///
    /// A running Shield suppresses both halves: the shooter's own, as `LeachBeam_Drain`'s first
    /// line does, or the target's under [`ShieldLaw::HoldsLink`].
    fn drain<S: Craft>(
        &mut self,
        ships: &mut [S; MAX_SHIPS],
        rules: oag_physics::DamageRules,
        shields: ShieldLaw,
    ) -> oag_physics::damage::Shield {
        let owner_index = self.owner as usize;
        let target_index = self.target as usize;
        let stopped_by = match shields {
            ShieldLaw::EndsLink => owner_index,
            ShieldLaw::HoldsLink => target_index,
        };
        if ships[stopped_by].physics().shield_pickup_timer > 0.0 {
            return oag_physics::damage::Shield::default();
        }

        let taken = take_once(&mut self.first_drain, self.damage, self.energy_multiplier);
        // The firer's `weapon_damage_multiplier` scales what the victim loses, not what the
        // firer is repaid.
        let loss = taken * ships[owner_index].damage_multiplier();
        let target = &mut ships[target_index];
        let dimensions = target.dimensions();
        let hit = oag_physics::damage::apply_weapon(target.physics_mut(), &dimensions, loss, rules);
        // `Ship_ApplyPendingWeaponDamage`'s `kind == 7` arm: in the no-shield
        // branch, behind `pending > 0` and racing, the victim's `craft+0x31c`
        // takes `slowShipFactor`; see `Ship::pending_thrust_scale`.
        if taken > 0.0
            && !hit.absorbed
            && target.physics().craft_state == oag_physics::damage::CraftState::Racing
        {
            *target.pending_thrust_scale_mut() = self.slow_ship_factor;
        }

        let given = take_once(&mut self.first_repair, self.repair, self.energy_multiplier);
        let owner = &mut ships[owner_index];
        let dimensions = owner.dimensions();
        oag_physics::damage::add(owner.physics_mut(), &dimensions, given);

        hit
    }
}

/// One half's amount for this tick, consuming its own first-tick flag. Both rate
/// functions are this, differing in offset and flag.
fn take_once(first: &mut bool, rate: f32, multiplier: f32) -> f32 {
    if *first {
        *first = false;
        rate * multiplier
    } else {
        rate
    }
}

/// The ship in `index`, or `None` when the slot is past the field.
fn slot<S: Craft>(ships: &[S; MAX_SHIPS], ship_count: u8, index: u8) -> Option<&S> {
    if index >= ship_count {
        return None;
    }
    ships.get(index as usize)
}

#[cfg(test)]
mod tests;
