//! Zone Battle's rules: the zone count, the bar, the two spends, the penalties, the falling
//! target and the win.
//!
//! The originals call the mode `NitroBattle`; in this engine it is Zone Battle. Every law here is
//! read off HD/Fury's `SPNitro` race manager, with 2048 agreeing on the same offsets
//! (`docs/ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md`, "The rule table", confidence
//! 75-85 per row). The numbers are [`GamePlay`], parsed from the disc's `DuelStats.xml`; nothing
//! here is a transcribed tuning value.
//!
//! [`ZoneBattle`] is plain data with fixed arrays, so it lives in the world and hashes like the
//! rest of it. Racers are indexed by grid slot (the original's `craft+0x6284`); a place index
//! (0 = first) picks a row of the per-place tables. When an AI craft spends its bar is [`ai`].
//!
//! **Chosen, not measured:** what a death or a barrier hit does to the last whole zone the perfect
//! zone counts from (it is set to the zone the penalty leaves, so a racer climbing back does not
//! score zones it already scored).

use oag_tables::duel_stats::GamePlay;

pub mod ai;

/// Racers a Zone Battle state tracks: the grid's slots.
pub const RACERS: usize = 8;

/// The engine-thrust gate on passive gain: `ZoneBattle_UpdateRacing` (`0x0006dabc`) runs a
/// racer's score update only while its body's thrust (`+0x4c4`) is above this (TOC `-0x65cc`).
pub const THRUST_GATE: f32 = 10.0;

/// Seconds between steps of the live target once the count-down has begun (TOC `-0x65c0`, 2048
/// the same literal).
pub const TARGET_STEP_SECONDS: f32 = 5.0;

/// The highest stage the per-viewport boost counter reaches before it wraps (`0x0006c600`).
pub const STAGE_MAX: u8 = 14;

/// One racer's numbers (`S+0x54`, `+0x74`, `+0x94`, `+0xd4` of the original's state).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Racer {
    /// The zone count, fractional.
    pub zone: f32,
    /// The bar, in points up to [`GamePlay::max_bar`].
    pub bar: u32,
    /// Seconds of thrust since the last passive step.
    pub passive_timer: f32,
    /// The last whole zone a passive crossing counted.
    pub last_whole: u32,
    /// Perfect zones scored: the standings' `PERFECT` column and the tie-break.
    pub perfect_zones: u16,
    /// Set by a boost or any damage; a whole-zone crossing with it set scores nothing, and clears
    /// it (craft bit `0x1000000`).
    pub voided: bool,
}

/// What a boost did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Boost {
    /// The fill it spent, `0..=1`.
    pub frac: f32,
    /// Zones it added: `frac^2 * MaxZoneIncrease`.
    pub increase: f32,
    /// Whether it drops a barrier (`frac >= LightBarrierTriggerPercent`).
    pub drops_barrier: bool,
}

/// What a passive step did.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Passive {
    /// A whole zone was crossed this step.
    pub crossed: bool,
    /// The crossing scored a perfect zone.
    pub perfect: bool,
}

/// Zone Battle's whole state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoneBattle {
    /// Every racer, by grid slot.
    pub racers: [Racer; RACERS],
    /// The standings, by place: grid slots, zone descending, ties by perfect zones.
    pub order: [u8; RACERS],
    /// How many slots race.
    pub count: u8,
    /// Seconds of racing (`S+0x8`).
    pub race_time: f32,
    /// The race time the count-down starts at: `target * SecondsPerZoneCountDown` (`S+0xc`).
    pub count_down_at: f32,
    /// Seconds into the current count-down step (`S+0x14`).
    pub step_timer: f32,
    /// The live target (`g_GameState+0xee`), never below 1.
    pub target: u16,
    /// The target the race started on.
    pub start_target: u16,
    /// The player's boost stage counter (`rm+0x2dfc`): steps on each of the player's boosts.
    pub stage: u8,
    /// [`Self::race_time`] when [`Self::stage`] last stepped, `None` before the first step: how
    /// far a stage change's sweep has run.
    pub stage_at: Option<f32>,
}

impl Default for ZoneBattle {
    fn default() -> Self {
        Self::new(0, 1, &GamePlay::default())
    }
}

impl ZoneBattle {
    /// A race of `count` racers to `target`.
    #[must_use]
    pub fn new(count: usize, target: u16, stats: &GamePlay) -> Self {
        let target = target.max(1);
        Self {
            racers: [Racer::default(); RACERS],
            order: std::array::from_fn(|i| i as u8),
            count: count.min(RACERS) as u8,
            race_time: 0.0,
            count_down_at: f32::from(target) * stats.seconds_per_zone_count_down,
            step_timer: 0.0,
            target,
            start_target: target,
            // `ZoneBattleState_Construct` initialises it to 1.
            stage: 1,
            stage_at: None,
        }
    }

    /// `slot`'s bar as a fraction of full.
    #[must_use]
    pub fn frac(&self, slot: usize, stats: &GamePlay) -> f32 {
        if stats.max_bar == 0 {
            return 0.0;
        }
        self.racers[slot].bar as f32 / stats.max_bar as f32
    }

    /// The zones a boost would add now, `0` below the trigger: the HUD's `BOOST +x.x`.
    #[must_use]
    pub fn boost_label(&self, slot: usize, stats: &GamePlay) -> f32 {
        let frac = self.frac(slot, stats);
        if frac >= stats.zone_trigger {
            frac * frac * stats.max_zone_increase
        } else {
            0.0
        }
    }

    /// Adds `score` to `slot`'s bar, scaled by the zone (`ZoneBattle_UpdateCraftScore`):
    /// `round(score * cos((zone / target) * (1 - IncreaseAttackBarScale) * pi/2) * multiplier)`,
    /// clamped to the full bar.
    pub fn award(&mut self, slot: usize, score: u32, multiplier: f32, stats: &GamePlay) {
        let racer = &mut self.racers[slot];
        let angle = (racer.zone / f32::from(self.target))
            * (1.0 - stats.increase_attack_bar_scale)
            * std::f32::consts::FRAC_PI_2;
        let (_, cos) = oag_core::math::sin_cos(angle);
        let add = (score as f32 * cos * multiplier).round().max(0.0) as u32;
        racer.bar = racer.bar.saturating_add(add).min(stats.max_bar);
    }

    /// One tick of `slot`'s passive gain, while its engine thrust is above [`THRUST_GATE`]: every
    /// `SecondsPerZone * 0.1` seconds the zone gains `timer / SecondsPerZone`, and a whole zone
    /// crossed without a boost or a hit scores `ScorePerfectZone` on the bar.
    pub fn passive(
        &mut self,
        slot: usize,
        thrust: f32,
        dt: f32,
        multiplier: f32,
        stats: &GamePlay,
    ) -> Passive {
        if thrust <= THRUST_GATE || stats.seconds_per_zone <= 0.0 {
            return Passive::default();
        }
        let racer = &mut self.racers[slot];
        racer.passive_timer += dt;
        if racer.passive_timer < stats.seconds_per_zone * 0.1 {
            return Passive::default();
        }
        racer.zone += racer.passive_timer / stats.seconds_per_zone;
        racer.passive_timer = 0.0;
        let whole = racer.zone as u32;
        if whole <= racer.last_whole {
            return Passive::default();
        }
        racer.last_whole = whole;
        let perfect = !racer.voided;
        racer.voided = false;
        if perfect {
            racer.perfect_zones = racer.perfect_zones.saturating_add(1);
            self.award(slot, stats.score_perfect_zone, multiplier, stats);
        }
        Passive {
            crossed: true,
            perfect,
        }
    }

    /// BOOST (`Zone_UpdateCraftClass`): any fill at or above `ZoneTriggerPercent` adds
    /// `frac^2 * MaxZoneIncrease`, empties the bar and voids the zone. `None` below the trigger.
    /// `player` steps the boost stage counter, wrapping past [`STAGE_MAX`] to `wrap_to`.
    pub fn boost(
        &mut self,
        slot: usize,
        player: bool,
        wrap_to: u8,
        stats: &GamePlay,
    ) -> Option<Boost> {
        let frac = self.frac(slot, stats);
        if frac < stats.zone_trigger {
            return None;
        }
        let increase = frac * frac * stats.max_zone_increase;
        let racer = &mut self.racers[slot];
        racer.zone += increase;
        racer.bar = 0;
        racer.voided = true;
        if player {
            self.stage = if self.stage >= STAGE_MAX {
                wrap_to
            } else {
                self.stage + 1
            };
            self.stage_at = Some(self.race_time);
        }
        Some(Boost {
            frac,
            increase,
            drops_barrier: frac >= stats.light_barrier_trigger,
        })
    }

    /// ABSORB: at or above the trigger, empties the bar and returns the fill spent; the caller
    /// adds `frac * maxEnergy` and raises the shield for `ShieldTime` (`ZoneBattle_ApplyAbsorb`).
    pub fn absorb(&mut self, slot: usize, stats: &GamePlay) -> Option<f32> {
        let frac = self.frac(slot, stats);
        if frac < stats.zone_trigger {
            return None;
        }
        self.racers[slot].bar = 0;
        Some(frac)
    }

    /// Any damage above zero voids the zone (`Ship_ApplyDamage`'s `|= 0x1400020`).
    pub fn damaged(&mut self, slot: usize) {
        self.racers[slot].voided = true;
    }

    /// A death (`ZoneBattle_ApplyDeathPenalty`): `zone -= DeathPenalty[place]`, floored at 0, the
    /// bar emptied, the passive timer reset.
    pub fn death(&mut self, slot: usize, stats: &GamePlay) {
        let place = self.place_of(slot);
        let racer = &mut self.racers[slot];
        racer.zone = (racer.zone - stats.death_penalty[place]).max(0.0);
        racer.bar = 0;
        racer.passive_timer = 0.0;
        racer.last_whole = racer.zone as u32;
    }

    /// A barrier hit (`ZoneBattle_ApplyBarrierHit`): `bar -= min(bar, BarrierNitroBarDecrease)`,
    /// `zone -= LightBarrierPenalty[place]` floored at 0, the passive timer reset.
    pub fn barrier_hit(&mut self, slot: usize, stats: &GamePlay) {
        let place = self.place_of(slot);
        let racer = &mut self.racers[slot];
        let decrease = stats.barrier_bar_decrease.max(0.0) as u32;
        racer.bar -= racer.bar.min(decrease);
        racer.zone = (racer.zone - stats.light_barrier_penalty[place]).max(0.0);
        racer.passive_timer = 0.0;
        racer.last_whole = racer.zone as u32;
        racer.voided = true;
    }

    /// One tick of the count-down: the race clock runs, and from `target * SecondsPerZoneCountDown`
    /// seconds the live target falls by one every [`TARGET_STEP_SECONDS`], never below 1.
    /// Returns whether the target fell this tick (the `ZONEREDUCED` cue).
    pub fn tick_target(&mut self, dt: f32) -> bool {
        self.race_time += dt;
        if self.race_time < self.count_down_at {
            return false;
        }
        self.step_timer += dt;
        if self.step_timer < TARGET_STEP_SECONDS {
            return false;
        }
        self.step_timer -= TARGET_STEP_SECONDS;
        let before = self.target;
        self.target = self.target.saturating_sub(1).max(1);
        self.target != before
    }

    /// The first racer, in grid order, whose zone has reached the live target.
    #[must_use]
    pub fn winner(&self) -> Option<usize> {
        let target = f32::from(self.target);
        (0..self.count as usize).find(|&slot| self.racers[slot].zone >= target)
    }

    /// Re-sorts the standings: one bubble sort over the last order, zone descending, ties by
    /// perfect zones descending, equal racers keeping their places.
    pub fn sort(&mut self) {
        let n = self.count as usize;
        let ahead = |a: &Racer, b: &Racer| {
            a.zone > b.zone || (a.zone == b.zone && a.perfect_zones > b.perfect_zones)
        };
        for pass in 0..n {
            for i in 0..n.saturating_sub(1 + pass) {
                let (a, b) = (self.order[i] as usize, self.order[i + 1] as usize);
                if ahead(&self.racers[b], &self.racers[a]) {
                    self.order.swap(i, i + 1);
                }
            }
        }
    }

    /// `slot`'s place, 0 = first.
    #[must_use]
    pub fn place_of(&self, slot: usize) -> usize {
        self.order[..self.count as usize]
            .iter()
            .position(|&s| s as usize == slot)
            .unwrap_or(0)
            .min(oag_tables::duel_stats::TABLE_LEN - 1)
    }

    /// Whether `slot` is one boost from the target: `target - boost_label <= zone`
    /// (`TARGETINRANGE`).
    #[must_use]
    pub fn in_range(&self, slot: usize, stats: &GamePlay) -> bool {
        f32::from(self.target) - self.boost_label(slot, stats) <= self.racers[slot].zone
    }

    /// Feeds every number into a state hasher.
    pub fn write_state(&self, h: &mut oag_core::StateHasher) {
        for racer in &self.racers {
            h.write_f32(racer.zone);
            h.write_u32(racer.bar);
            h.write_f32(racer.passive_timer);
            h.write_u32(racer.last_whole);
            h.write_u32(u32::from(racer.perfect_zones));
            h.write_u32(u32::from(racer.voided));
        }
        for slot in self.order {
            h.write_u32(u32::from(slot));
        }
        h.write_u32(u32::from(self.count));
        h.write_f32(self.race_time);
        h.write_f32(self.count_down_at);
        h.write_f32(self.step_timer);
        h.write_u32(u32::from(self.target));
        h.write_u32(u32::from(self.stage));
        h.write_f32(self.stage_at.unwrap_or(-1.0));
    }

    /// Whole ticks of `tick_rate` since the stage last stepped, `None` before the first step.
    #[must_use]
    pub fn ticks_since_stage(&self, tick_rate: f32) -> Option<u32> {
        self.stage_at
            .map(|at| ((self.race_time - at).max(0.0) * tick_rate) as u32)
    }
}

#[cfg(test)]
mod tests;
