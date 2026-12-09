//! When a driver pulls the trigger, and which way the weapon points.
//!
//! Split out of `driver.rs` for `scripts/check-file-size.py`; everything here
//! is a *decision to spend a pickup*.
//!
//! # Two weapons, two directions, and the pair must not be confused
//!
//! [`Driver::wants_to_fire`] is for weapons leaving the **nose**,
//! [`Driver::wants_to_drop`] for those leaving the **tail** (the Mine and, when
//! it lands, the Bomb). They read different halves of [`crate::Field`] and
//! neither falls back to the other: a driver reeling somebody in has a rival
//! *ahead* and nobody behind, and a cluster laid then goes where there is
//! nobody to hit. Pinned by `a_driver_does_not_lay_mines_at_a_craft_ahead` and
//! its mirror (the forward gate rejects a craft astern only through the cone,
//! `Rival::cos_bearing` being `-1.0`, so the mirror test states it).
//!
//! **Both functions are ours.** `WeaponAi_Update` (`0x08851550`) decides this
//! in the original; its forward-weapon fire law is ported as
//! [`crate::weapon_ai`] and fires for the original's driver, so
//! [`Driver::wants_to_fire`] is this driver's own law, and the fallback for a
//! race without `WeaponAIstats.xml` (ADR-0110). See
//! `docs/ghidra/functions/psp-pulse-usa/weapon-ai.md`. The two share one noise
//! stream, trigger rate and personality term, so a pilot that shoots readily
//! also lays mines readily.

use super::{Context, Driver, TRIGGER_RATE, WEAPON_STREAM};
#[cfg(doc)]
use crate::Tuning;
use crate::noise::roll;

/// How close is too close: `oag_weapons::projectile::blast` damages
/// **every** craft in radius, the firer included.
const WEAPON_MIN_RANGE: f32 = 20.0;

/// How close a rival behind has to be before laying mines is worth it.
///
/// **Ours, the mirror of [`Tuning::weapon_range`]**: a mine is not aimed, so the cone,
/// curvature and minimum-range gates do not transfer, and a mine laid with
/// somebody on your tail works. Shorter than the forward range because a
/// cluster covers about sixty units and stays put: a rival two hundred back
/// has time to go round it.
const MINE_RANGE: f32 = 120.0;

/// How a forward weapon reaches its target, which decides which of
/// [`Driver::wants_to_fire_as`]'s aim gates it needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flight {
    /// Leaves the nose in a straight line (a Rocket, a Plasma bolt): range, cone and a
    /// straight road between.
    Straight,
    /// Steers itself onto the target (a homing Missile, a LeachBeam's lock): range and
    /// cone, round a bend too.
    Guided,
    /// Rolls along the road to whoever is on it (the Quake): range alone.
    Road,
}

/// What a held weapon waits for before it is used, which sets how long
/// [`Driver::absorbs_stale`] lets it wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Patience {
    /// A rival in its sights, behind it, or a threat: everything but a boost.
    Shot,
    /// A straight it can afford to boost down (the Turbo).
    Straight,
}

impl Driver {
    /// Whether this driver would put a forward weapon in the air this tick, and
    /// at whom. The target slot comes back although a Rocket is unguided,
    /// because the *decision* is worth testing and a guided weapon will want it.
    ///
    /// Six gates:
    ///
    /// 1. There is a craft ahead.
    /// 2. It is inside [`Tuning::weapon_range`] and outside [`WEAPON_MIN_RANGE`].
    /// 3. It is inside [`Tuning::weapon_cone`], by [`Rival::cos_bearing`].
    /// 4. **The road between is straight enough**: under
    ///    [`Tuning::weapon_curvature`], by the `max_curvature` the Turbo gate
    ///    uses.
    /// 5. **Led**, for a straight shot the caller measured
    ///    ([`crate::Field::armed`]): the rival will be within a few units of the nose
    ///    when the shot gets there (`aim.rs`, `Driver::leads`).
    /// 6. The trigger roll ([`TRIGGER_RATE`], a rate not a probability).
    ///
    /// **The roll does not touch the world's generator**: it is
    /// `noise::roll(seed, phase, WEAPON_STREAM)`, a pure function of this
    /// driver's seed and tick count (see `Personality::from_pilot`), or *which
    /// craft shoots* would depend on how many pickups had been handed out.
    #[must_use]
    pub fn wants_to_fire(&self, ctx: &Context<'_>) -> Option<u8> {
        self.wants_to_fire_as(ctx, Flight::Straight)
    }

    /// [`Self::wants_to_fire`] for a weapon flying as `flight`: a guided shot skips the
    /// straight-road gate, a road-following one the cone too.
    #[must_use]
    pub fn wants_to_fire_as(&self, ctx: &Context<'_>, flight: Flight) -> Option<u8> {
        let personality = self.personality(ctx.pilot);
        if personality.trigger <= 0.0 {
            return None;
        }
        let target = self.aimable(ctx, WEAPON_MIN_RANGE, flight)?;
        if flight == Flight::Straight && !Self::leads(ctx, &target) {
            return None;
        }
        let appetite = personality.trigger * (1.0 + self.provoked());
        if roll(self.seed, self.phase, WEAPON_STREAM) >= appetite * TRIGGER_RATE {
            return None;
        }
        Some(target.slot)
    }

    /// Whether this driver is holding the trigger down on a **continuously
    /// fired** weapon right now (the Cannon, so far).
    ///
    /// **Chosen, not measured. No confidence score.** The original decides this
    /// with an *uninitialised* byte: `Cannon_UpdateReload` gates on the fire-held
    /// flag of the firing craft's control record, for an opponent `Ai + 0x1e`,
    /// which nothing in the image writes, in an object that is never
    /// zero-filled (`docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`).
    /// There is no design to be faithful to, and opponent behaviour is a design
    /// axis: **tuned for a good race, not for the heap.**
    ///
    /// A Cannon empties thirty rounds in a second and a half, so held down
    /// unconditionally it sprays an empty track the instant the pickup lands.
    /// This holds the trigger **only while somebody in front is worth hitting**,
    /// by [`Self::wants_to_fire`]'s aiming gates, so the rounds are spent where
    /// they make the race harder. Two differences from `wants_to_fire`:
    ///
    /// - **No trigger roll**: that is a delay before a single shot, and against
    ///   a per-tick reload countdown it would throttle the fire *rate* to a
    ///   twentieth of the authored one. The cadence is the disc's; only the
    ///   decision to hold is ours.
    /// - **No minimum range**: a Cannon round has no blast to catch the firer.
    #[must_use]
    pub fn holds_fire(&self, ctx: &Context<'_>) -> bool {
        if self.personality(ctx.pilot).trigger <= 0.0 {
            return false;
        }
        self.aimable(ctx, 0.0, Flight::Straight)
            .is_some_and(|target| Self::leads(ctx, &target))
    }

    /// The rival ahead this driver could aim a forward weapon flying as `flight` at:
    /// noticed and in range; inside the cone unless it rolls along the road; with
    /// straight enough road between only if it flies straight.
    ///
    /// **Noticed, not measured**: a driver cannot shoot at a craft it has not
    /// seen yet ([`Reflex`]; the clock advances in [`Self::drive`]).
    pub(super) fn aimable(
        &self,
        ctx: &Context<'_>,
        min_range: f32,
        flight: Flight,
    ) -> Option<crate::Rival> {
        let target = self.reflex.filter(ctx.field).ahead?;
        if target.range <= min_range || target.range > ctx.tuning.weapon_range {
            return None;
        }
        if flight == Flight::Road {
            return Some(target);
        }
        if target.cos_bearing < ctx.tuning.weapon_cone {
            return None;
        }
        if flight == Flight::Guided {
            return Some(target);
        }
        let look = ctx.tuning.look_min + ctx.tuning.look_speed * target.range;
        let span = super::curvature_span(ctx.tuning, look);
        if ctx.line.max_curvature_stepped(
            self.index as usize,
            target.range,
            super::pace::curvature_chord(ctx.tuning, span),
            span,
        ) > ctx.tuning.weapon_curvature
        {
            return None;
        }
        Some(target)
    }

    /// Whether this driver wants to lay a cluster of mines right now.
    ///
    /// **Nothing about *when* an opponent drops mines is recovered**:
    /// `WeaponAi_Update` decides it and only its *table* has been read
    /// (`ai-stats.md`). So this is the forward weapon's rule minus the parts
    /// that do not apply:
    ///
    /// 1. Somebody **behind**, noticed ([`Reflex`]) rather than merely present.
    /// 2. That rival is inside [`MINE_RANGE`].
    /// 3. The trigger roll, off [`WEAPON_STREAM`] and [`TRIGGER_RATE`], scaled
    ///    by the same personality and provocation.
    ///
    /// **No cone, curvature or minimum range**, each absence the point: a mine
    /// is dropped not aimed, a corner is a *reason* to lay them, and a rival
    /// close enough to touch is the best moment. A driver just passed drops more
    /// readily, as `provoked` does for shooting. Returns the rival's slot like
    /// [`Self::wants_to_fire`], though a mine has no target.
    #[must_use]
    pub fn wants_to_drop(&self, ctx: &Context<'_>) -> Option<u8> {
        let personality = self.personality(ctx.pilot);
        if personality.trigger <= 0.0 {
            return None;
        }
        let rival = self.reflex.filter(ctx.field).behind?;
        if rival.range > MINE_RANGE {
            return None;
        }
        let appetite = personality.trigger * (1.0 + self.provoked());
        if roll(self.seed, self.phase, WEAPON_STREAM) >= appetite * TRIGGER_RATE {
            return None;
        }
        Some(rival.slot)
    }

    /// Whether to absorb a weapon this driver has held `held_ticks` without using it,
    /// waiting for what `patience` names, with the next armed weapon pad `pad_ahead`
    /// units ahead along the line (`None` past [`Tuning::stale_absorb_reach`] or with
    /// none armed).
    ///
    /// **Ours**, for [`crate::Tuning`]'s own fire rule: a craft holding a weapon its gates
    /// keep declining crosses every pad with a full slot and takes nothing. Absorbing just
    /// before a pad turns the weapon into energy and the pad into the next pickup. Both
    /// gates: held past [`Tuning::stale_absorb_ticks`] (a boost:
    /// [`Tuning::stale_absorb_straight_ticks`]), and a pad to take next, so a weapon is
    /// never thrown away on a stretch with nothing to replace it.
    #[must_use]
    pub fn absorbs_stale(
        &self,
        ctx: &Context<'_>,
        held_ticks: u32,
        patience: Patience,
        pad_ahead: Option<f32>,
    ) -> bool {
        let stale = match patience {
            Patience::Shot => ctx.tuning.stale_absorb_ticks,
            Patience::Straight => ctx.tuning.stale_absorb_straight_ticks,
        };
        held_ticks >= stale
            && pad_ahead.is_some_and(|distance| distance < ctx.tuning.stale_absorb_reach)
    }

    /// Whether to put a held Shield up now, with the nearest threat `threat` units
    /// away: a shot closing on the craft, a charge it is about to trip, a beam
    /// fastened to it. The caller measures it; this crate does not know what a weapon
    /// is.
    ///
    /// **Ours.** A Shield raised with nothing coming is wasted; one held until
    /// something is is what a player does. A Shield held with no threat at all is
    /// still spent: [`Self::absorbs_stale`] trades it at the next pad.
    #[must_use]
    pub fn raises_shield(&self, ctx: &Context<'_>, threat: Option<f32>) -> bool {
        threat.is_some_and(|distance| distance < ctx.tuning.shield_threat_range)
    }
}
