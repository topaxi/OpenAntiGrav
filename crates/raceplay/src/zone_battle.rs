//! Zone Battle in the race: the laws of `oag_race::zone_battle` and the barriers of
//! `oag_weapons::light_barrier`, wired to the craft.
//!
//! Evidence for every rule: `docs/ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md`. What is
//! this project's and not the original's:
//!
//! - **Damage is seen as a drop in energy over a tick**, which is the original's "any damage
//!   above 0" (`Ship_ApplyDamage`) read off the pool rather than off each call.
//! - **The perfect lap** is a completed lap with no damage, on the lap counter every craft
//!   carries (`Standing`), the first crossing excluded.
//! - **The barrel-roll award** pays on the roll's arm; the original's bit `0x800000` writer is
//!   unread.
//! - **A seat whose person is away** neither spends its bar nor takes the AI's multiplier: the
//!   craft is a person's ([`oag_gameplay::Controller::Away`]).
//!
//! An AI craft spends its bar by the original's law ([`oag_race::zone_battle::ai`]), through the
//! same boost and absorb a person's press takes.

use oag_gameplay::{Controller, MAX_SHIPS, Ship};
use oag_race::zone_battle::ai::{BARRIER_RANGE, Sight, Spend};
use oag_race::{Course, Mode};
use oag_weapons::light_barrier::Pool;

use crate::{Race, RaceSim};

/// What a Zone Battle race was loaded with: a constant of the load, not hashed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setup {
    /// `DuelStats.xml`'s gameplay block.
    pub stats: oag_tables::duel_stats::GamePlay,
    /// The race's skill row of the same file: how the AI spends and earns its bar.
    pub skill: oag_tables::duel_stats::Skill,
    /// The race table's `LightBarrier` block, `None` where the table authors none (no barrier
    /// is dropped then, and the load report says so).
    pub barrier: Option<oag_tables::weapons::LightBarrierStats>,
    /// What the player's boost stage wraps to past fourteen.
    pub stage_wrap_to: u8,
    /// The zone target the race starts on.
    pub target: u16,
}

impl RaceSim {
    /// The Zone Battle field, `None` off the mode.
    #[must_use]
    pub fn zone_battle(&self) -> Option<&oag_gameplay::ZoneBattleField> {
        self.world.zone_battle.as_ref()
    }

    /// The tuning this race's Zone Battle reads, `None` off the mode.
    #[must_use]
    pub fn zone_battle_stats(&self) -> Option<&oag_tables::duel_stats::GamePlay> {
        self.zone_battle_setup.as_ref().map(|setup| &setup.stats)
    }

    /// The fixed contact damage the mode replaces a wall's and a craft's with.
    pub(super) fn zone_battle_fixed_damage(&self) -> Option<oag_physics::FixedContactDamage> {
        self.zone_battle_setup
            .map(|setup| oag_physics::FixedContactDamage {
                wall: setup.stats.energy_damage_wall,
                ship: setup.stats.energy_damage_ship,
            })
    }

    /// The Zone-modes engine target for `slot` in a Zone Battle: `start + increment * n` with
    /// `n` the racer's whole zones (`ZoneBattle_UpdateCraftScore` stores `fctidz(zone)` to
    /// `craft+0x2d0` at `0x0006d364`, which `Craft_UpdateThrottle`'s Zone branch reads;
    /// `zone-battle-rules.md`, "The engine target"). `None` off the mode.
    #[must_use]
    pub fn zone_battle_auto_speed(&self, slot: usize) -> Option<f32> {
        let field = self.world.zone_battle.as_ref()?;
        let zone = self.zone?;
        let whole = field.rules.racers[slot].zone.max(0.0) as u32;
        Some(oag_race::zone::thrust(
            zone.start,
            zone.increment,
            u16::try_from(whole).unwrap_or(u16::MAX),
        ))
    }

    /// Records what `slot`'s step did that the rules read: its engine thrust (the passive
    /// gate) and a barrel roll's arm (a bar award).
    pub(super) fn note_zone_battle_step(&mut self, slot: usize, thrust: f32, roll_armed: bool) {
        let Some(setup) = self.zone_battle_setup else {
            return;
        };
        self.engine_thrust[slot] = thrust;
        let multiplier = self.zone_battle_multiplier(slot);
        if roll_armed && let Some(field) = self.world.zone_battle.as_mut() {
            field.rules.award(
                slot,
                setup.stats.score_barrel_roll,
                multiplier,
                &setup.stats,
            );
        }
    }

    /// A speed pad entered: `ScoreSpeedPad` on the bar.
    pub(super) fn zone_battle_pad(&mut self, slot: usize) {
        let Some(setup) = self.zone_battle_setup else {
            return;
        };
        let multiplier = self.zone_battle_multiplier(slot);
        if let Some(field) = self.world.zone_battle.as_mut() {
            field
                .rules
                .award(slot, setup.stats.score_speed_pad, multiplier, &setup.stats);
        }
    }

    /// BOOST for `slot`: the zones, and a barrier dropped behind the craft
    /// (`oag_weapons::light_barrier::Pool::drop_behind`).
    fn zone_battle_boost(&mut self, slot: usize) {
        let Some(setup) = self.zone_battle_setup else {
            return;
        };
        let player = slot == self.world.primary_slot();
        let ships = self.world.ship_count as usize;
        let Some(field) = self.world.zone_battle.as_mut() else {
            return;
        };
        let Some(boost) = field
            .rules
            .boost(slot, player, setup.stage_wrap_to, &setup.stats)
        else {
            return;
        };
        self.zone_spends[slot][Spend::Boost as usize] = Some(self.world.tick);
        let Some(field) = self.world.zone_battle.as_mut() else {
            return;
        };
        if boost.drops_barrier && setup.barrier.is_some() {
            field.barriers.drop_behind(
                slot as u8,
                &self.world.ships[slot],
                setup.stats.barriers_for_field(ships),
            );
        }
    }

    /// ABSORB for `slot`: energy `frac * max` and the shield for `ShieldTime`
    /// (`ZoneBattle_ApplyAbsorb`).
    fn zone_battle_absorb(&mut self, slot: usize) {
        let Some(setup) = self.zone_battle_setup else {
            return;
        };
        let Some(field) = self.world.zone_battle.as_mut() else {
            return;
        };
        let Some(frac) = field.rules.absorb(slot, &setup.stats) else {
            return;
        };
        self.zone_spends[slot][Spend::Absorb as usize] = Some(self.world.tick);
        let ship = &mut self.world.ships[slot];
        let dimensions = ship.handling.dimensions;
        oag_physics::damage::add(&mut ship.physics, &dimensions, frac * dimensions.shield);
        ship.raise_shield(setup.stats.shield_time);
        // What the pool holds now is not a drop to read as damage next tick.
        field.energy[slot] = ship.physics.shield;
    }

    /// Whether the AI plays `slot`'s bar: not a person's craft, one whose person is away
    /// included.
    fn zone_battle_ai(&self, slot: usize) -> bool {
        !self.world.person_flown(slot)
            && self.world.controllers.get(slot) != Some(&Controller::Away)
    }

    /// The factor on `slot`'s bar awards: its skill's `AttackBarMultiplier` for an AI craft, 1
    /// for a person's.
    fn zone_battle_multiplier(&self, slot: usize) -> f32 {
        match &self.zone_battle_setup {
            Some(setup) if self.zone_battle_ai(slot) => setup.skill.bar_multiplier,
            _ => 1.0,
        }
    }

    /// What an AI craft spends its bar on this tick ([`oag_race::zone_battle::ai`]).
    fn zone_battle_decide(&mut self, slot: usize, setup: &Setup) -> Option<Spend> {
        if !self.zone_battle_ai(slot) {
            return None;
        }
        let ship = &self.world.ships[slot];
        if !ship.active || ship.physics.craft_state != oag_physics::CraftState::Racing {
            return None;
        }
        let field = self.world.zone_battle.as_mut()?;
        let sight = Sight {
            bar: field.rules.frac(slot, &setup.stats),
            energy: ship.physics.shield,
            skill: &setup.skill,
            zone_trigger: setup.stats.zone_trigger,
            dt: self.dt,
        };
        let course = self.course.as_deref();
        let barriers = &field.barriers;
        field.ai[slot].decide(
            &sight,
            || course.is_some_and(|course| barrier_ahead(course, ship, barriers)),
            &mut self.world.rng,
        )
    }

    /// The field's half of a Zone Battle tick, after the standings: damage, deaths and
    /// respawns, laps, passive gain, the AI's spends, the barriers, the count-down and the win.
    pub(super) fn advance_zone_battle(&mut self) {
        let Some(setup) = self.zone_battle_setup else {
            return;
        };
        let stats = setup.stats;
        let dt = self.dt;
        let released = !oag_race::RaceState::thrust_gated(self.world.tick);
        let count = self.world.ship_count as usize;
        let Some(mut field) = self.world.zone_battle else {
            return;
        };
        for slot in 0..count {
            let multiplier = self.zone_battle_multiplier(slot);
            let ship = &mut self.world.ships[slot];
            if !ship.active {
                continue;
            }
            let racing = ship.physics.craft_state == oag_physics::CraftState::Racing;
            let energy = ship.physics.shield;
            if racing && energy < field.energy[slot] {
                field.rules.damaged(slot);
                field.lap_dirty[slot] = true;
            }
            // A death, once, as the craft goes down; its respawn's energy as it comes back.
            if !racing && !field.down[slot] {
                field.rules.death(slot, &stats);
            }
            if racing && field.down[slot] {
                let place = field.rules.place_of(slot);
                let max = ship.handling.dimensions.shield;
                ship.physics.shield = (stats.respawn_initial_shield[place] * max).min(max);
                field.lap_dirty[slot] = false;
            }
            field.down[slot] = !racing;
            field.energy[slot] = ship.physics.shield;

            let lap = ship.standing.lap;
            if lap > field.lap[slot] {
                if field.lap[slot] >= 1 && !field.lap_dirty[slot] {
                    field
                        .rules
                        .award(slot, stats.score_perfect_lap, multiplier, &stats);
                }
                field.lap_dirty[slot] = false;
            }
            field.lap[slot] = lap;

            if released && racing {
                field
                    .rules
                    .passive(slot, self.engine_thrust[slot], dt, multiplier, &stats);
            }
            self.engine_thrust[slot] = 0.0;
        }
        self.world.zone_battle = Some(field);

        for slot in 0..count {
            match self.zone_battle_decide(slot, &setup) {
                Some(Spend::Boost) => self.zone_battle_boost(slot),
                Some(Spend::Absorb) => self.zone_battle_absorb(slot),
                None => {}
            }
        }

        self.zone_battle_barriers(setup);

        let Some(field) = self.world.zone_battle.as_mut() else {
            return;
        };
        if released {
            field.rules.tick_target(dt);
        }
        field.rules.sort();
        if let Some(winner) = field.rules.winner() {
            let _ = winner;
            for slot in 0..oag_gameplay::MAX_PLAYERS {
                if self.world.person_flown(slot) {
                    self.world.race[slot].finished = true;
                }
            }
        }
    }

    /// The barriers' tick: hits, what each costs its victim, then the pool's ageing.
    fn zone_battle_barriers(&mut self, setup: Setup) {
        let Some(barrier) = setup.barrier else {
            return;
        };
        let stats = setup.stats;
        let count = self.world.ship_count as usize;
        let Some(mut field) = self.world.zone_battle else {
            return;
        };
        field.barriers.follow(&self.world.ships[..count]);
        let hits = field
            .barriers
            .test_hits(&self.world.ships[..count], barrier.trigger_radius);
        for hit in hits.into_iter().flatten() {
            let victim = usize::from(hit.victim);
            let ship = &mut self.world.ships[victim];
            let dimensions = ship.handling.dimensions;
            // The mode's own figure, written over the table's `damage`: not halved.
            oag_physics::damage::apply_weapon(
                &mut ship.physics,
                &dimensions,
                stats.energy_damage_barrier,
                oag_physics::DamageRules::default(),
            );
            ship.pending_slowdown += barrier.slowdown_time;
            field.rules.barrier_hit(victim, &stats);
            field.lap_dirty[victim] = true;
            field.energy[victim] = ship.physics.shield;
        }
        field.barriers.update(self.dt);
        self.world.zone_battle = Some(field);
    }

    /// Whether this race is a Zone Battle that has a winner.
    #[must_use]
    pub fn zone_battle_winner(&self) -> Option<usize> {
        self.world.zone_battle.as_ref()?.rules.winner()
    }

    /// The places a Zone Battle board reads, 1-based by slot: the rules' standings.
    #[must_use]
    pub(super) fn zone_battle_places(&self) -> Option<[u8; MAX_SHIPS]> {
        let field = self.world.zone_battle.as_ref()?;
        let mut places = [0u8; MAX_SHIPS];
        for (place, &slot) in field.rules.order[..usize::from(field.rules.count)]
            .iter()
            .enumerate()
        {
            places[usize::from(slot)] = place as u8 + 1;
        }
        Some(places)
    }
}

/// Whether a standing barrier, `ship`'s own included, is within [`BARRIER_RANGE`] ahead of it
/// (`ZoneBattle_FindBarrierAhead`, `0x0006bee8`): the gap along the track in `0..=range`, and
/// the straight line no longer than that gap, which drops a barrier off to the side.
///
/// The gap is taken between the two craft-fine track positions
/// ([`Course::progress_between`]): the straight-line test turns on fractions of a unit.
fn barrier_ahead(course: &Course, ship: &Ship, barriers: &Pool) -> bool {
    let from = ship.physics.body.position;
    let index = ship.standing.course_index.map(|index| index as usize);
    let mut own = None;
    barriers.live().iter().any(|barrier| {
        let straight = (barrier.position - from).length();
        if barrier.consumed || straight > BARRIER_RANGE {
            return false;
        }
        let Some(own) = *own.get_or_insert_with(|| course.progress_between(from, index)) else {
            return false;
        };
        // Searched from the middle of the range, so the window holds all of it.
        let hint = index.map(|index| course.advance(index, BARRIER_RANGE * 0.5));
        course
            .progress_between(barrier.position, hint)
            .is_some_and(|at| {
                let gap = crate::field::fold(at - own, course.length());
                (0.0..=BARRIER_RANGE).contains(&gap) && straight <= gap
            })
    })
}

impl crate::SimRace {
    /// Seconds since `slot`'s last `spend`, `None` before the first.
    pub(crate) fn zone_battle_spend_age(&self, slot: usize, spend: Spend) -> Option<f32> {
        let at = self.sim.zone_spends[slot][spend as usize]?;
        // A world put back to before the spend has not made it.
        Some(self.sim.world.tick.checked_sub(at)? as f32 * self.sim.dt)
    }

    /// `slot`'s fill, the fill a spend needs, and its last spend: the tick it was made on and the
    /// end of the bar it runs into. `None` off the mode.
    #[cfg(feature = "view")]
    pub(crate) fn zone_battle_bar(&self, slot: usize) -> Option<ZoneBattleBar> {
        use oag_hud::zone_battle::effects::End;
        let setup = self.sim.zone_battle_setup?;
        let field = self.sim.world.zone_battle.as_ref()?;
        let spends = &self.sim.zone_spends[slot];
        Some(ZoneBattleBar {
            fill: field.rules.frac(slot, &setup.stats),
            boost: field.rules.boost_label(slot, &setup.stats),
            trigger: setup.stats.zone_trigger,
            spend: [(Spend::Boost, End::Boost), (Spend::Absorb, End::Absorb)]
                .into_iter()
                .filter_map(|(spend, end)| Some((spends[spend as usize]?, end)))
                .max_by_key(|(tick, _)| *tick),
        })
    }
}

impl Race {
    /// A person's spends on their weapon buttons, each on its press: BOOST is fire and ABSORB
    /// is absorb, as [`Self::spend_pickup`] reads them (`docs/gameplay/race-modes.md`,
    /// "Zone Battle").
    // Out of line: inlined, it takes `Race::tick_body` past what a MIPS branch reaches.
    #[inline(never)]
    pub(super) fn spend_zone_battle(
        &mut self,
        slot: usize,
        snapshot: &oag_gameplay::InputSnapshot,
    ) {
        if self.core.sim.world.mode() != Mode::ZoneBattle
            || self.core.sim.world.ships[slot].physics.craft_state
                != oag_physics::CraftState::Racing
            || oag_race::RaceState::thrust_gated(self.core.sim.world.tick)
        {
            return;
        }
        if snapshot
            .buttons
            .is_pressed(oag_gameplay::input::Button::Square)
        {
            self.core.sim.zone_battle_boost(slot);
        } else if snapshot
            .buttons
            .is_pressed(oag_gameplay::input::Button::Circle)
        {
            self.core.sim.zone_battle_absorb(slot);
        }
    }
}

impl crate::SimRace {
    /// The places the results board, the HUD's place and a campaign medal read: a Zone Battle's
    /// standings by zone, every other mode's [`Self::places`] by track position. The drivers keep
    /// reading the track order.
    #[must_use]
    pub fn board_places(&self) -> [u8; oag_gameplay::MAX_SHIPS] {
        self.sim
            .zone_battle_places()
            .unwrap_or_else(|| self.places())
    }

    #[cfg(feature = "view")]
    /// What `slot`'s Zone Battle HUD shows ([`oag_hud::zone_battle`]); `None` off the mode.
    pub(crate) fn zone_battle_readout(
        &self,
        slot: usize,
        effects: &oag_hud::zone_battle::effects::Effects,
    ) -> Option<oag_hud::zone_battle::ZoneBattle> {
        self.sim.zone_battle_setup?;
        let field = self.sim.world.zone_battle.as_ref()?;
        let rules = &field.rules;
        let zone = rules.racers[slot].zone;
        let [boost, absorb] = effects.labels();
        let rows = rules.order[..usize::from(rules.count)]
            .iter()
            .filter_map(|&racer| {
                let racer = usize::from(racer);
                Some(oag_hud::zone_battle::Row {
                    team: self.outcome.row_teams.get(racer)?.clone(),
                    zone: rules.racers[racer].zone,
                    player: racer == slot,
                })
            })
            .collect();
        Some(oag_hud::zone_battle::ZoneBattle {
            zone,
            target: rules.target,
            started: !oag_race::RaceState::thrust_gated(self.sim.world.tick),
            strip: effects.strip(),
            boost,
            absorb,
            class_id: self
                .sim
                .zone_stages
                .and_then(|stages| stages.class_for(zone.max(0.0) as u16)),
            rows,
        })
    }
}

/// What the HUD's bar effects step on ([`oag_hud::zone_battle::effects::Effects::step`]).
#[cfg(feature = "view")]
#[derive(Debug, Clone, Copy)]
pub(crate) struct ZoneBattleBar {
    pub(crate) fill: f32,
    /// The fill a spend needs.
    pub(crate) trigger: f32,
    /// The zones a spend now would add.
    pub(crate) boost: f32,
    /// The last spend's tick and end.
    pub(crate) spend: Option<(u64, oag_hud::zone_battle::effects::End)>,
}
