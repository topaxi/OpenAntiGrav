//! A Shield another weapon raised on its own firer: 2048's Autopilot and locked LeachBeam
//! (`docs/ghidra/functions/vita-2048-eu-v104/shield.md`, "Raised by an Autopilot or a Leech Beam").
//!
//! It runs on the pickup's own timer ([`oag_physics::ShipState::shield_pickup_timer`]), so
//! everything that asks whether a craft is shielded gets one answer. This is what the pickup's
//! Shield does not have: it starts without a sound, and it may replace a running one.

use crate::Ship;

/// What a craft remembers of a Shield a weapon raised on it. The default is none.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WeaponShield {
    /// The seconds it was raised with, or zero while no weapon's Shield runs.
    pub seconds: f32,
    /// Whether it replaced a Shield that could be heard, whose held sound plays on.
    pub heard: bool,
}

impl Ship {
    /// Raises a pickup's Shield for `seconds`. The caller refuses a running one.
    pub fn raise_shield(&mut self, seconds: f32) {
        self.weapon_shield = WeaponShield::default();
        self.physics.shield_pickup_timer = seconds;
    }

    /// Raises a weapon's Shield for `seconds`, in place of a running one even when that one had
    /// longer left. Returns whether it did: a weapon with no time raises none.
    pub fn raise_weapon_shield(&mut self, seconds: f32) -> bool {
        if seconds <= 0.0 {
            return false;
        }
        self.weapon_shield = WeaponShield {
            seconds,
            heard: self.shield_is_heard(),
        };
        self.physics.shield_pickup_timer = seconds;
        true
    }

    /// Ends the running Shield, whoever raised it.
    pub fn end_shield(&mut self) {
        self.physics.shield_pickup_timer = 0.0;
        self.weapon_shield = WeaponShield::default();
    }

    /// Forgets a weapon's Shield that has run out.
    pub fn settle_weapon_shield(&mut self) {
        if self.physics.shield_pickup_timer <= 0.0 {
            self.weapon_shield = WeaponShield::default();
        }
    }

    /// Whether a Shield runs that makes the Shield's sounds.
    #[must_use]
    pub fn shield_is_heard(&self) -> bool {
        self.physics.shield_pickup_timer > 0.0
            && (self.weapon_shield.seconds <= 0.0 || self.weapon_shield.heard)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weapons_shield_replaces_a_longer_one_and_is_not_heard() {
        let mut ship = Ship::default();
        ship.raise_shield(5.0);
        assert!(ship.shield_is_heard());
        assert!(ship.raise_weapon_shield(3.0));
        assert_eq!(ship.physics.shield_pickup_timer, 3.0);
        assert!(
            ship.shield_is_heard(),
            "the replaced Shield's loop plays on"
        );

        ship.end_shield();
        assert!(ship.raise_weapon_shield(3.0));
        assert!(!ship.shield_is_heard());
        assert!(!ship.raise_weapon_shield(0.0), "no time raises nothing");
    }

    #[test]
    fn a_pickup_after_a_weapons_shield_is_heard_again() {
        let mut ship = Ship::default();
        ship.raise_weapon_shield(3.0);
        ship.physics.shield_pickup_timer = 0.0;
        ship.raise_shield(5.0);
        assert!(ship.shield_is_heard());
    }
}
