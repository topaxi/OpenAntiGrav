//! The player step of [`Race::tick`], once per slot a person flies.
//!
//! ADR-0052 widened the world to N players and left the tick running one player
//! step, for [`oag_gameplay::World::primary_slot`]. A second `Local` or `Remote`
//! slot got its [`oag_gameplay::InputSnapshot`] in [`PlayerInputs`] and drove
//! nothing: [`Race::step_opponents`] flew its craft with the AI. This module is
//! the pieces of that step that are per craft, so the tick can run them over
//! [`oag_gameplay::World::person_flown`] and an AI slot stays an AI slot.
//!
//! What stays once-per-tick, because it is the field's rather than a craft's:
//! the slowdown drain, mine laying, cannons, the projectile pool, the
//! destroyed-craft pass, the standings. What stays on the primary slot because
//! it is the *view's* (camera, HUD, messages, shake, run statistics) is listed
//! in the handover thread, since split screen owns the per-viewport version.
//!
//! [`PlayerInputs`]: oag_gameplay::PlayerInputs

use super::*;
#[cfg(feature = "view")]
use crate::stage::Stage;
use oag_gameplay::MAX_PLAYERS;

/// What one tick's player step produced for each slot a person flies.
///
/// A fixed array indexed by slot - the same indexing as
/// [`oag_gameplay::World::race`] and `World::controllers` - and `None` for a slot
/// no person flies, which is every AI slot. [`Self::primary`] is the
/// single-player view: the craft [`oag_gameplay::World::primary_slot`] names, which is
/// what the whole return value used to be.
#[derive(Debug, Clone, Copy)]
pub struct Evaluations {
    slots: [Option<Evaluated>; MAX_PLAYERS],
    primary: usize,
}

impl Evaluations {
    pub(super) fn new(steps: &[Option<PlayerStep>; MAX_PLAYERS], primary: usize) -> Self {
        // Filled in rather than mapped: a mapped slot is copied whole, flown or not.
        let mut slots = [const { None }; MAX_PLAYERS];
        for (slot, step) in slots.iter_mut().zip(steps) {
            if let Some(step) = step {
                *slot = Some(step.evaluated);
            }
        }
        Self { slots, primary }
    }

    /// What slot `slot`'s step produced, or `None` if no person flew it.
    #[must_use]
    pub fn get(&self, slot: usize) -> Option<&Evaluated> {
        self.slots.get(slot)?.as_ref()
    }

    /// The primary slot's step: the craft the camera and the full-screen HUD
    /// follow. Present unless its person is away ([`oag_gameplay::Controller::Away`]), when the
    /// driver flies it and no player step ran.
    #[must_use]
    pub fn primary(&self) -> &Evaluated {
        self.slots[self.primary]
            .as_ref()
            .expect("the primary slot is stepped as a player unless its person is away")
    }

    /// Every slot that was stepped, in slot order.
    pub fn flown(&self) -> impl Iterator<Item = (usize, &Evaluated)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(slot, evaluated)| evaluated.as_ref().map(|e| (slot, e)))
    }
}

/// The single-player reading: `evaluations.wall` is the primary slot's `wall`,
/// so a caller that flew one craft and read its [`Evaluated`] off the tick
/// keeps compiling and keeps meaning the same thing. A caller that wants
/// another slot says so with [`Evaluations::get`]. Panics when the primary slot's person is away (no step
/// ran for it); the library reads a slot through [`Evaluations::get`].
impl std::ops::Deref for Evaluations {
    type Target = Evaluated;

    fn deref(&self) -> &Evaluated {
        self.primary()
    }
}

/// One slot's step, kept for the second half of the tick.
///
/// The respawn trigger and the race rules run after the projectile pool has
/// moved, and want the environment and the position the force law ran against.
pub(super) struct PlayerStep {
    pub(super) evaluated: Evaluated,
    /// [`RaceSim::reset_zone_contact`], read before the collision cage moved the craft.
    reset_contact: bool,
    /// The position of the spline sample the craft was located on, the
    /// original's `craft+0xaf0` record.
    located: Option<Vec3>,
}

impl RaceSim {
    /// Whether the left shoulder is this race's flip or EMP button rather than an airbrake.
    ///
    /// HD binds the flip to L1 and the airbrakes to L2 and R2
    /// (`docs/ghidra/functions/ps3-hdfury-eu/eliminator-flip.md`), and Detonator's L1 is the EMP.
    /// The composition root hands this to `oag_input::Controls::set_l1_is_flip`, so the pad
    /// raises `Button::Flip` alone for L1 and the snapshot reaches the sim already split: L2's
    /// airbrake is not read as L1's.
    #[must_use]
    pub fn l1_is_flip(&self) -> bool {
        self.flip_law.is_some()
            || self
                .detonator
                .as_ref()
                .is_some_and(|detonator| detonator.emp.is_some())
    }

    /// What slot `slot` asks of its craft this tick: the snapshot mapped
    /// through the control scheme and the craft's own abilities, or the driver's answer when
    /// the craft is being flown for the player, then the finish line's cap, a Disruptor's
    /// filter and the start-line thrust gate.
    ///
    /// Flown for the player by either route - the operator's `--autopilot` or
    /// the pickup - and then the snapshot is not consulted for steering at all.
    /// See [`RaceSim::flown_for_the_player`].
    pub(super) fn player_controls(
        &mut self,
        slot: usize,
        snapshot: &InputSnapshot,
    ) -> oag_physics::ShipControls {
        let flown = self.flown_for_the_player(slot);
        let mut controls = if flown {
            let mut controls = self.autopilot_controls(slot);
            self.hold_for_a_gate(slot, &mut controls);
            controls
        } else {
            self.release_autopilot(slot);
            let armament = &self.world.ships[slot].armament;
            oag_gameplay::controls::with_craft_abilities(
                ship_controls(snapshot, self.scheme),
                armament.auto_thrust,
                armament.auto_airbrakes,
            )
        };
        // Past the line the original's own law sets the pace - see
        // `race::finished_thrust`.
        if let Some(cap) = self.finished_thrust_cap(slot) {
            controls.thrust = controls.thrust.min(cap);
        }
        // The returning person's hand-back is as slow as the driver that held the seat.
        if self.world.ships[slot].handback && self.world.ships[slot].autopilot_timer > 0.0 {
            controls.thrust = controls.thrust.min(super::field::AWAY_THRUST);
        }
        // A Disruptor hit filters whatever the pilot - human or driver -
        // asked for: no thrust, no airbrakes, a mirrored yaw, or an
        // autopilot's thrust scale. Before the start-line gate below, so a
        // stalled craft on the line is still gated and not doubly so. See
        // `oag_weapons::disruption`.
        controls = self.disrupted_controls(slot, controls, flown);
        // The start-line countdown: measured, not authored - see
        // `RaceState::thrust_gated` for the live capture this reproduces. Only
        // thrust was held and recorded, so only thrust is gated; steering stays
        // live through the countdown except where a title holds its grid
        // (`steady_on_the_grid`). Autopilot is gated too - the capture measured
        // the engine's own gate, not a distinction between input sources.
        if RaceState::thrust_gated(self.world.tick) {
            controls.thrust = 0.0;
        }
        self.steady_on_the_grid(slot, &mut controls);
        controls
    }
}

impl Race {
    /// Steps slot `slot`'s craft: locate it on the track, run the pads, and
    /// run the force law with `controls`.
    // Out of line: `Race::tick_body` is close to what a MIPS branch reaches.
    #[inline(never)]
    pub(super) fn step_player(
        &mut self,
        slot: usize,
        controls: &oag_physics::ShipControls,
    ) -> PlayerStep {
        // Out of the world in a transit: frozen, nothing evaluated (`crate::transit`).
        if self.core.sim.world.ships[slot].transit.is_some() {
            return PlayerStep {
                evaluated: Evaluated::idle(&self.core.sim.world.ships[slot].physics),
                reset_contact: false,
                located: None,
            };
        }
        // The two spline samples the magstrip hold reads. In the original these are
        // `AiTrack_LocatePosition`'s two output records on the ship entity; here
        // they are the nearest table entry and the one after it, which is the same
        // "where am I and what is next" pair at this crate's resolution. Off a
        // magstrip nothing consumes them, so a track without one is unaffected.
        let nearest = self
            .core
            .sim
            .spline
            .nearest(self.core.sim.world.ships[slot].physics.body.position);
        let index = nearest.map(|(index, _, _)| index);
        // The same scan, read a third way: how far off the sample table the craft
        // is, which is the player's own off-track trigger. Taken from here
        // rather than scanned again after the step - the table is ~3,400 samples
        // and a second fold would double the tick's hottest loop to move a
        // measurement one tick, under a dwell of [`DISTANCE_RESET_TICKS`].
        let spline_distance = nearest.map(|(_, _, distance)| distance);
        let located = nearest.map(|(_, sample, _)| Vec3::from_array(sample.pos));
        let track_sample = nearest.map(|(_, sample, _)| Spline::track_sample(sample));
        let crumb_flags = nearest.map(|(_, sample, _)| sample.flags);
        self.core.sim.record_track_up(slot, track_sample);
        // The neighbour is the next entry in table order, which at the end of a
        // path is the *next path's* first sample rather than the geometric
        // successor through a junction. The original follows the junction graph;
        // this is one sample out of 34,000 per lap and is recorded rather than
        // pretended away.
        //
        // Still table order, deliberately: the player's locator works in sample
        // space, where every path the track authors is reachable. An opponent's
        // equivalent goes through [`RaceSim::ai_sample`] instead, because a driver
        // is asking a lap question. See [`ai_order`].
        let track_sample_next = index
            .and_then(|index| self.core.sim.spline.sample(index + 1))
            .map(Spline::track_sample);

        // **Latched on the distance itself**, not on the counters later in the
        // tick, so where the craft is put back cannot depend on the order the
        // two are updated in. See [`RaceSim::last_on_track`].
        if let (Some(index), Some(distance)) = (index, spline_distance)
            && distance <= self.core.sim.player_rescue_distance
        {
            // Zero on an index that will not fit, matching `Race::start` - the
            // arm is unreachable on any real table, and the value it writes is
            // read back as a sample index, so it has to be a *valid* one. A
            // saturating `u32::MAX` here would make `Race::respawn` find no
            // sample and return having recovered nothing, silently.
            self.core.sim.last_on_track[slot] = u32::try_from(index).unwrap_or(0);
        }

        if let Some(index) = index {
            // An index into this module's own sample table, which is *not* what
            // `Ship::segment` documents: that field means a per-path control-point
            // segment. Nothing reads it today, and it is written because a locator
            // that keeps no note of where it was is the thing that has to be replaced
            // when the brute-force scan does. Converting the one into the other needs
            // a lap-counting convention nobody has recovered.
            self.core.sim.world.ships[slot].segment = u16::try_from(index).unwrap_or(u16::MAX);
        }

        // Zone's auto-speed, from the zone the run has reached. Read before the
        // step, from the zone the last tick left behind, because that is the
        // order the original runs in: `Zone_Update` assigns the counter into the
        // craft and `Ship_UpdateEngine` reads it on the following craft update.
        // Detonator runs the same branch with its stage as the count, and a ramp.
        let zone_battle_speed = self.core.sim.zone_battle_auto_speed(slot);
        let auto_speed = self
            .core
            .sim
            .detonator_auto_speed(slot)
            .or(zone_battle_speed)
            .or_else(|| {
                self.core.sim.zone.map(|zone| {
                    oag_race::zone::thrust(
                        zone.start,
                        zone.increment,
                        self.core.sim.world.race[slot].zone,
                    )
                })
            });
        let before = self.core.sim.world.ships[slot].physics.body.position;
        // Step 15's input, measured before the step because that is when the
        // original measures it: `Ship_ApplySpeedupPad` runs inside the same craft
        // update as the other fourteen terms, all of them against the position the
        // tick started at, and the integrator moves the body afterwards.
        let (moved, sweep) = self.pad_sweep(slot, before);
        let pad_hit = self.test_speedup_pads(slot, before, moved, &sweep);
        // After the speed pad, sharing its sweep. The two are independent - a
        // track can author a weapon pad on top of a speed pad and both fire -
        // and this one returns nothing, because a pickup is an event rather than
        // a per-tick force.
        self.core.test_weapon_pads(slot, before, moved, &sweep);
        self.core
            .sim
            .extensions
            .test_triggers(slot, &sweep, self.core.sim.world.tick);
        // The mode's rules, read before the craft is borrowed: `World::mode`
        // asks the whole world and the borrow checker will not have both.
        let env_damage_rules = self.core.sim.damage_rules();
        let destroy_sequence = self.core.sim.destroy_sequence();
        let pilot_assist = self.core.sim.pilot_assist_input(slot);
        let engine_flags = self.core.sim.autopilot_engine_flags(slot);
        let ship = &mut self.core.sim.world.ships[slot];
        let was_racing = ship.physics.craft_state == oag_physics::CraftState::Racing;
        // `Ship_UpdateEngine`'s read-and-reset of `craft+0x31c`: the beam's
        // throttle armed last tick is consumed by this step and nothing after
        // it. See `Ship::pending_thrust_scale`. One asymmetry: the original's
        // engine early-returns *above* that line for a stunned or slowed
        // craft and so keeps the armed value for a later tick, where this
        // discards it either way. A beam re-arms it every tick the link
        // holds, so the two differ only on the tick a stun ends after the
        // link has already broken - one tick of throttle, not chased.
        let thrust_scale = std::mem::replace(&mut ship.pending_thrust_scale, 1.0);
        let extension_thrust = self.core.sim.extensions.take_boost(slot);
        let env = Environment {
            track_sample,
            track_sample_next,
            auto_speed,
            pad_hit,
            thrust_scale,
            extension_thrust,
            class_gravity_scale: self.core.sim.class_gravity_scale,
            class_gravity_term: self.core.sim.class_gravity_term,
            laws: self.core.sim.physics_laws,
            start_boost: self.core.sim.start_boost,
            // The mode's own `Weapons`/`Damage` defaults, which decide both what
            // a wall costs the energy pool and whether it recovers - a time trial
            // and a speed lap run with both off, so their pool floors at 20 and
            // regenerates, exactly as the disc's manual text describes. See
            // `oag_gameplay::damage_rules`.
            damage_rules: env_damage_rules,
            destroy_sequence,
            pilot_assist,
            barrel_rolls: self.core.sim.barrel_rolls,
            engine_flags,
            ..Environment::default()
        };
        // The autopilot's `Ai_SnapToLane` write, between its controls and
        // the step, as an opponent's (`Race::step_opponents`).
        if let Some(rail) = self
            .core
            .sim
            .autopilot_rail
            .get_mut(slot)
            .and_then(Option::take)
        {
            oag_physics::rail::apply(&mut ship.physics.body, rail.velocity, rail.position);
        }
        let handling = ship.driven_handling();
        let evaluated = oag_physics::step(
            &mut ship.physics,
            controls,
            &handling,
            &env,
            &self.core.sim.collision,
            self.core.sim.dt,
        );
        self.core
            .sim
            .note_zone_battle_step(slot, evaluated.engine.thrust, evaluated.roll_armed);
        let reset_hit = self.core.sim.reset_zone_contact(slot, &env, before);
        let reset_contact = reset_hit.is_some();
        #[cfg(feature = "view")]
        if self.draws() {
            self.view.floor_sparks.note(
                slot,
                &self.core.sim.world.ships[slot],
                &evaluated.wall,
                reset_hit.map(|contact| contact.point),
                self.view.hit_sparks.dispatch_anchors(slot),
            );
        }
        let eliminator_route = self.core.sim.eliminator_route();
        let near = self.core.sim.control_near(index);
        let ship = &mut self.core.sim.world.ships[slot];
        let cage = oag_gameplay::cage::pass(
            self.core.sim.spline.cage(),
            near,
            &mut ship.physics,
            &ship.handling,
            &evaluated.wall,
            eliminator_route,
        );
        self.core.sim.cage_reset[slot] = cage.reset;
        #[cfg(feature = "camera")]
        self.note_cage_push(slot, cage.escape);
        #[cfg(feature = "fx")]
        {
            self.cage_sparks(slot, &cage, self.draws());
            self.floor_sparks(slot, &evaluated.wall, self.draws());
        }
        self.core.sim.lay_crumb(slot, crumb_flags);
        self.core
            .sim
            .count_wall_contact(slot, was_racing, &evaluated.wall, env_damage_rules);
        // The contact half of the same edge as the blast one, and the one a
        // player meets first: scraping a wall behind a shield costs nothing
        // and bulges the shell. The original's contact loop takes exactly this
        // branch instead of its hull-damage call.
        #[cfg(feature = "fx")]
        if evaluated.shield.absorbed {
            self.shield_hit(slot);
        }
        PlayerStep {
            evaluated,
            reset_contact,
            located,
        }
    }
}

impl RaceSim {
    /// The two engine bits the original's local-player status update writes
    /// (`PlayerStatus_Update`, `0x0883b3b8`; [`oag_physics::engine::EngineFlags`]):
    /// both while the Autopilot flies the craft, the uncapped one alone past the
    /// line. The `--autopilot` route counts as the pickup, which it stands in for;
    /// a Disruptor's autopilot effect does not, as it never sets the pickup's
    /// running bit.
    ///
    /// Past the line the original leaves the `0x4` bit as the last racing frame
    /// wrote it; this takes it from whether the autopilot still flies the craft,
    /// which differs only for a pickup that runs out after the finish (chosen,
    /// not measured, and capped by the finished craft's own thrust law anyway).
    pub(crate) fn autopilot_engine_flags(&self, slot: usize) -> oag_physics::engine::EngineFlags {
        let ship = &self.world.ships[slot];
        let autopilot =
            (ship.autopilot_timer > 0.0 && !ship.handback) || self.autopilot_flies(slot);
        let law = self.autopilot_engine;
        oag_physics::engine::EngineFlags {
            uncapped: (autopilot && law.uncapped.value) || ship.standing.finished(),
            speedup: autopilot.then_some(law.speedup.value),
        }
    }

    /// Stores the up of the sample a craft is located on in `Ship::track_up`, the
    /// original's `-(craft+0xb10)`: the weapons born this tick or the next carry it
    /// ([`oag_weapons::Craft::launch_normal`]). `None` where the title launches
    /// along the craft's own up or the track has no sample.
    pub(super) fn record_track_up(
        &mut self,
        slot: usize,
        sample: Option<oag_physics::TrackSample>,
    ) {
        self.world.ships[slot].track_up = sample
            .filter(|_| self.launch_normal_is_track_up)
            .map(|sample| sample.normal());
    }
}

impl Race {
    /// The player's off-track, airborne and reset-zone rescue for slot `slot`,
    /// after the tick's craft have all moved.
    // Out of line: `Race::tick_body` is close to what a MIPS branch reaches.
    #[inline(never)]
    pub(super) fn rescue_player(&mut self, slot: usize, step: &PlayerStep) {
        self.core.sim.respawn_cooldown[slot] =
            self.core.sim.respawn_cooldown[slot].saturating_sub(1);
        // Held in a transit: no trigger reads, so no dwell is banked out of the world.
        if self.core.sim.reset_held(slot) {
            return;
        }
        let last_on_track = Some(self.core.sim.last_on_track[slot] as usize);
        if self.take_the_caught_away(slot, &step.evaluated.wall, last_on_track) {
            return;
        }
        // **Not a wreck**, the same gate `step_opponents` applies: in an
        // Eliminator the player sits `Eliminated` for the respawn dwell, and
        // a rescue firing inside it would rebuild the craft as a racing one
        // with an empty pool. In a single race the ending has already fired.
        let alive =
            self.core.sim.world.ships[slot].physics.craft_state == oag_physics::CraftState::Racing;
        let reset = self.core.sim.reset_zone_touched(slot, step.reset_contact);
        let airborne = self.core.sim.airborne_too_long(slot);
        let distant = self.core.sim.far_from_the_sample(slot, step.located);
        let cage = std::mem::take(&mut self.core.sim.cage_reset[slot])
            && self.core.sim.armed(slot, self.core.sim.reset_triggers.cage);
        if alive && (airborne || distant || reset || cage) {
            let cause = if airborne {
                respawn::RespawnCause::Airborne
            } else if distant {
                respawn::RespawnCause::Distance
            } else if cage {
                respawn::RespawnCause::Cage
            } else {
                respawn::RespawnCause::ResetZone
            };
            self.core.sim.last_respawn_cause[slot] = Some(cause);
            // The last sample the craft was *on the track* at, which for a reset
            // contact is where it was a tick or two ago and for the off-track
            // trigger is where it left. The nearest sample to wherever the
            // craft is now would be that same place for the first and a
            // sample on some other part of the circuit for the second.
            let last_on_track = Some(self.core.sim.last_on_track[slot] as usize);
            if cause.is_the_originals() {
                self.reset(slot, last_on_track);
            } else {
                self.respawn(slot, last_on_track);
            }
        } else if self.core.sim.respawn_cooldown[slot] == 0 {
            // Clear of the trigger with the cooldown expired: whatever run of
            // back-to-back respawns was happening is over.
            self.core.sim.respawns_in_a_row[slot] = 0;
        }
    }
}

impl RaceSim {
    /// Ends slot `slot`'s race when its craft finished blowing up this tick, and
    /// says whether it did.
    ///
    /// Checked every tick because [`RaceState::eliminate`] is what makes it
    /// idempotent. See the comment at the call for what reaches it.
    pub(super) fn eliminate_if_wrecked(&mut self, slot: usize) -> bool {
        // A Zone or Detonator end plays out first.
        let played_out = self.end_played_out(slot);
        !self.eliminator_route()
            && self.world.ships[slot].physics.craft_state == oag_physics::CraftState::Eliminated
            && played_out
            && self.world.race[slot].eliminate()
    }
}

impl Race {
    /// Runs the race rules on slot `slot`'s own [`RaceState`], from the position
    /// its step produced, and pays what they earn: Zone's shield recharge, the
    /// free Time Trial turbo, the Eliminator's lap refill.
    ///
    /// **The view's half stays on the primary slot.** The announcer, the
    /// lap messages, the perfect-zone statistic and the run statistics are one
    /// screen's, and a second person's screen is split screen's to build. A
    /// non-primary slot's rules run on `race[slot]` all the same, so its lap
    /// clock, its zone counter and its finish are the simulation's.
    pub(super) fn advance_player_rules(&mut self, slot: usize, evaluated: &Evaluated) {
        let primary = slot == self.core.player_slot();
        let recorded = slot == self.core.sim.recorder_slot();
        if recorded {
            let body = &self.core.sim.world.ships[slot].physics.body;
            let speed = body.linear_velocity.dot(body.forward()).abs();
            self.core.sim.run_stats.observe(speed);
        }

        // A Zone craft that has blown up is out of the race at once: the race manager leaves
        // its racing phase on the blast (`zone-destroy.md`, row Z9), though the results open
        // only when the end has played out. A Detonator craft's end is the same.
        if self.core.sim.detonator_ending(slot)
            || (self.core.sim.zone_end().is_some()
                && self.core.sim.world.ships[slot].physics.craft_state
                    != oag_physics::CraftState::Racing)
        {
            return;
        }
        let Some(course) = &self.core.sim.course else {
            return;
        };
        let position = self.core.sim.world.ships[slot].physics.body.position;
        // The same flag the collision sparks fire on, so "the HUD says that
        // zone was not clean" and "sparks came off the hull" cannot disagree.
        let contact = evaluated.wall.impact;
        if lap_spoiling_contact(evaluated) {
            self.core.sim.world.race[slot].spoil_lap();
        }
        let tick = self.core.sim.world.tick;
        let zone_clock = |race: &oag_race::RaceState| (race.zone, race.zone_timer);
        let clock_before = zone_clock(&self.core.sim.world.race[slot]);
        let outcome = self.core.sim.world.race[slot].update(
            course,
            position,
            tick,
            self.core.sim.dt,
            contact,
        );

        // A zone survived without touching anything pays shield back, clamped
        // to the ship's own pool. `Ship_SetShield` (`0x0883e6f4`) does the
        // same clamp against the stat block's maximum, so a full ship gains
        // nothing and the bar cannot overfill.
        if primary
            && outcome.zone_advanced
            && let Some(xp) = self.core.sim.xp.as_mut()
        {
            xp.zone_cleared(self.core.sim.world.race[slot].zone, outcome.perfect_zone);
        }
        if primary && outcome.lap_completed {
            self.core.xp_lap_completed();
        }
        if recorded && outcome.perfect_zone {
            self.core.sim.run_stats.perfect_zones += 1;
        }
        if outcome.perfect_zone
            && let Some(zone) = self.core.sim.zone
        {
            let ship = &mut self.core.sim.world.ships[slot];
            let max = ship.handling.dimensions.shield;
            ship.physics.shield = (ship.physics.shield + zone.recharge).min(max);
        }

        // The announcer's own trigger: raised on every zone step, whether
        // or not this title's ladder names that particular number - the
        // same "raise the edge, let the audio layer decide if it has
        // anything to say" split `raise_contact_cue` and `Banks::pick`
        // already keep. See `oag_title::ZoneAnnouncer`.
        if primary && outcome.zone_advanced {
            self.core
                .sim
                .push_announcement(self.core.sim.world.race[slot].zone);
        }

        // The stage wave's and the pulse's cues, on a title whose law posts them.
        if primary && let Some(waves) = self.core.sim.zone_waves {
            let after = zone_clock(&self.core.sim.world.race[slot]);
            if let Some(cue) = waves.started(self.core.sim.world.tick, clock_before, after) {
                self.core
                    .sim
                    .cues
                    .push(oag_gameplay::cue::CueEvent::new(cue, slot));
            }
        }

        // The speed-class announcer's own trigger, on a title whose
        // zone-to-stage ladder is recovered: the zone counter just
        // stepped by exactly one (`RaceState::advance_zone`'s own
        // `saturating_add(1)`), so the zone before this tick is the new
        // value minus one. Fires only when that step also crosses a
        // stage boundary - most zone steps do not, since the ladder's
        // bands are wider than one zone - which is what keeps this from
        // announcing a class on every zone survived. See
        // `oag_title::ZoneStages` and `oag_title::ZoneClassAnnouncer`.
        if primary
            && outcome.zone_advanced
            && let Some(stages) = self.core.sim.zone_stages
        {
            let after = self.core.sim.world.race[slot].zone;
            let before = after.saturating_sub(1);
            if let Some(stage_after) = stages.stage_for(after)
                && Some(stage_after) != stages.stage_for(before)
            {
                self.core.sim.push_class_announcement(stage_after);
            }
        }

        // The free Time Trial/Speed Lap Turbo, on every tick the player
        // crosses the line forwards - the first crossing included - as the
        // original's state-2 handlers do (`0x0882ddd8`, `0x0882d578`,
        // `0x08823270`: `craft+0x911` set -> held = 4). Never at the
        // release: a craft that has not reached the line holds nothing.
        if outcome.lap_completed || outcome.first_crossing {
            self.core.sim.grant_free_turbo(slot);
            // Detonator's weapon-pad memory (`ship+0x7960`) is cleared on every forward
            // crossing (`Craft_UpdateLapProgress`, `detonator-emp.md`, "Weapon pads").
            if slot == self.core.sim.world.primary_slot() {
                self.core.sim.world.detonator.emp.weapon_pad = None;
            }
        }
        #[cfg(feature = "view")]
        self.core.lending_cues(|core, cues| {
            crate::stage::stage!(self).observe_lap(core, cues, slot, &outcome, evaluated)
        });
        self.core.sim.pay_detonator_lap(slot, &outcome);
        if outcome.lap_completed {
            // Eliminator's own per-lap mechanic, a no-op on every other
            // mode - see `Race::eliminator_lap_health_refill`.
            self.eliminator_lap_health_refill(slot);
        }
    }
}

impl SimRace {
    #[cfg(feature = "view")]
    /// Whether this machine grades `slot`'s laps: the player's slot, not the
    /// world's lowest person slot (in a network race a client flying seat 1
    /// would otherwise grade seat 0's), and in a local race every person's own
    /// slot, so each seat of a split or multi-window race gets its own lines.
    fn watches_laps_of(&self, slot: usize) -> bool {
        slot == self.player_slot()
            || (self.outcome.seat.is_none() && self.sim.world.person_flown(slot))
    }
}

/// Whether a race of `mode` can raise the zone milestone announcement [`Race::player_step`]
/// queues.
#[cfg(feature = "sound")]
pub(crate) fn raises_milestones(mode: oag_race::Mode) -> bool {
    mode.counts_zones()
}

/// Whether it can raise the speed-class one too: on a title whose zone-to-stage ladder is
/// recovered.
#[cfg(feature = "sound")]
pub(crate) fn raises_classes(mode: oag_race::Mode, stages: Option<&oag_title::ZoneStages>) -> bool {
    raises_milestones(mode) && stages.is_some()
}

/// Whether this tick's contact sets the original's `0x20` bit of `craft+0x860`
/// (`contact-response.md`, reaction #2): the hull-damage branch of
/// `FUN_088418e0`'s loop, taken for **every** contact record whose combined
/// friction is positive, whatever the sign of its normal speed or the size of
/// its impulse, and not taken while a shield absorbs it (`shield-pickup.md`).
/// So a sustained scrape counts, not only the inbound edge `wall.impact` marks.
/// A craft-to-craft contact counts too, through `RaceView::pair_spoil`.
fn lap_spoiling_contact(evaluated: &Evaluated) -> bool {
    evaluated.wall.resolved.is_some() && !evaluated.shield.absorbed
}

#[cfg(feature = "view")]
impl Stage<'_> {
    /// Feeds each local person's craft to its own lap watch. A replayed tick
    /// (`tick_sim_only`) does not feed it, because the predicted tick it re-runs
    /// already did. **Chosen, not measured.**
    pub(super) fn observe_lap(
        &mut self,
        core: &SimRace,
        cues: &mut Vec<oag_gameplay::cue::CueEvent>,
        slot: usize,
        outcome: &oag_race::Outcome,
        evaluated: &Evaluated,
    ) {
        let pair = std::mem::take(&mut self.view.pair_spoil[slot]);
        if self.draws() && core.watches_laps_of(slot) {
            self.view.raise_lap_messages(
                core,
                cues,
                slot,
                outcome,
                pair || lap_spoiling_contact(evaluated),
            );
        }
    }
}
