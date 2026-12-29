//! When an opponent fires the forward weapon it holds: the original's law,
//! measured and handed to `oag_ai::weapon_ai`, or this project's own.
//!
//! The law is `oag_ai`'s; what lives here is everything it reads off the race -
//! the gaps, the player, the craft in the shot's path, the authored odds - and
//! the switch between the two laws, which follows the driver: the original's
//! driver fires on the original's law, this project's on its own (ADR-0110).

use super::*;
use oag_ai::weapon_ai::{Decision, Mover, Odds, Setup, Situation, target_in_path};
use oag_tables::weapons::Weapon;
use oag_title::weapons::{MissingEliminatorRow, OpponentFire};

/// Which rule decides when an opponent fires a forward weapon.
///
/// **The law follows the driver** (ADR-0110): opponents the original's recovered
/// driver flies ([`RaceSim::use_original_ai`]) fire on [`Self::Original`], and
/// opponents this project's driver flies (`--ai ours`, or any fallback to it) fire
/// on [`Self::Ours`], on every title. The original's driver falls back to
/// [`Self::Ours`] only where the title's `WeaponAIstats.xml` did not read, because
/// [`Self::Original`] has no odds to roll without it. [`RaceSim::set_fire_law`]
/// overrides the rule for a sweep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FireLaw {
    /// `oag_ai::Driver::wants_to_fire`: this project's own gate - a craft
    /// noticed ahead inside 200 units and a cone, straight road between - and
    /// a per-tick trigger roll. **Chosen, not measured.** A Shield goes up against a
    /// threat (`oag_ai::Driver::raises_shield`), and a weapon held unused is absorbed
    /// before the next armed pad (`oag_ai::Driver::absorbs_stale`). What this project's
    /// driver fires on, and the original's driver where `WeaponAIstats.xml` did not read.
    Ours,
    /// `oag_ai::weapon_ai`: `WeaponAi_DecideFireOrAbsorb`'s fire half, read
    /// off `BOOT.BIN` (`docs/ghidra/functions/psp-pulse-usa/weapon-ai.md`).
    /// What the original's driver fires on wherever the odds it needs were read.
    Original,
}

impl RaceSim {
    /// Overrides the fire law whichever driver flies, for the sweep that measures
    /// it. `Original` without a weapon-AI table to read falls back to `Ours`.
    pub fn set_fire_law(&mut self, law: FireLaw) {
        self.fire_law = Some(law);
    }

    /// Makes an opponent that has held a forward weapon for `ticks` fire it on its next
    /// decision whatever its aim gates say, under [`FireLaw::Ours`] only; `None`, the
    /// default, leaves the gates alone. Not the original's: a caller's choice, for a race
    /// where the field runs too spread out for the gates ever to open. It wins over
    /// [`Self::absorbs_stale`] for every weapon it fires. The Cannon holds
    /// its trigger once the time is up, so it empties its magazine. The weapon's own
    /// gates stay: a LeachBeam still needs a lock, and a forced Rocket skips the
    /// minimum range that keeps its blast off the firer.
    pub fn set_held_weapon_fires_after(&mut self, ticks: Option<u32>) {
        self.held_weapon_fires_after = ticks;
    }

    /// Turns this project's driver lining up a held unguided weapon on or off
    /// ([`Self::armed_for`]), for the sweep that measures it. On by default.
    pub fn set_aim_steering(&mut self, on: bool) {
        self.aim_steering = on;
    }

    /// Whether `slot` holds a forward weapon that leaves the nose unguided (a Rocket, a
    /// Plasma bolt, a Cannon), so this project's driver leans toward the craft it would
    /// shoot: `oag_ai::Field::armed`. **Ours, chosen, not measured**: the original's
    /// opponents never steer to aim
    /// (`docs/gameplay/ai.md`, "Lining up a shot").
    ///
    /// Opponents only, as [`Self::pad_for`]: a person's craft under its autopilot is
    /// driven through the same field, and a player fires for themselves. Listed by
    /// name, not by `flight_of`, which calls every other weapon straight too. `None`
    /// while the original's driver flies the opponents: it does not steer through
    /// `oag_ai::Driver`, and its craft firing on [`FireLaw::Ours`] (no odds table)
    /// keep that law's trigger without our lead.
    ///
    /// **A Plasma bolt still charging on the nose counts**: the pickup is spent at the
    /// press, and the bolt leaves along the craft's heading a
    /// `oag_weapons::projectile::plasma::CHARGE_SECONDS` later, so the release is what
    /// has to be lined up.
    ///
    /// The shot's gain on the craft along its nose comes from each launcher's own
    /// law; a Plasma bolt's delay is its charge left, the whole charge at the press.
    pub(crate) fn armed_for(
        &self,
        slot: usize,
        occupied: oag_weapons::projectile::Occupied,
    ) -> Option<oag_ai::Shot> {
        if !self.aim_steering || self.original_ai.is_some() || self.world.person_flown(slot) {
            return None;
        }
        let charging = self.world.projectiles.among(occupied).find_map(|bolt| {
            (bolt.kind == Some(Weapon::Plasma)
                && usize::from(bolt.owner) == slot
                && bolt.charge > 0.0)
                .then_some(bolt.charge)
        });
        let (weapon, delay) = match (charging, self.world.ships[slot].pickup.weapon) {
            (Some(charge), _) => (Weapon::Plasma, charge),
            (None, Some(Weapon::Plasma)) => (
                Weapon::Plasma,
                oag_weapons::projectile::plasma::CHARGE_SECONDS,
            ),
            (None, Some(weapon @ (Weapon::Rocket | Weapon::Cannon))) => (weapon, 0.0),
            _ => return None,
        };
        let unguided = match weapon {
            Weapon::Rocket => oag_ai::Unguided::Rocket,
            Weapon::Plasma => oag_ai::Unguided::Plasma,
            _ => oag_ai::Unguided::Cannon,
        };
        let body = &self.world.ships[slot].physics.body;
        let speed = body.linear_velocity.length();
        let along = body.linear_velocity.dot(body.forward());
        let kmh = oag_weapons::projectile::KMH_PER_UNIT_PER_SECOND;
        let shot = match weapon {
            Weapon::Rocket => {
                let stats = self.weapons.as_deref()?.rocket()?;
                stats.speed_for_named(&self.class)? / kmh * self.rocket_release().scale()
            }
            Weapon::Plasma => {
                let stats = self.weapons.as_deref()?.plasma()?;
                (speed * kmh + stats.launch_speed) / kmh * self.plasma_release().scale()
            }
            _ => {
                (speed * kmh + oag_weapons::projectile::cannon::BASE_SPEED_KMH)
                    * oag_physics::hover::TARGET_GLOBAL_SCALE
            }
        };
        Some(oag_ai::Shot {
            weapon: unguided,
            pressed: charging.is_some(),
            gain: shot - along,
            delay,
            held: self.world.ships[slot].weapon_ai.held_ticks as f32 * self.dt(),
        })
    }

    /// Whether `slot` has held its weapon past [`Self::set_held_weapon_fires_after`]'s
    /// time, under [`FireLaw::Ours`].
    pub(crate) fn held_too_long(&self, slot: usize) -> bool {
        self.fire_law() == FireLaw::Ours
            && self
                .held_weapon_fires_after
                .is_some_and(|ticks| self.world.ships[slot].weapon_ai.held_ticks >= ticks)
    }

    /// Whether `slot` trades `weapon` for energy now under [`FireLaw::Ours`]: held unused
    /// past `Tuning::stale_absorb_ticks` with an armed weapon pad ahead in reach, so the
    /// slot is empty when the craft crosses it (`oag_ai::Driver::absorbs_stale`).
    ///
    /// Never a weapon already in use (a Mine or Bomb mid-drop, a Cannon whose magazine
    /// has started), and never one [`Self::set_held_weapon_fires_after`] would force out
    /// instead: that opt-in's forced fire wins for the weapons it fires.
    pub(crate) fn absorbs_stale(&self, slot: usize, weapon: Weapon, field: &oag_ai::Field) -> bool {
        if self.fire_law() != FireLaw::Ours {
            return false;
        }
        let ship = &self.world.ships[slot];
        if ship.pickup.dropping > 0 {
            return false;
        }
        let full = self
            .weapons
            .as_deref()
            .and_then(oag_tables::weapons::WeaponStats::cannon)
            .map_or(0.0, |cannon| cannon.rounds);
        if weapon == Weapon::Cannon
            && ship.pickup.cannon_rounds != 0
            && f32::from(ship.pickup.cannon_rounds) < full
        {
            return false;
        }
        if self.held_weapon_fires_after.is_some() && forced_by_the_held_timer(weapon) {
            return false;
        }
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
        let pad = self
            .armed_pad_ahead(slot, self.ai_tuning.stale_absorb_reach)
            .map(|pad| pad.distance);
        let patience = if weapon == Weapon::Turbo {
            oag_ai::Patience::Straight
        } else {
            oag_ai::Patience::Shot
        };
        ship.driver
            .absorbs_stale(&context, ship.weapon_ai.held_ticks, patience, pad)
    }

    /// Which fire law this race runs: [`Self::set_fire_law`]'s if it was set, else the
    /// driver's ([`FireLaw`]), and [`FireLaw::Ours`] whenever no weapon-AI table read.
    #[must_use]
    pub fn fire_law(&self) -> FireLaw {
        law_of(
            self.fire_law,
            self.weapon_ai.is_some(),
            self.original_ai.is_some(),
        )
    }

    /// Advances `slot`'s weapon-AI clocks and answers what it does with its
    /// forward weapon this tick: fire, absorb or hold. **Once a tick per
    /// opponent**, holding or not: the clocks count ticks, and a second call
    /// would count one twice. A Mine, Bomb or Cannon is decided here only where
    /// [`Self::original_law_spends_all`]; anything else held is [`Decision::Hold`], and
    /// its own arm in `spend_opponent_pickup` decides.
    pub(crate) fn opponent_decides(&mut self, slot: usize, field: &oag_ai::Field) -> Decision {
        let weapon = self.world.ships[slot].pickup.weapon;
        self.world.ships[slot].weapon_ai.tick(weapon.is_some());
        // A button the last fire is still holding makes the pass decide nothing.
        if self.fire_terms.cannon_held_by_decision
            && self.world.ships[slot]
                .weapon_ai
                .skips_for_held_trigger(weapon.is_some())
        {
            return Decision::Hold;
        }
        let Some(weapon) = weapon else {
            return Decision::Hold;
        };
        let setup = match weapon {
            Weapon::Shield => Setup::Shield,
            Weapon::Mine | Weapon::Bomb => Setup::Behind,
            _ => Setup::Forward,
        };
        let aimed = match weapon {
            // `+0x58`: the forward weapons that leave the nose as a shot or a beam.
            Weapon::Rocket
            | Weapon::Missile
            | Weapon::Plasma
            | Weapon::Shuriken
            | Weapon::LeachBeam
            // `WeaponAi_Update`'s switch puts id 11 with these, "ahead" and
            // `+0x58` both set - `docs/ghidra/functions/psp-pulse-usa/weapon-ai.md`.
            | Weapon::Repulser => true,
            // Flagged "ahead" and not aimed: fired on the roll alone. The
            // Shield is flagged ahead and behind, and not aimed.
            Weapon::Quake | Weapon::Shield => false,
            // Aimed as the rest are, for the absorb half: see below for its fire.
            Weapon::Cannon if self.original_law_spends_all() => true,
            // Dropped, not aimed. One cluster at a time: a drop under way is not re-decided.
            Weapon::Mine | Weapon::Bomb
                if self.original_law_spends_all()
                    && self.world.ships[slot].pickup.dropping == 0 =>
            {
                false
            }
            _ => return Decision::Hold,
        };
        if self.fire_law() == FireLaw::Ours {
            // This project's own Shield rule is `spend_opponent_pickup`'s Shield arm.
            return if setup == Setup::Forward
                && (self.held_too_long(slot) || self.wants_to_fire(slot, weapon, field))
            {
                Decision::Fire
            } else {
                Decision::Hold
            };
        }
        let Some(situation) = self.fire_situation(slot, weapon, setup, aimed) else {
            return Decision::Hold;
        };
        let ship = &mut self.world.ships[slot];
        let driver = ship.driver;
        match ship.weapon_ai.decide_for(&driver, &situation) {
            // The request reaches a bit nothing dispatches: a Cannon fires off its held
            // trigger alone (`Self::cannon_trigger_held`), which a title whose weapon AI
            // writes the held byte has the fire set.
            Decision::Fire if weapon == Weapon::Cannon => {
                if situation.law.cannon_held_by_decision {
                    ship.weapon_ai.hold_trigger();
                }
                Decision::Hold
            }
            decision => decision,
        }
    }

    /// Whether the original's law decides a Mine, a Bomb and a Cannon as well:
    /// [`FireLaw::Original`], outside a score Eliminator, whose opponents spend those three
    /// on terms of its own (`crate::score_pace`).
    pub(crate) fn original_law_spends_all(&self) -> bool {
        self.fire_law() == FireLaw::Original && self.score_pace.is_none()
    }

    /// Whether opponent `slot`'s Cannon trigger is held under the original's law, `None`
    /// where this project's own rule decides (`oag_ai::Driver::holds_fire`). Where the title's
    /// weapon AI writes the held byte it is the fire's own hold
    /// ([`oag_ai::weapon_ai::WeaponAi::hold_trigger`]), else the heap's share for the craft's
    /// seed (`oag_ai::weapon_ai::cannon_trigger_held`).
    pub(crate) fn cannon_trigger_held(&self, slot: usize) -> Option<bool> {
        if !self.original_law_spends_all() {
            return None;
        }
        let ship = &self.world.ships[slot];
        Some(if self.fire_terms.cannon_held_by_decision {
            ship.weapon_ai.trigger_held()
        } else {
            oag_ai::weapon_ai::cannon_trigger_held(ship.driver.seed)
        })
    }

    /// [`FireLaw::Ours`]: `oag_ai::Driver::wants_to_fire_as`, for [`flight_of`] `weapon`.
    fn wants_to_fire(&self, slot: usize, weapon: Weapon, field: &oag_ai::Field) -> bool {
        let flight = flight_of(weapon);
        let pilot = self.firing_pilot(slot);
        let context = oag_ai::Context {
            air_trim: 0.0,
            pack_lead: None,
            line: self.line_of(slot),
            tuning: &self.ai_tuning,
            pilot: &pilot,
            field,
            yaw_ceiling: None,
            airbrakes: None,
            plan: None,
        };
        self.world.ships[slot]
            .driver
            .wants_to_fire_as(&context, flight)
            .is_some()
    }

    /// What `WeaponAi_ScanTraffic` (`0x08850d70`) and
    /// `WeaponAi_FindTargetInPath` (`0x08850edc`) measure, for `slot` holding
    /// `weapon`. `None` without a course, or without a row of odds for it.
    pub(crate) fn fire_situation(
        &self,
        slot: usize,
        weapon: Weapon,
        setup: Setup,
        aimed: bool,
    ) -> Option<Situation> {
        let odds = self.weapon_ai.as_deref()?.get(weapon)?;
        let course = self.course.as_deref()?;
        let length = course.length();
        let count = self.world.ship_count as usize;
        let ships = &self.world.ships[..count];
        let mine = &ships[slot];
        let my_distance = mine.standing.distance(course);
        let (mut gap_ahead, mut gap_behind, mut player_gap) = (None::<f32>, None::<f32>, None);
        // Every other craft, whatever its state, as the scan's own loop is.
        for (other, them) in ships.iter().enumerate() {
            if other == slot || !them.in_world() {
                continue;
            }
            let gap = fold(them.standing.distance(course) - my_distance, length);
            if self.world.person_flown(other) {
                player_gap = nearer_person(player_gap, gap);
            }
            if gap > 0.0 && gap_ahead.is_none_or(|best| gap < best) {
                gap_ahead = Some(gap);
            }
            if gap < 0.0 && gap_behind.is_none_or(|best| -gap < best) {
                gap_behind = Some(-gap);
            }
        }
        let body = &mine.physics.body;
        // The path test's candidates are `Race_CountLiveCrafts`' list: neither
        // destroyed nor retired, which is a racing craft here.
        let target_in_path = self.shot_speed(weapon).is_some_and(|speed| {
            target_in_path(
                body.position,
                body.up(),
                body.forward(),
                speed,
                ships.iter().enumerate().filter_map(|(other, them)| {
                    (other != slot
                        && them.in_world()
                        && them.physics.craft_state == oag_physics::CraftState::Racing)
                        .then_some(Mover {
                            position: them.physics.body.position,
                            velocity: them.physics.body.linear_velocity,
                        })
                }),
            )
        });
        Some(Situation {
            setup,
            aimed,
            eliminator: self.world.mode() == oag_race::Mode::Eliminator,
            gap_ahead,
            gap_behind,
            player_gap,
            target_in_path,
            heap_words: self.fire_terms.heap_words(slot),
            shield: mine.physics.shield,
            odds: Odds {
                use_against_player: odds.use_against_player,
                use_against_ai: odds.use_against_ai,
                absorb: odds.absorb,
            },
            law: self.fire_terms,
        })
    }

    /// The speed `WeaponAi_FindTargetInPath` predicts `weapon`'s shot at: the
    /// Missile's per-class figure for the Missile (`0x0885a0e4`), the Plasma's
    /// for the Plasma (`Plasma_ClassSpeed`) and the Rocket's for everything
    /// else (`0x0885d22c`) - as authored, with no `/ 3.6`.
    fn shot_speed(&self, weapon: Weapon) -> Option<f32> {
        let weapons = self.weapons.as_deref()?;
        let class = &self.class;
        match weapon {
            Weapon::Missile => weapons.missile()?.speed_for_named(class),
            Weapon::Plasma => weapons.plasma()?.speed_for_named(class),
            _ => weapons.rocket()?.speed_for_named(class),
        }
    }
}

/// [`RaceSim::fire_law`]'s rule: `forced` by [`RaceSim::set_fire_law`] if set, else
/// the law of the driver that flies the opponents, `original_driver` or this
/// project's; and [`FireLaw::Ours`] without the odds [`FireLaw::Original`] rolls
/// (`odds_read`), the one case the original's driver fires on ours (ADR-0110).
fn law_of(forced: Option<FireLaw>, odds_read: bool, original_driver: bool) -> FireLaw {
    if !odds_read {
        return FireLaw::Ours;
    }
    forced.unwrap_or(if original_driver {
        FireLaw::Original
    } else {
        FireLaw::Ours
    })
}

/// How `weapon` reaches its target, for [`FireLaw::Ours`]' aim gates. The Missile homes
/// and the LeachBeam fastens on with a lock, so neither needs a straight road; the Quake
/// rolls along the road to whoever is on it, so it needs no cone either
/// (`docs/gameplay/ai.md`, "Our fire law uses what it holds").
fn flight_of(weapon: Weapon) -> oag_ai::Flight {
    match weapon {
        Weapon::Missile | Weapon::LeachBeam => oag_ai::Flight::Guided,
        Weapon::Quake => oag_ai::Flight::Road,
        _ => oag_ai::Flight::Straight,
    }
}

/// The weapons [`RaceSim::set_held_weapon_fires_after`] fires once their time is up:
/// [`RaceSim::opponent_decides`]' forward set, the Cannon's held trigger and the
/// Disruptor.
fn forced_by_the_held_timer(weapon: Weapon) -> bool {
    matches!(
        weapon,
        Weapon::Rocket
            | Weapon::Missile
            | Weapon::Plasma
            | Weapon::Shuriken
            | Weapon::LeachBeam
            | Weapon::Repulser
            | Weapon::Quake
            | Weapon::Cannon
            | Weapon::Disruptor
    )
}

/// The decision's terms for a race: the title's [`OpponentFire`] resolved
/// against its `WeaponAIstats.xml` rows and the race's difficulty tier.
///
/// A title whose terms ask for `<AllWeapons>` and whose file lacks the row
/// takes Pulse's term for it. A missing `<EliminatorAIStats>` row follows
/// [`OpponentFire::eliminator_without_row`]: Omega's scales default to `1.0`;
/// HD's would read the loader's zero and never fire, so HD takes Pulse's
/// `use *= 5` (`weapon-ai-fire.md`, "Ready to wire" 3; chosen, not measured).
pub(crate) fn fire_terms(
    terms: OpponentFire,
    stats: Option<&oag_tables::weapons::ai::WeaponAiStats>,
    difficulty: oag_ai::Difficulty,
) -> oag_ai::weapon_ai::Law {
    use oag_ai::weapon_ai::{EliminatorTerms, Law};
    use oag_tables::race_campaign::Difficulty;
    let mut law = Law::PULSE;
    law.step_scale = terms.step_scale;
    law.cannon_held_by_decision = terms.cannon_held_by_decision;
    let Some(stats) = stats else {
        return law;
    };
    if terms.all_weapons
        && let Some(all) = stats.all_weapons()
    {
        law.all_weapons = Odds {
            use_against_player: all.use_against_player,
            use_against_ai: all.use_against_ai,
            absorb: all.absorb,
        };
    }
    if terms.authored_eliminator {
        let tier = match super::super::finished_thrust::rung(difficulty) {
            Difficulty::Easy => 0,
            Difficulty::Medium => 1,
            Difficulty::Hard => 2,
        };
        match (stats.eliminator(), terms.eliminator_without_row) {
            (Some(row), _) => {
                law.eliminator = EliminatorTerms::Authored {
                    use_scale: row.use_scale[tier],
                    absorb_scale: row.absorb_scale[tier],
                };
            }
            (None, MissingEliminatorRow::Unscaled) => {
                law.eliminator = EliminatorTerms::Authored {
                    use_scale: 1.0,
                    absorb_scale: 1.0,
                };
            }
            (None, MissingEliminatorRow::PulseScale) => {}
        }
    }
    law
}

/// A signed along-track gap folded into half a lap either way, as
/// `0x0883d3c0` folds the original's.
pub(crate) fn fold(mut gap: f32, length: f32) -> f32 {
    if length <= 0.0 {
        return gap;
    }
    while gap > length * 0.5 {
        gap -= length;
    }
    while gap < -(length * 0.5) {
        gap += length;
    }
    gap
}

/// Which of several people's gaps stands for "the player" in
/// `Situation::player_gap`, given the one already held and the next.
///
/// The original has one player and reads its gap only for "is the player
/// ahead and inside `PLAYER_AHEAD`" (`oag_ai::weapon_ai::Situation::fire_chance`).
/// With several people, **chosen, not measured:** the nearest one ahead, so
/// any person inside the range counts as the player being in reach, and when
/// nobody is ahead the first gap stands. One person gives exactly that
/// person's gap, signed as it was.
fn nearer_person(held: Option<f32>, gap: f32) -> Option<f32> {
    match held {
        None => Some(gap),
        Some(held) if gap > 0.0 && (held <= 0.0 || gap < held) => Some(gap),
        kept => kept,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_ai::weapon_ai::EliminatorTerms;

    fn no_row(terms: OpponentFire) -> oag_ai::weapon_ai::Law {
        let stats = oag_tables::weapons::ai::WeaponAiStats::default();
        fire_terms(terms, Some(&stats), oag_ai::Difficulty::default())
    }

    #[test]
    fn the_fire_law_follows_the_driver() {
        // The original's driver with its odds read fires on the original's law.
        assert_eq!(law_of(None, true, true), FireLaw::Original);
        // This project's driver fires on its own, odds read or not.
        assert_eq!(law_of(None, true, false), FireLaw::Ours);
        assert_eq!(law_of(None, false, false), FireLaw::Ours);
    }

    #[test]
    fn the_original_driver_without_its_odds_fires_on_ours() {
        assert_eq!(law_of(None, false, true), FireLaw::Ours);
        assert_eq!(law_of(Some(FireLaw::Original), false, true), FireLaw::Ours);
    }

    #[test]
    fn the_sweeps_override_wins_over_either_driver() {
        for original_driver in [false, true] {
            for law in [FireLaw::Ours, FireLaw::Original] {
                assert_eq!(law_of(Some(law), true, original_driver), law);
            }
        }
    }

    #[test]
    fn omega_without_an_eliminator_row_runs_its_loaders_unit_scales() {
        assert_eq!(
            no_row(OpponentFire::OMEGA).eliminator,
            EliminatorTerms::Authored {
                use_scale: 1.0,
                absorb_scale: 1.0
            }
        );
    }

    #[test]
    fn only_a_straight_shot_is_held_to_a_straight_road() {
        use oag_ai::Flight;
        assert_eq!(flight_of(Weapon::Missile), Flight::Guided);
        assert_eq!(flight_of(Weapon::LeachBeam), Flight::Guided);
        assert_eq!(flight_of(Weapon::Quake), Flight::Road);
        for straight in [
            Weapon::Rocket,
            Weapon::Plasma,
            Weapon::Shuriken,
            Weapon::Repulser,
        ] {
            assert_eq!(flight_of(straight), Flight::Straight, "{straight:?}");
        }
    }

    /// Only a title whose weapon AI writes the held byte hands the law the Cannon's decision
    /// trigger.
    #[test]
    fn the_cannon_trigger_follows_the_titles_weapon_ai() {
        for terms in [
            OpponentFire::HD,
            OpponentFire::OMEGA,
            OpponentFire::VITA_2048,
        ] {
            assert!(no_row(terms).cannon_held_by_decision);
        }
        assert!(!no_row(OpponentFire::PULSE).cannon_held_by_decision);
    }

    #[test]
    fn hd_without_an_eliminator_row_keeps_pulses_scale() {
        assert_eq!(no_row(OpponentFire::HD).eliminator, EliminatorTerms::Pulse);
    }
}
