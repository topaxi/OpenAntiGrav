//! Putting a craft back on the track: the two ways one is judged lost, and the
//! respawn itself.
//!
//! Split out of `race.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change. Its tests are
//! `race/tests/respawn.rs`.

use super::*;
use log::{debug, warn};

/// Which of the four triggers put a craft back, for a caller measuring where
/// craft leave the track.
///
/// Bookkeeping only, outside [`Race::state_hash`](super::Race): it records
/// what already fired and changes nothing about whether it does. Each variant
/// names one guard in this file, so a survey can tell a craft that fell
/// through authored `Reset` geometry from one that one of this project's own
/// invented dwells (see [`RESCUE_HALF_WIDTHS`], [`PLAYER_RESCUE_HALF_WIDTHS`],
/// [`STALL_SPEED`]) caught.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RespawnCause {
    /// An authored `Reset` volume was touched. The original's own mechanism.
    ResetZone,
    /// An opponent stayed on the ground well below its driver's sample, on a
    /// road under the circuit - invented, see [`BENEATH_LINE`].
    Beneath,
    /// An opponent stayed stopped while asking to move - invented.
    Stalled,
    /// No hover probe touched anything for [`oag_race::recovery::AIRBORNE_RESET_SECONDS`]:
    /// the original's own rescue for a craft beached upside down or on its
    /// flank, `FUN_088418e0` at `0x08841d30`.
    Airborne,
    /// More than [`oag_race::recovery::DISTANCE_RESET_UNITS`] from its located spline
    /// sample for [`oag_race::recovery::DISTANCE_RESET_TICKS`]: `FUN_088418e0` at
    /// `0x08841cec`, for any craft. The original's own.
    Distance,
    /// The collision cage sent the craft to its reset state: the located control
    /// point more than 200 units away, a corner more than 15 outside the tube,
    /// or a corner under its floor (`Cage_ResolveCraft`, `0x08831aa4`, returning
    /// `2` to `Ship_SetState(3)` at `0x08842394`). The original's own.
    Cage,
    /// A part of the track that moves left the craft no room
    /// (`docs/physics/moving-collision.md`, "In a race").
    Caught,
    /// The craft was wrecked and is being brought back by the destroyed-craft
    /// pass, not rescued from anywhere: a shield running out is not a fall.
    Destroyed,
}

/// The race's trigger table: Pulse's gates and rescues, the title's enables, and the clocks of
/// the circuit raced. `air_seconds` is a track file's own time in the air.
#[must_use]
pub(crate) fn reset_triggers_for(
    enables: &oag_title::recovery::ResetEnables,
    clocks: oag_title::recovery::ResetClocks,
    air_seconds: Option<f32>,
) -> oag_race::recovery::ResetTriggers {
    let base = oag_race::recovery::ResetTriggers::PULSE;
    oag_race::recovery::ResetTriggers {
        reset_zone: base.reset_zone.enabled(enables.reset_zone.value),
        airborne: base.airborne.enabled(enables.airborne.value),
        distance: base.distance.enabled(enables.distance.value),
        cage: base.cage.enabled(enables.cage.value),
        beneath: base.beneath.enabled(enables.beneath.value),
        stalled: base.stalled.enabled(enables.stalled.value),
        airborne_seconds: air_seconds.unwrap_or(clocks.airborne_seconds),
        distance_units: clocks.distance_units,
        distance_ticks: clocks.distance_ticks,
        distance_waits_for: clocks.distance_waits_for,
        upside_down_after: clocks.upside_down_after,
        ..base
    }
}

impl RespawnCause {
    /// Whether the original has this trigger, and so puts the craft back
    /// through its reset state's relocation ([`Race::reset`]) rather than this
    /// project's racing-line pose ([`Race::respawn`]).
    #[must_use]
    pub fn is_the_originals(self) -> bool {
        matches!(
            self,
            Self::ResetZone | Self::Airborne | Self::Distance | Self::Cage
        )
    }

    /// A short lowercase label for a survey line.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::ResetZone => "reset",
            Self::Beneath => "beneath",
            Self::Stalled => "stalled",
            Self::Airborne => "airborne",
            Self::Distance => "distance",
            Self::Cage => "cage",
            Self::Caught => "caught",
            Self::Destroyed => "wrecked",
        }
    }
}

impl RaceSim {
    /// Whether this opponent has stayed on the ground beneath its driver's line
    /// for [`RESCUE_TICKS`]: the invented rescue for a road under the circuit, see
    /// [`BENEATH_LINE`]. Far from the line is the original's distance trigger
    /// ([`Self::far_from_the_sample`]), not this.
    ///
    /// **Only a craft that left its line's corridor to get there counts**: it
    /// was outside the corridor when it was last on the ground and not beneath
    /// the line, or at any tick of the flight since, the speed plan's own test
    /// (`oag_ai::plan::Failure::Beneath`). 2048's and Omega's `arena` run their
    /// line over a deck the field drops under, inside the corridor, onto a road
    /// that climbs back to it (`docs/gameplay/ai.md`, "A road under the line
    /// is a failure").
    /// A craft pushed over the corridor's edge for a moment on the way down is
    /// told from a lost one by the road it is on ([`Self::road_leads_back`]).
    ///
    /// Advances the dwell counter and the corridor latch as a side effect, so
    /// it must be called once per craft per tick and not conditionally - a
    /// caller that skipped it while a cooldown ran would let a craft bank
    /// dwell it never spent.
    pub(super) fn beneath_too_long(&mut self, slot: usize) -> bool {
        let under = self.beneath_the_line(slot) && !self.on_a_moving_floor(slot);
        let ship = &self.world.ships[slot];
        let outside = self
            .line_of(slot)
            .outside_the_corridor(ship.driver.index as usize, ship.physics.body.position);
        self.beneath_wide[slot] = oag_ai::plan::latch_wide(
            self.beneath_wide[slot],
            outside,
            under || ship.physics.time_airborne > 0.0,
        );
        let beneath = under && self.beneath_wide[slot];
        self.beneath_ticks[slot] = if beneath {
            self.beneath_ticks[slot].saturating_add(1)
        } else {
            0
        };
        // The same two guards `reset_zone_touched` applies, applied *after* the
        // counter so the dwell is still measured while they hold. The original's
        // driver gets the original's four triggers only: `Beneath` is this
        // project's (ADR-0111).
        let lost = !self.racing_line.is_empty()
            && self.original_ai.is_none()
            && self.armed(slot, self.reset_triggers.beneath)
            && self.beneath_ticks[slot] >= self.reset_triggers.beneath_ticks;
        // A push over the corridor's edge on the way down says nothing about the road the
        // craft is on now; where that road goes does. Asked again a whole dwell later.
        if lost && self.road_leads_back(slot) {
            self.beneath_ticks[slot] = 0;
            return false;
        }
        lost
    }

    /// Whether `trigger` may fire for this craft now: on, and past the gates it honours.
    /// Every trigger reads its gates here.
    pub(super) fn armed(&self, slot: usize, trigger: oag_race::recovery::Trigger) -> bool {
        !self.reset_held(slot)
            && trigger.armed(self.respawn_cooldown[slot], self.respawn_disabled[slot])
    }

    /// Whether this opponent is on the ground more than [`BENEATH_LINE`] below
    /// its driver's line point, measured along that sample's own up.
    pub(super) fn beneath_the_line(&self, slot: usize) -> bool {
        let ship = &self.world.ships[slot];
        let index = ship.driver.index as usize;
        // Off the ground nothing is "on" a road, and over a gap the line arcs
        // through the air: a craft that comes down early lands beneath it on
        // the road it was always going to land on (`25_Track` reversed,
        // samples 690-740, 77 ticks in the census).
        let line = self.line_of(slot);
        if ship.physics.time_airborne > 0.0 || line.is_unsupported(index) {
            return false;
        }
        let Some(sample) = self.ai_sample_for(slot, index) else {
            return false;
        };
        let up = -Vec3::from_array(sample.down).normalize_or_zero();
        (line.point(index) - ship.physics.body.position).dot(up) > self.reset_triggers.beneath_line
    }

    /// Whether this opponent has been stopped, while asking to move, for long
    /// enough to count as beached.
    ///
    /// The other half of [`Self::beneath_too_long`], and deliberately a
    /// separate dwell: that one asks whether a craft is *far from* its line, which
    /// a craft wedged against the scenery is not. See [`STALL_SPEED`] for the
    /// measurement the two constants come from.
    ///
    /// Advances the dwell counter as a side effect, on the same terms and for the
    /// same reason [`Self::beneath_too_long`] does.
    ///
    /// **Three conditions, and each excludes a craft that is stopped legitimately.**
    /// `thrust` above zero excludes one held on the grid before the lights.
    /// `!standing.finished()` excludes one coasting to a halt after it has taken
    /// the flag - measured at 2,242 consecutive ticks on `05_Track` at ace, which
    /// is the longest apparent stall on the whole disc and is not a stall at all.
    /// And the speed itself excludes one merely cornering slowly.
    ///
    /// A craft that waits at a gate has no throttle on and is excluded too, unless nobody opens the
    /// gate: then its patience ([`Self::patience_at_a_gate`]) runs out.
    pub(super) fn stalled(&mut self, slot: usize) -> bool {
        let ship = &self.world.ships[slot];
        // `ShipState::thrust` is the commanded throttle on the original's `0..=100`
        // scale, written by `oag_physics::controls::update` from the controls the
        // driver returned this tick - so this reads what the craft asked for, not
        // what it got. `> 0.0` and not `>= 100.0`: `Driver`'s caution axis
        // multiplies the throttle by an arbitrary fraction, and an exact
        // comparison against a scaled throttle is the mistake that silently
        // stopped opponents boosting once.
        let patience = self.patience_at_a_gate(slot);
        let stopped = (ship.physics.thrust > 0.0 || patience.is_some())
            && !ship.standing.finished()
            && ship.physics.body.linear_velocity.length() < self.reset_triggers.stall_speed;
        self.stalled_ticks[slot] = if stopped {
            self.stalled_ticks[slot].saturating_add(1)
        } else {
            0
        };
        let pinned = self.pinned_too_long(slot);
        // The same two guards the other two triggers apply, applied *after* the
        // counter so the dwell is still measured while they hold. No emptiness
        // check on the racing line here: unlike `beneath_too_long` this
        // measures nothing that comes off it - but the respawn it leads to does,
        // so the guard stays where it is needed.
        !self.racing_line.is_empty()
            && self.armed(slot, self.reset_triggers.stalled)
            && (pinned
                || self.stalled_ticks[slot] >= patience.unwrap_or(self.reset_triggers.stall_ticks))
    }

    /// Whether a `Reset` contact this tick (`contact`, [`Self::reset_zone_contact`])
    /// counts.
    ///
    /// Suppressed while the cooldown runs and once respawning has given up, so
    /// the two guards live in one place rather than at the call site.
    pub(super) fn reset_zone_touched(&self, slot: usize, contact: bool) -> bool {
        self.armed(slot, self.reset_triggers.reset_zone) && contact
    }

    /// Whether this tick's step ended in contact with `Reset` geometry.
    ///
    /// Read right after the step, **before the collision cage moves the craft**:
    /// the original's `Reset` contact comes out of the narrowphase inside
    /// `Body_StepWorld`, and the cage (`oag_gameplay::cage::pass`) runs after it, in
    /// the entity update that then reads the contact ring.
    pub(super) fn reset_zone_contact(
        &self,
        slot: usize,
        env: &Environment,
        before: Vec3,
    ) -> Option<oag_physics::reset::ResetContact> {
        let ship = &self.world.ships[slot];
        // The same `env` the force law just ran with, so the self-collider
        // exclusion cannot differ between the two.
        oag_physics::reset::contact(&ship.physics, &ship.handling, env, &self.collision, before)
    }

    /// Whether this craft has gone longer without a hover contact than the
    /// original allows, `FUN_088418e0`'s `*(craft+0x94)+0x284 > 4.0` at
    /// `0x08841d30`. See [`oag_race::recovery::AIRBORNE_RESET_SECONDS`]. On 2048's circuits a
    /// craft upside down over its road too ([`Self::upside_down_too_long`]).
    ///
    /// No dwell counter of its own: the clock is the physics state's, and
    /// [`Race::respawn`] rebuilds that state, so a craft put back starts again
    /// from zero.
    pub(super) fn airborne_too_long(&self, slot: usize) -> bool {
        let air = self.world.ships[slot].physics.time_airborne;
        self.armed(slot, self.reset_triggers.airborne)
            && (air > self.reset_triggers.airborne_seconds
                || self.upside_down_too_long(&self.world.ships[slot].physics))
    }

    /// Whether a craft has been in the air for longer than its race lets one be upside down
    /// ([`oag_race::recovery::ResetTriggers::upside_down_after`]), and is: 2048's
    /// `dot(craft up, track up) < 0` at `0x812cb6b0`.
    pub(super) fn upside_down_too_long(&self, state: &oag_physics::ShipState) -> bool {
        self.reset_triggers
            .upside_down_after
            .is_some_and(|after| state.time_airborne > after)
            && self.upside_down(state)
    }

    /// Whether a craft's roof faces its road, from a scan of the whole spline.
    #[inline(never)]
    fn upside_down(&self, state: &oag_physics::ShipState) -> bool {
        self.spline
            .nearest(state.body.position)
            .is_some_and(|(_, sample, _)| {
                (state.body.orientation * Vec3::Y).dot(Vec3::from_array(sample.down)) > 0.0
            })
    }

    /// The position of the spline sample opponent `slot` is located on, for
    /// [`Self::far_from_the_sample`]: the original's `craft+0xaf0` record.
    ///
    /// The sample its driver believes it is on (`index`) when the craft is within
    /// [`DISTANCE_RESET_UNITS`] of it, since the nearest sample cannot then be
    /// farther; otherwise the nearest sample to the craft, scanned only then. A
    /// driver's believed index lags a craft that has left the line, and the
    /// distance is meant to be the craft's own.
    pub(super) fn located_sample_of(&self, slot: usize, index: usize) -> Option<Vec3> {
        let position = self.world.ships[slot].physics.body.position;
        let believed = self
            .ai_sample_for(slot, index)
            .map(|sample| Vec3::from_array(sample.pos));
        let units = self.reset_triggers.distance_units;
        if believed.is_some_and(|at| at.distance_squared(position) <= units * units) {
            return believed;
        }
        self.spline
            .nearest(position)
            .map(|(_, sample, _)| Vec3::from_array(sample.pos))
    }

    /// Whether this craft has stayed more than
    /// [`oag_race::recovery::DISTANCE_RESET_UNITS`] from `located`, its spline
    /// sample, for [`oag_race::recovery::DISTANCE_RESET_TICKS`] ticks:
    /// `FUN_088418e0` at `0x08841cec`. `located` is `None` on a track with no
    /// samples, which measures nothing.
    ///
    /// Advances the dwell counter as a side effect, so it must be called once per
    /// craft per tick and not conditionally, for the reason
    /// [`Self::beneath_too_long`] gives. The wreck gate is the caller's
    /// (`alive`), applied after the counter as the original skips only the
    /// state change.
    pub(super) fn far_from_the_sample(&mut self, slot: usize, located: Option<Vec3>) -> bool {
        let units = self.reset_triggers.distance_units;
        let far = located.is_some_and(|sample| {
            self.world.ships[slot]
                .physics
                .body
                .position
                .distance_squared(sample)
                > units * units
        }) && !self.on_a_moving_floor(slot);
        self.distant_ticks[slot] = if far {
            self.distant_ticks[slot].saturating_add(1)
        } else {
            0
        };
        self.armed(slot, self.reset_triggers.distance)
            && self.distant_ticks[slot] >= self.reset_triggers.distance_ticks
            && self
                .reset_triggers
                .distance_waits_for
                .is_none_or(|after| self.world.ships[slot].physics.time_airborne > after)
    }
}

impl Race {
    /// Puts the ship back at rest on the racing line, at the spline sample
    /// `sample_index`: this project's own rescues (`LostCircuit`, `Beneath`,
    /// `Stalled`, `OffTrack`) and the Eliminator's return.
    ///
    /// # This pose is a guess, not a reading
    ///
    /// It reuses the initial spawn, the racing line at [`spawn_height`], because
    /// that code was already correct for the race start. Confidence **40**: the
    /// triggers that use it are invented and stand in for the original's
    /// distance trigger (`0x08841cec`), which enters the same reset state as a
    /// `Reset` contact and would relocate the way [`Self::reset`] does. Moving
    /// them over is left open because their rescues are measured against this
    /// pose. The Eliminator's own return (`Ship_UpdateRespawn`, state 8) reads
    /// the same crumb ring and is not ported either.
    ///
    /// The velocity, orientation and every control state go to zero, because
    /// [`Ship::place_at`] resets the whole physics state and keeps only mass and
    /// inertia.
    pub(super) fn respawn(&mut self, slot: usize, sample_index: Option<usize>) {
        // **The fallback is the lap's first sample, not the table's.** They are
        // the same on every circuit the disc ships, and this arm fires exactly
        // when the caller had no index to give - which for an opponent means
        // `ai_order` was empty, the one case where "sample zero" has no
        // relationship to any lap at all.
        let sample = sample_index
            .and_then(|index| self.core.sim.spline.sample(index))
            .or_else(|| self.core.sim.ai_sample(0))
            .or_else(|| self.core.sim.spline.start());
        let Some(sample) = sample.copied() else {
            return;
        };

        self.respawn_at(slot, &sample, sample.racing_line);
    }

    /// Puts the craft at rest at `sample`, `lateral` across the road from its middle, or further
    /// back where something moves there. Whether it is at `sample`.
    fn respawn_at(&mut self, slot: usize, sample: &Sample, lateral: f32) -> bool {
        let ship = &self.core.sim.world.ships[slot];
        let height = rig_spawn_height(&ship.handling, None, &ship.physics.hover_rig);
        let pose = Pose::from_sample(sample, lateral, height);
        // Never into something that moves there.
        if self.core.sim.in_the_way(pose.position) {
            let crumb = self.core.sim.breadcrumbs[slot].take_oldest();
            let clear = self.core.sim.relocate_clear(crumb, 0.0);
            let pose = clear.map_or(pose, |clear| clear.pose);
            self.put_back(slot, pose, Vec3::ZERO);
            return false;
        }
        self.put_back(slot, pose, Vec3::ZERO);
        true
    }

    /// [`Self::respawn`] for an opponent, at `index` of the line its driver is on. A craft on a
    /// fork route keeps the route and its index: it stands on that road, and the ring sample
    /// nearest to it can be on another one, over or under it.
    ///
    /// Where the road authors a lane band ([`crate::spline::PointAi::band`]) and the racing line
    /// lies in it, the craft goes to the band's edge nearer to it: something stands on the line
    /// there, and it would stall against it again.
    pub(super) fn respawn_on_its_line(&mut self, slot: usize, index: usize) {
        let sim = &self.core.sim;
        let Some(sample) = sim.ai_sample_for(slot, index).copied() else {
            self.respawn(slot, None);
            return;
        };
        let lateral = sim
            .clear_of_the_band(slot, index, &sample)
            .unwrap_or(sample.racing_line);
        let branching = sim.world.ships[slot].driver.branching;
        // Further back it can be on another road: the driver keeps what the placing found there.
        if self.respawn_at(slot, &sample, lateral) && branching.route != 0 {
            let driver = &mut self.core.sim.world.ships[slot].driver;
            driver.branching = branching;
            driver.index = u32::try_from(index).unwrap_or(0);
        }
    }
}

impl RaceSim {
    /// [`crate::breadcrumbs::relocate`], further back along the line where something moves at that
    /// place. No crumb is laid there, but the first is the grid's, which a part may cross.
    fn relocate_clear(&self, crumb: Vec3, speed: f32) -> Option<crate::breadcrumbs::Relocation> {
        const STEP: f32 = 20.0;
        let first = crate::breadcrumbs::relocate(&self.spline, crumb, speed)?;
        let (mut placed, mut step) = (first, STEP);
        for _ in 0..64 {
            let position = placed.pose.position;
            if !self.in_the_way(position) {
                return Some(placed);
            }
            let back = position - placed.pose.orientation * Vec3::NEG_Z * step;
            placed = crate::breadcrumbs::relocate(&self.spline, back, speed)?;
            // The same sample again: its neighbour is further off than that.
            step = if placed.pose.position == position {
                step + STEP
            } else {
                STEP
            };
        }
        Some(first)
    }

    /// The lateral offset of the lane band's edge nearer to craft `slot`, at `sample`, its line's
    /// `index`; `None` where the racing line is clear.
    fn clear_of_the_band(&self, slot: usize, index: usize, sample: &Sample) -> Option<f32> {
        let band = self
            .spline
            .point_ai(self.sample_index_for(slot, index)?)
            .band?;
        let (lo, hi) = oag_ai::original::band_lanes(band)?;
        if lo >= 0.0 || hi <= 0.0 {
            return None;
        }
        let point = self.original_point(slot, index, 0.0, 0.0)?;
        let (lo, hi) = (point.lane_offset(lo), point.lane_offset(hi));
        let across = (self.world.ships[slot].physics.body.position - Vec3::from_array(sample.pos))
            .dot(point.lateral);
        Some(if across - lo < hi - across { lo } else { hi })
    }
}

impl RaceSim {
    /// Seats craft `slot`'s driver on the line of the road under `position`.
    pub(super) fn seat_driver(&mut self, slot: usize, position: Vec3) {
        // **The driver has to be told where it has been put.** `Driver::drive`
        // locates a craft in a 48-sample window around its last index, so a
        // teleport of more than that leaves the driver steering at the piece of
        // track the craft fell off - the same failure the grid had when
        // `Driver::index` started at zero, except mid-race and invisible,
        // because a craft that recovered and then drove into the scenery reads
        // as bad driving rather than as a lost index.
        // On another arm of a fork the ring's nearest sample is another road, so the
        // driver is seated on that arm's line (`docs/gameplay/ai.md`, "A craft put
        // down on a route").
        if let Some((route, at)) = self.route_under(position) {
            self.seat_on_route_line(slot, route, at);
        } else {
            let index = self
                .racing_line
                .nearest(position, 0, self.racing_line.len());
            let driver = &mut self.world.ships[slot].driver;
            driver.index = index as u32;
            // Put back on the ring, so off any route. See `oag_ai::branch::Branching::on_ring`.
            driver.branching = driver.branching.on_ring();
        }
    }
}

impl RaceSim {
    /// After this tick's step: lay a crumb where the craft now is and latch
    /// its speed, on the terms [`crate::breadcrumbs::Breadcrumbs::lay`] reads.
    /// `flags` is the spline record the craft was located on this tick, `None`
    /// on a track with nothing to locate on.
    pub(super) fn lay_crumb(&mut self, slot: usize, flags: Option<u8>) {
        let flags = if self.no_place_for_a_crumb(slot) {
            Some(crate::breadcrumbs::NO_CRUMB_FLAG)
        } else {
            flags
        };
        let physics = &self.world.ships[slot].physics;
        self.breadcrumbs[slot].lay(
            physics.body.position,
            physics.body.linear_velocity.length(),
            physics.grounded,
            flags.unwrap_or(0),
        );
    }

    /// What entering the reset state costs a person's craft: `min(5, shield - 1)`
    /// floored at zero, taken through `Ship_Damage` when the state returns
    /// (`Ship_SetState` arm 3, `0x08844100`; `docs/ghidra/functions/psp-pulse-usa/shield.md`,
    /// "State 3 is the reset"). The state returns on the entry tick, so the charge
    /// is paid here. An AI craft pays nothing (`craft+0x368 != 0`).
    ///
    /// Through the shared damage gate, so a damage-off race halves it with
    /// weapons off and a running Shield pickup absorbs it, as `Ship_Damage` does.
    /// Mode `6`'s fixed `10` is not ported (that mode has no counterpart here).
    fn charge_the_reset(&mut self, slot: usize) {
        if !self.world.person_flown(slot) {
            return;
        }
        let rules = self.damage_rules();
        let ship = &mut self.world.ships[slot];
        let charge = (ship.physics.shield - 1.0).clamp(0.0, self.reset_triggers.shield_charge);
        if charge > 0.0 {
            oag_physics::damage::apply_weapon(
                &mut ship.physics,
                &ship.handling.dimensions,
                charge,
                rules,
            );
        }
    }
}

impl Race {
    /// Puts the ship back the way the original's reset state does, after a
    /// `Reset` contact or the airborne clock: on the oldest of its grounded
    /// crumbs, at the track's width midpoint five up, launched down the track
    /// at a quarter of its last grounded speed plus 50. See
    /// [`crate::breadcrumbs`], which holds the reading.
    ///
    /// A reset from the crumb the last one took is staggered within the tick
    /// ([`crate::breadcrumbs::stagger`]), so it does not replay that reset's miss.
    ///
    /// An AI craft's third fall at one place puts it down past the place instead
    /// ([`crate::repeat_falls`]).
    ///
    /// Falls back to [`Self::respawn`] at `sample_index` on a track with no
    /// samples to locate on.
    pub(super) fn reset(&mut self, slot: usize, sample_index: Option<usize>) {
        self.core.sim.charge_the_reset(slot);
        let crumbs = &mut self.core.sim.breadcrumbs[slot];
        let speed = crumbs.launch_speed();
        let crumb = crumbs.take_oldest();
        let repeats = crumbs.repeats();
        if self.reset_past_the_fall(slot, crumb, speed) {
            return;
        }
        let dt = self.core.sim.dt;
        match self.core.sim.relocate_clear(crumb, speed) {
            Some(placed) => {
                let staggered = crate::breadcrumbs::stagger(placed, repeats, dt);
                let relocation =
                    if self.crosses_a_surface(placed.pose.position, staggered.pose.position) {
                        placed
                    } else {
                        staggered
                    };
                self.put_back(slot, relocation.pose, relocation.velocity);
            }
            None => self.respawn(slot, sample_index),
        }
    }

    /// Counts AI craft `slot`'s fall, whose reset would take `crumb`, and on one too many at
    /// one place puts it down past the place ([`crate::repeat_falls`]), at the reset's own
    /// height and launch `speed`. Returns whether it did. Its crumbs start again from there,
    /// so its next reset does not carry it back over the fall.
    fn reset_past_the_fall(&mut self, slot: usize, crumb: Vec3, speed: f32) -> bool {
        let sim = &mut self.core.sim;
        let lap = sim.world.ships[slot].standing.lap;
        if sim.world.person_flown(slot) || !sim.repeat_falls[slot].fell(crumb, lap) {
            return false;
        }
        let Some(placed) = sim
            .past_the_fall(slot)
            .and_then(|past| crate::breadcrumbs::relocate(&sim.spline, past, speed))
        else {
            return false;
        };
        sim.repeat_falls[slot].forget();
        sim.breadcrumbs[slot].start_from(placed.pose.position);
        self.put_back(slot, placed.pose, placed.velocity);
        true
    }

    /// Whether the straight move `from` to `to` meets any track surface, `Reset` included: a
    /// stagger may not carry a craft through what the pre-integration clip would have stopped
    /// it at (`oag_physics::wall::pre_integration_clip`).
    fn crosses_a_surface(&self, from: Vec3, to: Vec3) -> bool {
        let shift = to - from;
        let length = shift.length();
        length > 0.0
            && oag_physics::Raycaster::raycast(
                self.core.sim.collision(),
                oag_physics::Ray::new(from, shift / length, length),
                None,
                true,
            )
            .is_some()
    }

    /// What any move of a craft to somewhere else on the circuit shares, a way back
    /// ([`Self::put_back`]) or a jump (`crate::transit`): the driver told where it now
    /// is, the dwells restarted and the trails cut.
    pub(super) fn reseat(&mut self, slot: usize, position: Vec3) {
        self.core.sim.seat_driver(slot, position);
        let ship = &mut self.core.sim.world.ships[slot];
        // And the ring carrying its contact push starts again from where it is
        // put. See `oag_ai::ContactLane`.
        ship.driver.contact_lane.forget();
        // The craft is back on its line by definition, so the dwell starts
        // again rather than carrying over and rescuing it a second time on the
        // tick the cooldown expires. Both dwells, for the same reason: a craft
        // put back is also moving again shortly, and a stall counter that
        // survived the teleport would fire once more the moment the cooldown ran
        // out.
        self.core.sim.beneath_ticks[slot] = 0;
        self.core.sim.beneath_wide[slot] = false;
        self.core.sim.stalled_ticks[slot] = 0;
        self.core.sim.pinned[slot] = crate::pinned::Pinned::default();
        self.core.sim.distant_ticks[slot] = 0;

        // Otherwise the ribbon spans the teleport: ten samples of history from
        // wherever the craft fell off, stretched across the track to where it was
        // put back. The camera is snapped for the same reason, and only for the
        // player, who is the only craft one is flown from.
        #[cfg(feature = "view")]
        if self.draws() {
            self.view.clear_trails(slot);
        }
        #[cfg(all(feature = "fx", not(feature = "view")))]
        if !self.quiet {
            self.fx.exhaust[slot].clear_trail();
        }
    }

    /// What every way back shares: the pose and the launch velocity, the
    /// driver told where it now is, and the respawn bookkeeping.
    fn put_back(&mut self, slot: usize, pose: Pose, velocity: Vec3) {
        let ship = &mut self.core.sim.world.ships[slot];
        ship.place_at(pose);
        ship.physics.body.linear_velocity = velocity;
        self.reseat(slot, pose.position);
        // Detonator's engine comes back over 1.3 s after a rescue: the re-placement zeroes the
        // auto-speed ramp (`docs/ghidra/functions/ps3-hdfury-eu/detonator-speed.md`, "The ramp
        // and the rescue").
        if self.core.sim.detonator.is_some() && slot == self.core.sim.world.primary_slot() {
            self.core.sim.world.detonator.ramp = 0.0;
        }

        #[cfg(feature = "view")]
        self.view.flash_player_reset(&self.core, slot);
        #[cfg(all(feature = "fx", not(feature = "view")))]
        self.fx.weapons.flash_player_reset(&self.core, slot);
        self.core.sim.extensions.put_back(slot);
        debug!(
            "put back: craft {slot}, {}, at {:?}",
            self.core.sim.last_respawn_cause[slot].map_or("no cause", RespawnCause::label),
            pose.position.to_array(),
        );
        self.core.sim.respawns[slot] += 1;
        self.core.sim.respawns_in_a_row[slot] += 1;
        self.core.sim.respawn_cooldown[slot] = self.core.sim.reset_triggers.cooldown_ticks;

        if self.core.sim.respawns_in_a_row[slot] >= RESPAWN_GIVE_UP {
            self.core.sim.respawn_disabled[slot] = true;
            // **Two causes, and naming only one sent people to the wrong place.**
            // A pose inside a `Reset` volume is the right guess when the reset
            // trigger fired. The second, measured cause: the recovery pose is on the racing line, and some circuits
            // author a line that runs *above* their own collision surface -
            // `05_Track` for 134 samples - so a craft put back there comes off
            // again in the same place, however many times it is rescued.
            warn!(
                "reset: craft {slot} respawned {} times in a row without getting \
                 clear, giving up on it. Either the recovery pose is inside a \
                 Reset volume, or the racing line there runs above the collision \
                 surface; see Race::respawn and docs/gameplay/ai.md.",
                self.core.sim.respawns_in_a_row[slot]
            );
        }
    }
}
