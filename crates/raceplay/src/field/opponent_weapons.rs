//! The two things an opponent does with a pickup, and the one thing it does
//! about somebody else's.
//!
//! Split out of `field.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py` on the day the Plasma landed and took that
//! file to 1,017; a move, with no behaviour change. The seam is the one the
//! parent's own module doc already named - "the two things an opponent does
//! with a pickup" - and it is real: everything here asks *what should this
//! craft do with the weapon it is holding*, where everything left in the
//! parent is the line, the standings and who can see whom. Its tests stay in
//! `race/tests/field.rs` alongside the rest of the opponent coverage.
//!
//! **One pre-existing bug was fixed on the way**, and it is the second of its
//! kind in this subsystem: `fire_opponent_rocket`'s doc comment was stranded
//! above `fire_opponent_missile`, so the Rocket's paragraphs described the
//! Missile and the Rocket itself carried nothing. `Driver::drift` had the
//! identical fault, found the same way - by moving the code. Each comment is
//! back on its own function.

use super::*;
use oag_weapons::Craft as _;

impl RaceSim {
    /// Fires an opponent's Missile, once `RaceSim::opponent_decides` has decided to.
    ///
    /// Returns whether anything left the rails, so the caller knows whether to
    /// spend the pickup.
    ///
    /// **Two gates rather than one**, and they answer different questions.
    /// `RaceSim::opponent_decides` is the *driver's*: has the roll come up, with
    /// something in the shot's path. `RaceSim::fire_missile` then runs the
    /// *weapon's* - `Ship_AcquireLock`'s recovered window, cone and along-track
    /// screen - and declines if nothing is lockable.
    pub(crate) fn fire_opponent_missile(&mut self, slot: usize) -> bool {
        let Some(stats) = self
            .weapons
            .as_deref()
            .and_then(oag_tables::weapons::WeaponStats::missile)
        else {
            return false;
        };
        self.fire_missile(slot, &stats)
    }

    /// Fires an opponent's Rocket, once `RaceSim::opponent_decides` has decided to.
    ///
    /// Returns whether anything left the rails, so the caller knows whether to
    /// spend the pickup.
    ///
    /// **The owner is the firing slot, and that is the line to get right.** The
    /// player's path passes `0` because the player *is* slot 0; an opponent
    /// passing `0` would put rockets in the air owned by the player, which
    /// `projectile::step` would then fly straight through the player and
    /// detonate on whoever actually fired them.
    /// `an_opponents_rocket_is_owned_by_the_slot_that_fired_it` pins it.
    pub(crate) fn fire_opponent_rocket(&mut self, slot: usize) -> bool {
        let Some(stats) = self
            .weapons
            .as_deref()
            .and_then(oag_tables::weapons::WeaponStats::rocket)
        else {
            return false;
        };
        let release = self.rocket_release();
        let ship = &self.world.ships[slot];
        // `None` where the weapon table authors a speed per class and this
        // race's rung is outside them - the shot does not happen rather than
        // flying at a rung it was not tuned for.
        let Some(fired) = oag_weapons::projectile::fire_rocket(
            &mut self.world.projectiles,
            &ship.physics,
            &stats,
            &self.class,
            slot as u8,
            ship.armament.rockets,
            ship.launch_normal(),
            release,
        ) else {
            return false;
        };
        fired > 0
    }

    /// Launches an opponent's travelling wave, if its driver wants a shot now
    /// and none is already in flight.
    ///
    /// Returns whether the wave left, so the caller can leave the pickup in
    /// the craft's hands rather than cashing it in - the same `&&`-chain
    /// reason every other armed weapon here returns a `bool`.
    ///
    /// **The busy check comes first**, matching `Weapon_FireQuake`'s own -
    /// only one Quake can be in flight in the whole race, so a driver that
    /// wants to fire into an already-travelling wave simply keeps the
    /// pickup, the same as a full projectile pool would. Whether to fire is
    /// `RaceSim::opponent_decides`'s, as for every forward weapon; under the
    /// original's law the Quake is the one that needs nothing in its path.
    fn fire_opponent_quake(&mut self, slot: usize) -> bool {
        // Chosen, not measured: a driver that wants a Quake while a wave is up
        // keeps the pickup and asks again when it next decides, rather than arming
        // the request as a person's press does (`Held::quake_armed`).
        self.launch_quake(slot)
    }

    /// Fastens an opponent's beam onto whoever is in front of it, if its driver
    /// wants a shot now and nobody else's beam is up.
    ///
    /// Returns whether the beam went out, on the same `&&`-chain contract every
    /// other armed weapon here follows.
    ///
    /// **The busy check comes first**, matching `Weapon_FireLeachBeam`'s own
    /// world-wide pool cursor: one beam in the whole race, so a driver that
    /// wants to fire into somebody else's link keeps the pickup instead.
    ///
    /// # An opponent only fires this one with a lock, and that is chosen
    ///
    /// The player's own arm fires with or without a lock, because the original
    /// does - `Weapon_FireLeachBeam` claims the pool slot before it branches,
    /// and an unlocked beam is a 0.75-second no-op. **An opponent declines
    /// instead**, keeping the pickup until it has somebody to fasten onto.
    ///
    /// **Chosen, not measured**, and tuned for a better race rather than for
    /// fidelity - the licence `HANDOVER.md` records for opponent behaviour. Under
    /// the pool of eight, an unlocked beam no longer locks the weapon
    /// out of the race, since it holds one entry of the title's limit, but it still
    /// spends the opponent's pickup on nothing, and an opponent that holds the weapon
    /// until it can fasten onto somebody is a threat instead of a nuisance. So both
    /// stay: fire only with a lock, and hold the pickup (do not press) while the limit
    /// is reached. Not pressing is a choice the player has too, so neither is a cheat
    /// the player's physics lacks. No confidence score, because nothing was measured.
    fn fire_opponent_leach_beam(&mut self, slot: usize) -> bool {
        if self.leach_beams_at_limit() {
            return false;
        }
        let Some(stats) = self
            .weapons
            .as_deref()
            .and_then(oag_tables::weapons::WeaponStats::leach_beam)
        else {
            return false;
        };
        let count = self.world.ship_count as usize;
        let ship = &self.world.ships[slot];
        // The same window `RaceSim::sight_target` runs for the player, from the
        // craft's own position - the LeachBeam has no recovered launch offset to
        // measure from, so neither path invents one.
        let Some(target) = oag_weapons::projectile::missile::lock_window(
            &self.world.ships[..count],
            slot as u8,
            ship.physics.body.position,
            ship.physics.body.forward(),
            stats.lock_min_dist,
            stats.lock_max_dist,
            self.course.as_deref().map(oag_race::Course::length),
        ) else {
            return false;
        };
        // `LEACH`, the same locked-arm-only cue `Race::spend_pickup`'s own
        // LeachBeam case pushes - an opponent only ever fires this weapon
        // with a lock (this function's own gate, above), so there is no
        // unlocked arm to reach here at all.
        self.cues.push(oag_gameplay::cue::CueEvent::new(
            oag_gameplay::cue::Cue::Leach,
            slot,
        ));
        let beam = self.locked_leach_beam(slot as u8, target, &stats);
        self.arm_leach_beam(beam)
    }

    /// Puts one plasma bolt in the air for an opponent, if its driver wants a
    /// shot now.
    ///
    /// Returns whether anything left, so the caller can leave the pickup in the
    /// craft's hands rather than cashing it in - the `&&`-chain bug
    /// `an_opponent_that_declines_a_shot_does_not_absorb_the_pickup` covers.
    ///
    /// Whether to fire is `RaceSim::opponent_decides`'s. Under the original's law
    /// the Plasma differs from the Rocket in two read places only: its own
    /// `WeaponAIstats.xml` row and its own shot speed in the path test.
    fn fire_opponent_plasma(&mut self, slot: usize) -> bool {
        let Some(stats) = self
            .weapons
            .as_deref()
            .and_then(oag_tables::weapons::WeaponStats::plasma)
        else {
            return false;
        };
        let ship = &self.world.ships[slot];
        let Some((position, velocity)) =
            oag_weapons::projectile::plasma::launch(ship, &stats, &self.class)
        else {
            return false;
        };
        // The same wind-up the player's bolt takes - see
        // `Race::spend_pickup`'s Plasma arm and
        // `oag_weapons::projectile::plasma::CHARGE_SECONDS`. An opponent's
        // charging bolt occupies the array the same way, so the
        // "none already in flight" gate above sees it.
        self.world.projectiles.charge_up(
            position,
            velocity,
            slot as u8,
            oag_weapons::projectile::plasma::CHARGE_SECONDS,
        )
    }

    /// Throws an opponent's blade, if its driver wants a shot now.
    ///
    /// Returns whether anything left, for [`RaceSim::fire_opponent_plasma`]'s
    /// reason; whether to throw is `RaceSim::opponent_decides`'s.
    ///
    /// **The coin is drawn from the world's generator here exactly as it is on
    /// the player's path**, and only once there is room in the array - see
    /// `Race::spend_pickup`'s Shuriken arm, whose ordering this mirrors line for
    /// line. A driver that declines the shot draws nothing at all, so the
    /// generator stream does not depend on how many opponents happened to be
    /// holding a Shuriken this tick.
    fn throw_opponent_shuriken(&mut self, slot: usize) -> bool {
        let Some(stats) = self
            .weapons
            .as_deref()
            .and_then(oag_tables::weapons::WeaponStats::shuriken)
        else {
            return false;
        };
        if self.world.projectiles.live() >= oag_weapons::projectile::MAX_PROJECTILES {
            return false;
        }
        let Some(thrown) = oag_weapons::projectile::shuriken::fire(
            &mut self.world.projectiles,
            &self.world.ships[slot],
            &stats,
            &self.class,
            &mut self.world.rng,
            slot as u8,
        ) else {
            return false;
        };
        if thrown {
            self.cues.push(oag_gameplay::cue::CueEvent::new(
                oag_gameplay::cue::Cue::ShurikenLaunch,
                slot,
            ));
        }
        thrown
    }
}

impl Race {
    /// What an opponent does with a pickup it is holding.
    ///
    /// # When a forward weapon fires or is absorbed is the original's; the rest is policy
    ///
    /// **`WeaponAi_DecideFireOrAbsorb` (`0x088518b4`) is ported**, fire
    /// and absorb halves:
    /// `RaceSim::opponent_decides` asks `oag_ai::weapon_ai` for the Rocket,
    /// Missile, Plasma, Shuriken, LeachBeam, Repulser, Quake and Shield, on the odds out
    /// of the title's `WeaponAIstats.xml`, and falls back to
    /// `oag_ai::Driver::wants_to_fire` (fire only) where that file was not
    /// read. See `docs/ghidra/functions/psp-pulse-usa/weapon-ai.md`.
    /// Everything below that is not one of those is still this project's own:
    ///
    /// - **Turbo is fired once the stretch its boost covers is clear**: the
    ///   driver not braking, nobody close ahead, and `Driver::affords_boost`
    ///   on the plan and the corner model. A turbo spent into a corner is a
    ///   turbo spent into a wall. The original fires it on the roll alone;
    ///   this gate is chosen. It arms that craft's own boost plume, the same
    ///   reuse the player's Turbo makes of the speed pad's visual.
    /// - **A forward weapon is fired or absorbed when `RaceSim::opponent_decides`
    ///   says so**, and kept rather than spent when it says hold, or when the
    ///   weapon itself declines (no lock, no authored stats, no free slot).
    /// - **An Autopilot flies the original's player driver for its `time` at
    ///   VENOM and FLASH and is absorbed at RAPIER and PHANTOM**, a choice: the
    ///   original's field never fires one outside an Eliminator. The rule is
    ///   the title's `oag_title::RaceDefaults::opponent_autopilot` at the
    ///   race's class, measured faster on every class and, at RAPIER and
    ///   PHANTOM, less safe (`docs/gameplay/ai.md`);
    ///   `RaceSim::set_opponent_autopilot` overrides it.
    ///   It is named here rather than left to fall through the default below,
    ///   because "no effect by design" and "no arm written yet" must not look
    ///   the same in this file.
    /// - **A Mine or a Bomb is dropped when somebody is close behind**, on
    ///   `oag_ai::Driver::wants_to_drop`, and the pickup is **not** spent on the
    ///   tick it is taken: a cluster comes out over half a second and the craft
    ///   holds the weapon until the last one is laid. This is the one arm that
    ///   returns rather than falling to the bottom of the function.
    /// - **A declined shot keeps the pickup**, on every armed weapon; only the
    ///   original's own absorb roll above, or under this project's own law the stale
    ///   absorb below, turns it into energy. Each arm
    ///   was `weapon == X && self.fire_x(..)`, so a helper returning `false` -
    ///   the ordinary "not this tick" answer, nineteen ticks in twenty - made the
    ///   *condition* false and fell into the absorb branch. An opponent cashed
    ///   every weapon in for energy on the tick it collected it and essentially
    ///   never fired one.
    /// - **Everything else is absorbed**, which pays energy into the pool and is
    ///   a real effect rather than a discard. It is also what a cautious human
    ///   does with a weapon they cannot aim, and the remaining six cannot be
    ///   aimed: they need a lock, a beam or a mechanic nothing has read.
    ///
    /// **Then, under this project's own fire law, a weapon the arm declined this tick**
    /// and held unused too long is traded for energy just before an armed pad, so the
    /// slot takes the next pickup (`RaceSim::absorbs_stale`). After the arm, not before:
    /// a Turbo on the straight by the pad boosts rather than going into the pool. A
    /// mod's own pickup is never absorbed.
    pub(crate) fn spend_opponent_pickup(
        &mut self,
        slot: usize,
        controls: &oag_physics::ShipControls,
        field: &oag_ai::Field,
    ) {
        if !self.core.may_use_pickup(slot) {
            return;
        }
        let held = self.core.sim.world.ships[slot].pickup.weapon;
        self.use_opponent_pickup(slot, controls, field);
        let Some(weapon) = held else {
            return;
        };
        if matches!(weapon, oag_tables::weapons::Weapon::Extension(_))
            || self.core.sim.world.ships[slot].pickup.weapon != held
            || !self.core.sim.absorbs_stale(slot, weapon, field)
        {
            return;
        }
        let absorb = self.core.sim.absorb_figure(slot, weapon);
        self.core.sim.absorb_opponent_pickup(slot, absorb);
    }

    /// [`Self::spend_opponent_pickup`]'s weapon arms: what `slot` does with the weapon
    /// it holds this tick.
    fn use_opponent_pickup(
        &mut self,
        slot: usize,
        controls: &oag_physics::ShipControls,
        field: &oag_ai::Field,
    ) {
        // Before anything returns: it advances this craft's weapon-AI clocks.
        let decision = self.core.sim.opponent_decides(slot, field);
        // **A finished craft fires nothing.** The original's weapon AI runs on, but
        // `Ship_FireHeldWeapon` refuses unless the craft's race state is 1, and a craft
        // goes to 2 at its last crossing (`docs/ghidra/functions/psp-pulse-usa/weapon-ai.md`,
        // "A finished craft does not fire").
        if self.core.sim.world.ships[slot].standing.finished() {
            return;
        }
        if let Some(pace) = self.core.sim.spending_pace()
            && self.core.sim.world.ships[slot].weapon_ai.held_ticks < pace.hold_ticks
        {
            return;
        }
        let fires = decision == oag_ai::weapon_ai::Decision::Fire;
        let Some(weapon) = self.core.sim.world.ships[slot].pickup.weapon else {
            return;
        };
        // A score Eliminator's Mine, Bomb or Cannon held past the title's stale time, and not
        // mid-drop, goes on the Shield (`crate::score_pace`).
        if let Some(stale) = self
            .core
            .sim
            .spending_pace()
            .and_then(|pace| pace.stale_ticks)
            && matches!(
                weapon,
                oag_tables::weapons::Weapon::Mine
                    | oag_tables::weapons::Weapon::Bomb
                    | oag_tables::weapons::Weapon::Cannon
            )
            && self.core.sim.world.ships[slot].pickup.dropping == 0
            && self.core.sim.world.ships[slot].weapon_ai.held_ticks >= stale
        {
            self.eliminator_absorb(slot);
            return;
        }
        // A simulation mod's own pickup: the driver asks to fire it wherever it would
        // fire a Turbo (the Turbo's own gate below, on the Turbo's boost time), every tick
        // that gate passes, and never absorbs it. What a fire does is the mod's.
        let extension = match weapon {
            oag_tables::weapons::Weapon::Extension(kind) => Some(kind),
            _ => None,
        };
        // A module that drives its own AI decision is raised nothing: it reads the
        // observation (progress, place, course) and clears the pickup itself.
        if extension.is_some_and(|kind| self.core.sim.extensions.guest_drives_ai_pickup(kind)) {
            return;
        }
        let looked_up = if extension.is_some() {
            oag_tables::weapons::Weapon::Turbo
        } else {
            weapon
        };
        // Looked up and copied out before the branches, so the borrow of
        // `self.core.sim.weapons` ends here: the Rocket arm needs `&mut self` to put
        // anything in the air, and every one of these returns an owned value.
        let Some((simple, absorb)) = self.core.sim.weapons.as_deref().map(|weapons| {
            (
                weapons.simple(looked_up),
                self.core.sim.absorb_figure(slot, looked_up),
            )
        }) else {
            return;
        };
        // **The original's absorb half** (`WeaponAi_DecideFireOrAbsorb`), only ever
        // answered under `FireLaw::Original`.
        if decision == oag_ai::weapon_ai::Decision::Absorb && extension.is_none() {
            // An Eliminator's absorb spends the weapon on the Shield, as the player's does.
            if !self.core.sim.world.mode().pickups_absorb() {
                self.eliminator_absorb(slot);
                return;
            }
            self.core.sim.absorb_opponent_pickup(slot, absorb);
            return;
        }

        if looked_up == oag_tables::weapons::Weapon::Turbo {
            // Full throttle means the speed target is not asking it to slow for
            // anything it can see, which is the only "is this a straight?" this
            // engine has. **The controls the driver chose this tick**, not
            // `ShipState::thrust`: that is written by `controls::update` inside
            // the step, which has not run yet, so it still holds last tick's
            // value here.
            // **`> 0.0`, not `>= 1.0`.** `Driver::caution` scales the throttle
            // down by an arbitrary fraction when a craft is closing on one
            // ahead, so an exact comparison against full throttle would have a
            // craft silently stop using Turbo the moment anybody was within
            // forty-five units of its nose. What this asks is the question it
            // always meant: is the speed target letting it accelerate, or is it
            // lifting for a corner.
            let on_a_straight = controls.thrust > 0.0;
            // Held past `RaceSim::set_held_weapon_fires_after`'s time, a Turbo is absorbed,
            // not forced past the gates below: a boost into a corner is a craft in the
            // wall. Absorbing frees the slot for another pad (`docs/gameplay/ai.md`, "The
            // aim gates are tuning, and a held weapon may be forced").
            if extension.is_none() && self.core.sim.held_too_long(slot) {
                self.core.sim.absorb_opponent_pickup(slot, absorb);
                return;
            }
            let Some(simple) = simple else {
                return;
            };
            if !on_a_straight {
                return;
            }
            // **And clear over the distance the boost itself covers**, which is
            // not the distance the driver was looking at. Its braking horizon is
            // built from the speed it is doing now, so a craft that fires a
            // Turbo at 126 arrives at the next corner doing 270 having checked
            // 160 units ahead. Measured on `16_Track`: one craft in a field of
            // seven did exactly that and left the circuit, and it never touched
            // a wall on the way - see `docs/gameplay/ai.md`.
            // **And not into the back of somebody.** A separate condition from
            // the throttle above, deliberately: coupling the two through
            // `Driver::caution`'s fractional lift would make this depend on how
            // hard the craft happened to be lifting rather than on whether
            // there is anyone there.
            if let Some(ahead) = field.ahead
                && ahead.gap < TURBO_CLEARANCE
            {
                return;
            }
            let ship = &self.core.sim.world.ships[slot];
            let speed = ship
                .physics
                .body
                .linear_velocity
                .dot(ship.physics.body.forward())
                .max(0.0);
            // **Additive**: the boost is thrust on top of the cap, so fired slow
            // it still ends fast (`TURBO_GAIN`).
            let boosted = speed + TURBO_GAIN;
            // **Against the plan the driver follows, on this hull**, as
            // `Race::step_opponents` builds its context. Asking the corner model
            // with no plan and no yaw ceiling passed five of eight Turbos that put a lone Ace into a wall
            // (`docs/gameplay/ai.md`, "The Turbo gate reads the plan").
            let route = ship.driver.branching.route;
            let context = oag_ai::Context {
                air_trim: 0.0,
                pack_lead: None,
                line: self.core.sim.line_of(slot),
                tuning: &self.core.sim.ai_tuning,
                pilot: &self.core.sim.ai_pilots[slot],
                field,
                yaw_ceiling: Some(oag_ai::hull_yaw_ceiling(&ship.handling, &ship.physics.body)),
                airbrakes: None,
                // The original's driver follows none, and a race it flies learns none.
                plan: (!self.core.sim.original_ai_active())
                    .then(|| {
                        super::routes::plan_for(
                            &self.core.sim.routes,
                            self.core.sim.speed_plan.as_deref(),
                            super::speed_plan::hull_of(
                                &self.core.sim.hull_plans,
                                self.core.sim.hull_index(slot),
                            ),
                            route,
                        )
                    })
                    .flatten(),
            };
            let ticks = simple.time * 60.0;
            // What holds this hull to the road over a crest and what pulls it down off one,
            // as `oag_physics::passive::gravity` scales them.
            let (ground_scale, air_scale) = match self.core.sim.class_gravity_term {
                oag_physics::passive::ClassGravityTerm::Grounded => {
                    (self.core.sim.class_gravity_scale, 1.0)
                }
                oag_physics::passive::ClassGravityTerm::Airborne => {
                    (1.0, self.core.sim.class_gravity_scale)
                }
            };
            let gravity = oag_ai::Gravity {
                grounded: ship.handling.physical.normal_gravity * ground_scale,
                flight: ship.handling.physical.flight_gravity * air_scale,
            };
            if !ship
                .driver
                .affords_boost(&context, boosted, ticks, Some(gravity))
            {
                return;
            }
            if let Some(kind) = extension {
                self.core.sim.extensions.pickup_used(slot, kind, false);
                return;
            }
            self.core.sim.world.ships[slot].physics.turbo_timer = simple.time;
            // And its own plume, the same reuse the player's Turbo makes of it -
            // an opponent's boost has to be visible from behind, or the field
            // gains speed with nothing on screen saying why.
            #[cfg(feature = "fx")]
            self.boost_plume(slot);
        } else if weapon == oag_tables::weapons::Weapon::Rocket {
            // **The `if` is inside the arm, not `&&`ed onto its condition**, and
            // that is the whole of finding an opponent that never fired. As an
            // `&&` a declined shot made the *condition* false and fell through to
            // the absorb branch below, so the craft cashed the Rocket in for
            // energy on the first tick it chose not to shoot - which, at a
            // `TRIGGER_RATE` of `0.05`, is nineteen ticks in twenty and so
            // effectively the tick it collected it. The comment that used to sit
            // here claimed the opposite in as many words. See
            // `an_opponent_that_declines_a_shot_does_not_absorb_the_pickup`.
            if !fires || !self.core.sim.fire_opponent_rocket(slot) {
                // No target, no authored rocket or no free slot. Keep it - the
                // same rule the player's path follows, which is a `match` with
                // early returns and always did.
                return;
            }
        } else if weapon == oag_tables::weapons::Weapon::Missile {
            if !fires || !self.core.sim.fire_opponent_missile(slot) {
                return;
            }
        } else if weapon == oag_tables::weapons::Weapon::Plasma {
            if !fires || !self.core.sim.fire_opponent_plasma(slot) {
                return;
            }
        } else if weapon == oag_tables::weapons::Weapon::Shuriken {
            if !fires || !self.core.sim.throw_opponent_shuriken(slot) {
                return;
            }
        } else if weapon == oag_tables::weapons::Weapon::Quake {
            if !fires || !self.core.sim.fire_opponent_quake(slot) {
                return;
            }
        } else if weapon == oag_tables::weapons::Weapon::Repulser {
            if !fires || !self.core.sim.fire_repulser(slot) {
                return;
            }
        } else if weapon == oag_tables::weapons::Weapon::LeachBeam {
            if !fires || !self.core.sim.fire_opponent_leach_beam(slot) {
                return;
            }
            self.raise_leach_shield(slot);
        } else if weapon == oag_tables::weapons::Weapon::Shield {
            // `WeaponAi_ScoreShield` decides under the original's law
            // (`oag_ai::weapon_ai::Setup::Shield`): a hold keeps it, an absorb went above,
            // a fire raises it as the player's press does, wasted into a running one
            // (`Shield_Fire`, `0x08861568`). Under this project's own law it goes up
            // against a threat the craft can see (`oag_ai::Driver::raises_shield`).
            let raise = match self.core.sim.fire_law() {
                crate::field::FireLaw::Original => fires,
                // Not into a running one: that would waste it.
                crate::field::FireLaw::Ours => {
                    self.core.sim.world.ships[slot].physics.shield_pickup_timer <= 0.0
                        && self.core.sim.raises_shield(slot, field)
                }
            };
            if !raise {
                return;
            }
            let Some(simple) = simple else {
                return;
            };
            let seconds = self.core.sim.shield_pickup_seconds(slot, simple.time);
            let ship = &mut self.core.sim.world.ships[slot];
            if ship.physics.shield_pickup_timer <= 0.0 {
                ship.raise_shield(seconds);
                #[cfg(feature = "fx")]
                self.shield_activate(slot);
            }
        } else if weapon == oag_tables::weapons::Weapon::Autopilot {
            // Absorbed, unless the class's switch hands the craft to the
            // original's player driver (`RaceSim::set_opponent_autopilot`).
            if !self.core.sim.engage_opponent_autopilot(slot) {
                self.core.sim.absorb_opponent_pickup(slot, absorb);
                return;
            }
            let seconds = self.core.sim.world.ships[slot].autopilot_timer;
            self.raise_weapon_shield(slot, seconds);
        } else if weapon == oag_tables::weapons::Weapon::Disruptor {
            if !self.fire_opponent_disruptor(slot, field) {
                return;
            }
        } else if matches!(
            weapon,
            oag_tables::weapons::Weapon::Mine | oag_tables::weapons::Weapon::Bomb
        ) {
            // **Neither branch spends the pickup here.** A drop that starts keeps
            // the weapon in the slot until the last charge is laid, which is
            // recovered; a drop that is declined keeps it for the reason above.
            // So this arm returns either way.
            self.drop_opponent_mines(weapon, slot, field, fires);
            return;
        } else if weapon == oag_tables::weapons::Weapon::Cannon {
            // **Named here rather than left to fall through to absorb, and
            // for a different reason than the Autopilot's.** The Cannon is the
            // one weapon that does not fire off the press edge at all - not for
            // the player either. `Weapon_RequestFire`'s bit `0x2000` is
            // dispatched by nothing; `Cannon_UpdateReload` (`0x0883f424`) reads
            // the *held* half of the same button and arms bit `0x4000`, which is
            // what `Weapons_DispatchFire` actually dispatches. So this arm has
            // nothing to do on the tick the pickup lands, and
            // `Race::advance_cannons` - which runs every slot, not just the
            // player's - does the firing on every tick after it. See
            // `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`.
            //
            // Keeping the pickup rather than absorbing it is therefore not
            // conservatism any more: the craft has to go on holding the weapon
            // for `advance_cannons` to spend it, exactly as the Mine's arm above
            // holds one for the length of its cluster.
            return;
        } else {
            // **Anything not named above falls through to absorb**, which is how
            // a weapon added to `pickup::IMPLEMENTED` without an arm reaches a
            // craft as a pickup that quietly turns into energy. `oag_gameplay`'s
            // `IMPLEMENTED` and this chain have to grow together, and
            // `every_implemented_weapon_has_a_fire_arm_on_both_paths` is what
            // makes that fail loudly.
            // **In the Eliminator an opponent keeps the weapon**: see
            // `RaceSim::absorb_opponent_pickup`.
            self.core.sim.absorb_opponent_pickup(slot, absorb);
            return;
        }
        // The fire request the original announces (`Weapon_AnnounceIncoming`): one per
        // spent pickup. Turbo, Autopilot, the Disruptor and a mod's own earn no warning.
        #[cfg(feature = "hud")]
        self.core.note_incoming_fire(slot, weapon);
        // `Held::take` for the same reason `Race::spend_pickup` uses it: the
        // Mine/Bomb arm above always returns before here, so this is
        // defensive rather than reachable today, but a direct field write
        // would silently stop being safe the day that stops being true.
        self.core.sim.world.ships[slot].pickup.take();
    }
}

impl RaceSim {
    /// Absorbs `slot`'s held pickup, paying `absorb` energy into its pool.
    ///
    /// **In the Eliminator this keeps the weapon.** An absorb there pays no energy: the
    /// original's law spends the weapon on the Shield before it gets here
    /// (`Race::eliminator_absorb`), and what is left are absorbs of this project's own
    /// (a boost held too long, a stale weapon before a pad).
    fn absorb_opponent_pickup(&mut self, slot: usize, absorb: Option<f32>) {
        if !self.world.mode().pickups_absorb() {
            return;
        }
        let Some(amount) = absorb else {
            return;
        };
        if self.world.ships[slot].armament.can_absorb {
            let dimensions = self.world.ships[slot].handling.dimensions;
            oag_physics::damage::add(&mut self.world.ships[slot].physics, &dimensions, amount);
        }
        self.world.ships[slot].pickup.take();
    }
}

impl Race {
    /// Starts an opponent's mine drop, if its driver wants one now.
    ///
    /// Returns whether a drop began, so the caller can leave the pickup in the
    /// craft's hands - unlike every other opponent arm, this one is not finished
    /// on the tick it is taken. `RaceSim::lay_mines` runs the rest of it and clears
    /// the slot when the cluster is out.
    ///
    /// # An opponent uses the *behind* gate, and the player uses none
    ///
    /// The asymmetry is the same one the Rocket and the Missile already have and
    /// it is not a policy about the weapon: a human decides when to drop by
    /// pressing the button, and `oag_ai::Driver::wants_to_drop` is what stands in
    /// for that decision. What it is *not* is a rule about mines that the player
    /// is being let off - see that function, whose gates are the forward
    /// weapon's with the aiming taken out.
    ///
    /// Under the original's law `fires` is the decision already taken
    /// ([`RaceSim::opponent_decides`]) and those gates are not asked.
    fn drop_opponent_mines(
        &mut self,
        weapon: oag_tables::weapons::Weapon,
        slot: usize,
        field: &oag_ai::Field,
        fires: bool,
    ) -> bool {
        let Some(weapons) = self.core.sim.weapons.as_deref() else {
            return false;
        };
        let counts = self.core.sim.world.ships[slot].armament;
        let Some(drop) = oag_weapons::projectile::mine::Drop::for_weapon(weapon, weapons, counts)
        else {
            // The table authors no block for this weapon, so nothing to lay.
            // Falls through to absorb, which is the right answer for a pickup
            // that cannot be spent.
            return false;
        };
        let ship = &self.core.sim.world.ships[slot];
        let pilot = self.core.sim.firing_pilot(slot);
        let context = oag_ai::Context {
            air_trim: 0.0,
            pack_lead: None,
            line: self.core.sim.line_of(slot),
            tuning: &self.core.sim.ai_tuning,
            pilot: &pilot,
            field,
            yaw_ceiling: None,
            airbrakes: None,
            plan: None,
        };
        let drops = if self.core.sim.original_law_spends_all() {
            fires
        } else {
            ship.driver.wants_to_drop(&context).is_some()
        };
        if !drops {
            // Nobody behind worth laying them for, or the trigger did not roll.
            // **Keep the pickup rather than absorb it** - the same rule the
            // Rocket and the Missile follow when they decline a shot, and the
            // reason this returns `false` into an `&&` whose right-hand side is
            // the whole action.
            return false;
        }
        #[cfg(feature = "hud")]
        let started = !self.core.sim.world.ships[slot].pickup.is_dropping();
        self.core.sim.world.ships[slot]
            .pickup
            .begin_drop(drop.count);
        // One announcement per drop that starts: not per mine laid, and not for a re-roll
        // while a cluster is out. Chosen, not measured: the original announces on every press
        // (`docs/ghidra/functions/psp-pulse-usa/hud-incoming-warnings.md`, "Wired in the engine").
        #[cfg(feature = "hud")]
        if started {
            self.core.note_incoming_fire(slot, weapon);
        }
        true
    }
}

impl RaceSim {
    /// Whether `slot` puts its held Shield up now under [`crate::FireLaw::Ours`].
    fn raises_shield(&self, slot: usize, field: &oag_ai::Field) -> bool {
        let context = oag_ai::Context {
            air_trim: 0.0,
            pack_lead: None,
            line: self.line_of(slot),
            tuning: &self.ai_tuning,
            pilot: &self.ai_pilots[slot],
            field,
            yaw_ceiling: None,
            airbrakes: None,
            plan: None,
        };
        self.world.ships[slot]
            .driver
            .raises_shield(&context, self.threat_to(slot, field))
    }

    /// How far off the nearest threat a raised Shield would stop is, for `slot`, in
    /// units: a shot in flight closing on it, a charge on its line it would trip
    /// (`oag_ai::Field::hazard`, [`Self::hazard_for`]), a Quake wave rolling toward it,
    /// a LeachBeam fastened to it (`0.0`). What a player sees coming, and what the
    /// incoming-fire warning shows (`docs/gameplay/ai.md`, "Our fire law uses what it
    /// holds").
    pub(crate) fn threat_to(&self, slot: usize, field: &oag_ai::Field) -> Option<f32> {
        use oag_tables::weapons::Weapon;
        let mine = &self.world.ships[slot];
        let body = &mine.physics.body;
        let mut nearest = field.hazard.map(|hazard| hazard.distance);
        let mut consider = |distance: f32| {
            if nearest.is_none_or(|best| distance < best) {
                nearest = Some(distance);
            }
        };
        for shot in &self.world.projectiles.slots {
            let Some(kind) = shot.kind else { continue };
            if usize::from(shot.owner) == slot
                || !matches!(
                    kind,
                    Weapon::Rocket
                        | Weapon::Missile
                        | Weapon::Plasma
                        | Weapon::Shuriken
                        | Weapon::Cannon
                )
            {
                continue;
            }
            let to_me = body.position - shot.position;
            if (shot.velocity - body.linear_velocity).dot(to_me) <= 0.0 {
                continue;
            }
            consider(to_me.length());
        }
        if let Some(wave) = &self.world.quake
            && usize::from(wave.owner) != slot
            && !wave.hit[slot]
            && let (Some(course), Some(progress)) = (self.course.as_deref(), mine.standing.progress)
        {
            let length = course.length();
            for front in self
                .quake_fronts_at(wave, body.position)
                .into_iter()
                .flatten()
            {
                let mut gap = (progress - front) * wave.direction;
                if length > 0.0 {
                    while gap < 0.0 {
                        gap += length;
                    }
                    while gap >= length {
                        gap -= length;
                    }
                }
                consider(gap);
            }
        }
        if self.world.leach_beams.iter().flatten().any(|beam| {
            usize::from(beam.target) == slot
                && usize::from(beam.owner) != slot
                && beam.kind == oag_weapons::projectile::leach_beam::Kind::Locked
        }) {
            consider(0.0);
        }
        nearest
    }

    /// The nearest laid charge `slot` should steer around, if any.
    ///
    /// **This is the half that knows what a weapon is**, which is why it is here
    /// and not in `oag-ai`: that crate is handed plain numbers and dodges what it
    /// is told about. See [`oag_ai::Hazard`].
    ///
    /// # What counts as a threat, and why it is the trigger radius
    ///
    /// A charge is reported when all four hold:
    ///
    /// 1. **It is a laid charge**, not something in flight. A rocket cannot be
    ///    steered around - by the time a driver could react it has arrived - and
    ///    pretending otherwise would be a dodge that never works.
    /// 2. **It is not this craft's own, or is its own and past the exemption.**
    ///    `projectile::mine::triggered_by` exempts the owner only for
    ///    `OWNER_EXEMPT_SECONDS`, so a craft's own cluster is harmless to it
    ///    for that half second and a hazard like anyone's after it.
    /// 3. **It is ahead**, along this craft's own forward axis, inside
    ///    `oag_ai::avoidance::LOOKAHEAD`.
    /// 4. **It is close enough across to be tripped**: within the charge's own
    ///    authored `trigger_radius` plus half a hull. **Not `blastradius`** - a
    ///    mine's blast is wider than a Pulse lane, so a driver told to leave it
    ///    would swerve into the scenery and take the hit anyway. Missing the
    ///    trigger means the charge never goes off at all, and that is a dodge a
    ///    craft can actually make.
    ///
    /// # Nearest wins, and ties break by slot
    ///
    /// The array is walked in index order and a strictly-nearer charge replaces
    /// the incumbent, so two charges at exactly equal distance resolve to the
    /// lower slot. That is the same rule every other search in this file
    /// follows and it is what keeps the result out of the hands of float noise -
    /// see `docs/architecture/determinism.md`.
    pub(crate) fn hazard_for(
        &self,
        slot: usize,
        forward: oag_core::math::Vec3,
        right: oag_core::math::Vec3,
        occupied: oag_weapons::projectile::Occupied,
    ) -> Option<oag_ai::Hazard> {
        let radii = oag_weapons::projectile::TriggerRadii::from_table(self.weapons.as_deref());
        let origin = self.world.ships[slot].physics.body.position;
        // Half the hull's width, so a charge the craft would clip with a wingtip
        // counts as much as one it would drive over.
        let half_width = self.world.ships[slot].handling.dimensions.width * 0.5;

        let mut best: Option<oag_ai::Hazard> = None;
        for charge in self.world.projectiles.among(occupied) {
            let Some(kind) = charge.kind else { continue };
            if charge.owner as usize == slot
                && charge.age < oag_weapons::projectile::mine::OWNER_EXEMPT_SECONDS
            {
                continue;
            }
            let Some(trigger_radius) = radii.get(kind) else {
                // Not a laid charge - or one whose weapon the table does not
                // author, which cannot be tripped and so is not a threat.
                continue;
            };
            let to_it = charge.position - origin;
            let distance = to_it.dot(forward);
            if distance <= 0.0 || distance >= oag_ai::AVOIDANCE_LOOKAHEAD {
                continue;
            }
            let offset = to_it.dot(right);
            if offset.abs() > trigger_radius + half_width {
                continue;
            }
            if best.is_none_or(|best| distance < best.distance) {
                best = Some(oag_ai::Hazard { distance, offset });
            }
        }
        best
    }
}
