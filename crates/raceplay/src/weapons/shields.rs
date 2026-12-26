//! The Shield an Autopilot or a LeachBeam raises on its own firer, and the one their end takes
//! down: `oag_title::weapons::WeaponShields`, 2048's and Omega's
//! (`docs/ghidra/functions/vita-2048-eu-v104/shield.md`, "Raised by an Autopilot or a Leech
//! Beam").

use super::*;
use oag_weapons::projectile::leach_beam::{Kind, ShieldLaw};

impl RaceSim {
    /// What a running Shield does to a beam in this race.
    pub(crate) fn leach_shield_law(&self) -> ShieldLaw {
        if self.weapon_shields.raised {
            ShieldLaw::HoldsLink
        } else {
            ShieldLaw::EndsLink
        }
    }

    /// How long the Shield pickup `slot` holds will run: the craft's own time where the title
    /// says so, else the weapon table's `seconds`. A craft whose file authors none keeps the
    /// table's (chosen: the original raises nothing for it, and only its HD guests lack one).
    pub(crate) fn shield_pickup_seconds(&self, slot: usize, seconds: f32) -> f32 {
        self.world.ships[slot]
            .armament
            .shield_life_time
            .filter(|_| self.weapon_shields.pickup_lasts_craft_time)
            .unwrap_or(seconds)
    }

    /// `slot`'s Autopilot is over or its beam has left the pool: its Shield goes down with it,
    /// a picked-up one too, where the title says so.
    pub(crate) fn weapon_ends_shield(&mut self, slot: usize) {
        if self.weapon_shields.ended {
            self.world.ships[slot].end_shield();
        }
    }
}

impl Race {
    /// Raises `slot`'s Shield for a weapon it has just fired, where the title raises one. No
    /// sound: `Ship_RaiseShield` is called with both of its sounds off.
    pub(crate) fn raise_weapon_shield(&mut self, slot: usize, seconds: f32) {
        if self.core.sim.weapon_shields.raised
            && self.core.sim.world.ships[slot].raise_weapon_shield(seconds)
        {
            #[cfg(feature = "fx")]
            self.shield_activate(slot);
        }
    }

    /// The same for the beam `slot` has just armed: a locked one alone.
    pub(crate) fn raise_leach_shield(&mut self, slot: usize) {
        let fired = self
            .core
            .sim
            .world
            .leach_beams
            .iter()
            .flatten()
            .find(|beam| {
                usize::from(beam.owner) == slot && beam.kind == Kind::Locked && beam.age <= 0.0
            });
        if let Some(seconds) = fired.map(|beam| beam.active_time) {
            self.raise_weapon_shield(slot, seconds);
        }
    }
}
