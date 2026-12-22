//! The speed pad count of 2048's and Omega's Feisar prototype: the craft's `+0x5e0`, counted
//! on every new pad, taken back by damage and the lap line, shown by the HUD's meter and moving
//! the engine's amount (`docs/ghidra/functions/vita-2048-eu-v104/proto-hud.md`, "What drives
//! the meter", and `prototype-abilities.md`, "The engine amount").

use crate::handling::ENGINE_AMOUNT_SCALE;
use crate::world::Ship;
use oag_physics::params::Handling;

/// Seconds a damage hit keeps the count from dropping again (the executable's `+0x5e4`).
pub const DROP_COOLDOWN_SECONDS: f32 = 0.5;

/// The least damage that drops a pad.
pub const DROP_DAMAGE: f32 = 0.1;

/// One craft's counted pads. Stays at zero for a craft with no meter.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PadMeter {
    pub count: u8,
    pub cooldown: f32,
}

impl PadMeter {
    /// A new pad, up to the craft's `cap`.
    pub fn pad(&mut self, cap: u8) {
        self.count = self.count.saturating_add(1).min(cap);
    }

    /// `lost` shield to a wall or a weapon.
    pub fn damaged(&mut self, lost: f32) {
        if lost >= DROP_DAMAGE && self.cooldown <= 0.0 && self.count > 0 {
            self.count -= 1;
            self.cooldown = DROP_COOLDOWN_SECONDS;
        }
    }

    pub fn tick(&mut self, dt: f32) {
        self.cooldown = (self.cooldown - dt).max(0.0);
    }

    /// The line was crossed.
    pub fn lap(&mut self) {
        self.count = 0;
    }
}

impl Ship {
    /// The handling the craft flies this tick: the file's, with the engine amount moved by
    /// `(count - cap / 2) * (2 * range / cap)` for a craft with a pad meter, the executable's
    /// law (`cap / 2` truncated).
    #[must_use]
    pub fn driven_handling(&self) -> Handling {
        let mut handling = self.handling;
        if let Some(cap) = self.armament.pad_meter {
            let range = self.armament.pad_engine_range * ENGINE_AMOUNT_SCALE;
            let step = range * 2.0 / f32::from(cap);
            let off_middle = f32::from(self.pad_meter.count) - f32::from(cap / 2);
            handling.engine.amount += off_middle * step;
        }
        handling
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pads_count_to_the_cap_and_damage_takes_one_back_at_most_twice_a_second() {
        let mut meter = PadMeter::default();
        for _ in 0..12 {
            meter.pad(10);
        }
        assert_eq!(meter.count, 10);
        meter.damaged(0.05);
        assert_eq!(meter.count, 10, "below the least damage");
        meter.damaged(1.0);
        meter.damaged(1.0);
        assert_eq!(meter.count, 9, "inside the cooldown");
        meter.tick(DROP_COOLDOWN_SECONDS);
        meter.damaged(1.0);
        assert_eq!(meter.count, 8);
        meter.lap();
        assert_eq!(meter.count, 0);
        meter.tick(1.0);
        meter.damaged(1.0);
        assert_eq!(meter.count, 0, "nothing to take");
    }

    /// 2048's Feisar prototype authors a 250 range over 10 pads, scaled by the engine's
    /// `0.001`: `-0.25` at no pads, nothing at 5, `+0.25` at 10.
    #[test]
    fn the_engine_amount_moves_from_minus_to_plus_the_range_across_the_count() {
        let mut ship = Ship::default();
        ship.armament.pad_meter = Some(10);
        ship.armament.pad_engine_range = 250.0;
        ship.handling.engine.amount = 1.0;
        for (count, amount) in [(0, 0.75), (5, 1.0), (7, 1.1), (10, 1.25)] {
            ship.pad_meter.count = count;
            let got = ship.driven_handling().engine.amount;
            assert!((got - amount).abs() < 1.0e-6, "{count} pads: {got}");
        }
        ship.armament.pad_meter = None;
        assert_eq!(ship.driven_handling().engine.amount, 1.0);
    }
}
