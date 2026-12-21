//! When an AI craft spends its bar: the mode-13 branch at the top of `WeaponAi_Update`
//! (`0x000fb928`), the same on HD/Fury, 2048 and Omega
//! (`docs/ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md`, "The AI's bar law", 82-88).
//!
//! Neither chance is per second: a roll waits for `UseBarWaitTime`, and any roll restarts the
//! wait, pass or fail.

use oag_core::Rng;
use oag_tables::duel_stats::Skill;

/// Energy at or under which an AI tries to absorb, absolute (TOC `-0x4084`).
pub const LOW_ENERGY: f32 = 20.0;

/// How far along the track an AI sees a barrier (TOC `-0x40fc`).
pub const BARRIER_RANGE: f32 = 100.0;

/// What a knocked bar scales the wanted fill by (TOC `-0x4050`).
const KNOCK: f32 = 0.6;

/// [`AiBar::threshold`] before a fill is drawn (TOC `-0x4038`).
const UNDRAWN: f32 = -1.0;

/// Which of a craft's two spends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spend {
    /// The bar into zones, a barrier dropped behind.
    Boost,
    /// The bar into energy and a shield.
    Absorb,
}

/// One AI craft's state (`WeaponAi` `+0x3c`..`+0x44`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AiBar {
    /// Seconds since the last roll.
    pub timer: f32,
    /// The fill the next boost waits for, negative until one is drawn.
    pub threshold: f32,
    /// The fill when the threshold was drawn or last knocked down; a rising bar leaves it.
    pub last_bar: f32,
}

impl Default for AiBar {
    /// As the constructor sets it (`0x000fa580`): no threshold. Zero would boost at once.
    fn default() -> Self {
        Self {
            timer: 0.0,
            threshold: UNDRAWN,
            last_bar: 0.0,
        }
    }
}

/// What the law reads of the craft and the race.
#[derive(Debug, Clone, Copy)]
pub struct Sight<'a> {
    /// The bar as a fraction of full.
    pub bar: f32,
    /// The craft's energy, absolute.
    pub energy: f32,
    /// The race's skill row.
    pub skill: &'a Skill,
    /// `ZoneTriggerPercent`.
    pub zone_trigger: f32,
    /// Seconds in this step.
    pub dt: f32,
}

impl AiBar {
    /// One step: what the craft spends its bar on, if anything. `barrier_ahead` (a standing
    /// barrier within [`BARRIER_RANGE`]) is asked only where the law gets to it, and `rng` is
    /// drawn from in the original's order: threshold, absorb, boost, each only when reached.
    pub fn decide(
        &mut self,
        sight: &Sight<'_>,
        barrier_ahead: impl FnOnce() -> bool,
        rng: &mut Rng,
    ) -> Option<Spend> {
        let Sight { bar, skill, .. } = *sight;
        self.timer += sight.dt;
        if bar <= sight.zone_trigger || self.timer <= skill.use_bar_wait {
            return None;
        }
        if self.threshold < 0.0 {
            self.last_bar = bar;
            self.threshold = (skill.use_bar_min + rng.next_f32()).min(1.0);
        } else if self.last_bar > bar {
            self.threshold = (self.threshold * KNOCK).max(skill.use_bar_min);
            self.last_bar = bar;
        }
        if sight.energy <= LOW_ENERGY || barrier_ahead() {
            self.timer = 0.0;
            if rng.next_f32() <= skill.absorb {
                self.threshold = UNDRAWN;
                return Some(Spend::Absorb);
            }
        }
        if self.threshold <= bar {
            self.timer = 0.0;
            if rng.next_f32() <= skill.attack {
                self.threshold = UNDRAWN;
                return Some(Spend::Boost);
            }
        }
        None
    }

    /// Feeds every number into a state hasher.
    pub fn write_state(&self, h: &mut oag_core::StateHasher) {
        let Self {
            timer,
            threshold,
            last_bar,
        } = self;
        h.write_f32(*timer);
        h.write_f32(*threshold);
        h.write_f32(*last_bar);
    }
}

#[cfg(test)]
mod tests;
