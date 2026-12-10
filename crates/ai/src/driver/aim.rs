//! Lining up an unguided shot: a driver holding a Rocket, a Plasma bolt or a Cannon
//! steers briefly across the road toward the craft it would shoot, and its trigger waits
//! for a led shot, each as far as that weapon's own [`WeaponAim`] says (by default the
//! Cannon leans and leads, the Rocket only leads, the Plasma does neither;
//! `docs/gameplay/ai.md`, "Per weapon").
//!
//! # Ours, chosen, not measured
//!
//! The original's opponents never steer to aim: `WeaponAi_FindTargetInPath`
//! (`0x08850edc`) predicts whether a craft will cross the shot's path and only
//! decides whether to fire (`docs/ghidra/functions/psp-pulse-usa/weapon-ai.md`).
//! This is our own smarter driving, under the rule that the AI obeys the player's
//! physics: it moves the aim point across the road, as a player leans toward a
//! target, and nothing else. No confidence score.
//!
//! # Only where it costs nothing
//!
//! The target is the one [`Driver::aimable`] already accepts for a straight shot:
//! noticed, in range, in the cone, with straight road between, so the lean
//! happens on a straight and never through a corner. On top of that it stays off
//! while a laid charge is being dodged or a pad pulled for, near a wall the speed
//! plan passed closely, within `RUN_UP_REACH` of a jump's run-up or in the air,
//! and for a craft close enough that leaning at it is a ram; and the road must
//! stay straight a [`RECOVERY`] past the rival, so the craft is back on its line
//! before the next bend or crest. The rival's offset is held a margin
//! inside the corridor so the lean never takes the craft to a wall.
//!
//! # Led, and the trigger waits for it
//!
//! A straight shot gains only 40 to 55 units a second on a craft ahead on Pulse
//! (it leaves at about the firer's own speed and a little more), so it is about a
//! second in flight, and a rival drifting across the road at a typical 7 units a
//! second has moved a lane by then. So the lean aims where the rival will be
//! ([`led_miss`]), and the trigger, a Cannon's held one too, waits until that
//! predicted miss is inside the weapon's [`WeaponAim::lead_miss`] ([`Driver::leads`]). On a seed sweep
//! (`docs/gameplay/ai.md`, "Lining up a shot") a Rocket released with a predicted
//! miss under 3 units came within a hit's distance of its target about three times
//! as often as one over 12; the offset at the release alone separated far less.
//!
//! # Per weapon
//!
//! Every value of the lean and the lead is the held weapon's own
//! ([`crate::Tuning::aim`], [`WeaponAim`]); only [`RECOVERY`], [`MARGIN`] and
//! [`MIN_GAIN`] (track safety and a shot's physics) are shared.
//!
//! # A pull on the final offset, like the pad's
//!
//! [`Driver::drift`] settles on a lateral offset in units; this blends it toward
//! the rival's own offset across the line, the way `toward_pad` blends toward a
//! pad. With nothing to aim at it returns its argument untouched, so a race in
//! which nobody holds one of those weapons computes the bits it always did.

use oag_core::math::Vec3;
use oag_physics::Body;

use super::{Context, Driver, Flight, planned};
use crate::line::{Aim, Frame};
use crate::{Rival, Shot, WeaponAim};

/// How much straight road past the rival a lean needs, in units. **Chosen.**
/// About two seconds at VENOM racing speed to drift back onto the line before
/// the next bend or crest: without it, a lean on the straight before
/// `05_Track`'s dive (line index ~1100-1225) still had the craft off its line at
/// the lip, and craft holding one of the three took three times the rescues
/// (`docs/gameplay/ai.md`, "Lining up a shot").
const RECOVERY: f32 = 250.0;

/// How far toward a corridor edge a lean may reach, as a fraction of the room on
/// that side. **Chosen.** Keeps a craft lined up on a rival hugging the wall off
/// the wall itself.
const MARGIN: f32 = 0.6;

/// A shot gaining less than this on the rival, in units a second, never catches it
/// in time to be worth predicting. **Chosen.**
const MIN_GAIN: f32 = 5.0;

/// Where across this craft's nose `shot` passes `rival`, with the rival holding
/// `aim`'s [`WeaponAim::lead`] share of its drift ([`Rival::drift`]) through the
/// shot's delay and its flight; `None` where the shot would not reach it inside
/// [`WeaponAim::max_flight`] of flight. The shot flies straight
/// along the nose, so the miss is the rival's offset once it gets there. The gap
/// does not change during a Plasma bolt's charge: a rival ahead with
/// [`Rival::closing`] near zero (the median on Pulse) holds it.
#[must_use]
pub(super) fn led_miss(rival: &Rival, shot: Shot, aim: &WeaponAim) -> Option<f32> {
    let ahead = rival.range * rival.cos_bearing;
    let catching = shot.gain + rival.closing;
    if ahead <= 0.0 || catching < MIN_GAIN {
        return None;
    }
    let flight = ahead / catching;
    (flight <= aim.max_flight)
        .then_some(rival.offset + rival.drift * (shot.delay + flight) * aim.lead)
}

impl Driver {
    /// Whether a straight shot at `rival` is worth taking now: its led miss
    /// ([`led_miss`]) is inside the weapon's [`WeaponAim::lead_miss`]. `true` for a craft
    /// the caller hands no shot ([`crate::Field::armed`] `None`), which keeps the trigger
    /// as it was, and once the pickup has been held the weapon's
    /// [`WeaponAim::patience`] (zero for a Plasma bolt by default: a rival's drift does
    /// not hold over the charge and the flight, so gating the press on it held most
    /// bolts unused; the lean lines the release up instead).
    pub(super) fn leads(ctx: &Context<'_>, rival: &Rival) -> bool {
        ctx.field.armed.is_none_or(|shot| {
            let aim = ctx.tuning.aim.of(shot.weapon);
            shot.held >= aim.patience
                || led_miss(rival, shot, aim).is_some_and(|miss| miss.abs() <= aim.lead_miss)
        })
    }

    /// The rival this driver leans toward and the shot it lines up, or `None` where it
    /// does not: every gate in this module's header, and the held weapon's own timing,
    /// range and pull ([`WeaponAim`]).
    pub(super) fn lean_target(&self, ctx: &Context<'_>) -> Option<(Rival, Shot)> {
        let shot = ctx.field.armed?;
        let aim = ctx.tuning.aim.of(shot.weapon);
        if aim.pull <= 0.0
            || (shot.pressed && shot.delay < aim.let_go)
            || (!shot.pressed && shot.held < aim.lean_after)
            || ctx.field.pad.is_some()
            || self.avoidance(ctx.field.hazard) != 0.0
        {
            return None;
        }
        let index = self.index as usize;
        let tight = ctx
            .plan
            .filter(|plan| plan.len() == ctx.line.len())
            .is_some_and(|plan| plan.tight_within(index, planned::TIGHT_REACH));
        if tight
            || ctx.line.takeoff_within(index, planned::RUN_UP_REACH)
            || ctx.line.is_unsupported(index)
        {
            return None;
        }
        let rival = self.aimable(ctx, aim.min_range, Flight::Straight)?;
        if aim.max_range.is_some_and(|max| rival.range > max) {
            return None;
        }
        // The fire gate wants straight road to the rival; the lean wants it on
        // past, so the craft is back on its line before the next bend or crest.
        let tuning = ctx.tuning;
        let span = super::curvature_span(tuning, tuning.look_min + tuning.look_speed * rival.range);
        let chord = super::pace::curvature_chord(tuning, span);
        let reach = rival.range + RECOVERY;
        if ctx.line.max_curvature_stepped(index, reach, chord, span) > tuning.weapon_curvature {
            return None;
        }
        Some((rival, shot))
    }

    /// `offset` (the lateral offset [`Driver::drift`] settled on, in units, across
    /// `frame` at `aim`) pulled toward the rival this driver would shoot, or
    /// `offset` itself with nothing to aim. `body` is this craft's own, which locates
    /// the rival: [`Rival`] carries its range, bearing and offset off this craft's
    /// nose.
    pub(super) fn toward_target(
        &self,
        offset: f32,
        ctx: &Context<'_>,
        aim: &Aim,
        frame: &Frame,
        body: &Body,
    ) -> f32 {
        let Some((rival, shot)) = self.lean_target(ctx) else {
            return offset;
        };
        let aim_values = ctx.tuning.aim.of(shot.weapon);
        let ahead = rival.range * rival.cos_bearing;
        // Where the rival will be when the shot gets there, if it can.
        let across = led_miss(&rival, shot, aim_values).unwrap_or(rival.offset);
        let at: Vec3 = body.position + body.forward() * ahead + body.right() * across;
        let across = (at - aim.point).dot(frame.lateral);
        let target = across.clamp(frame.left.min(0.0) * MARGIN, frame.right.max(0.0) * MARGIN);
        offset + (target - offset) * aim_values.pull
    }
}
