//! The AI kill floor: on a title whose damage code has it, an opponent the original driver
//! flies is destroyed outright once a hit leaves its shield under a race-wide floor, and
//! every such kill lowers the floor (`docs/ghidra/functions/ps3-hdfury-eu/ai-kill-floor.md`).
//!
//! HD's `Ship_ApplyDamage` (`0x000e7760`) runs the test inside each damage call, for the
//! AI role only (`ship+0x628c == 2`) in single-player modes:
//!
//! ```text
//! percent = shield_after / pool * 100
//! if percent < floor { shield = min(shield, -1); floor -= AIShipKillEnergyStep[class] }
//! ```
//!
//! and `RaceManager_Construct` (`0x0005d138`) starts each race on `AIShipKillEnergy[class]`.
//! Here the test runs once a tick, after every damage phase, over the opponents in slot
//! order. That agrees with the per-hit test: the floor only falls and nothing raises a
//! shield past a hit before the check, so a craft is under the floor only on the tick a hit
//! put it there. Two opponents put under it on the same tick are taken in slot order, the
//! second against the lowered floor, where the original takes them in hit order.
//!
//! **Only the original driver's craft.** The rule is the original opponent's, and this
//! project's own driver obeys the player's rules (`docs/gameplay/ai.md`, "Which AI flies"),
//! so under `--ai ours`, and in a race with several people (which keeps our driver), no
//! craft is held to it. The player is never held to it, as in the original.

use super::*;

/// The floor a race is on and how far each kill lowers it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct KillFloor {
    /// The current floor, a percentage of a craft's pool.
    pub(crate) floor: f32,
    /// What each kill takes off [`Self::floor`].
    pub(crate) step: f32,
}

impl KillFloor {
    /// A race's starting floor out of its class's `<AIShipKillBalancing>`.
    pub(crate) fn start(rule: oag_tables::handling::AiShipKill) -> Self {
        Self {
            floor: rule.energy,
            step: rule.energy_step,
        }
    }
}

/// Destroys each racing opponent in `slots` under `floor`, in slot order, lowering the
/// floor by its step per kill. Returns the slots destroyed.
pub(crate) fn apply(
    floor: &mut KillFloor,
    ships: &mut [oag_gameplay::Ship],
    slots: &[usize],
) -> Vec<usize> {
    let mut destroyed = Vec::new();
    for &slot in slots {
        let ship = &mut ships[slot];
        if !ship.active || ship.physics.craft_state != oag_physics::CraftState::Racing {
            continue;
        }
        let percent =
            oag_physics::damage::percent(ship.physics.shield, ship.handling.dimensions.shield);
        if percent < floor.floor {
            oag_physics::damage::destroy(&mut ship.physics);
            floor.floor -= floor.step;
            destroyed.push(slot);
        }
    }
    destroyed
}

impl RaceSim {
    /// [`apply`] over this tick's opponents, when the title has the rule and the original
    /// driver flies them.
    pub(super) fn apply_ai_kill_floor(&mut self) {
        let Some(floor) = self.ai_kill_floor.as_mut() else {
            return;
        };
        if self.original_ai.is_none() {
            return;
        }
        let count = self.world.ship_count as usize;
        let slots: Vec<usize> = (0..count)
            .filter(|&slot| self.world.controllers[slot] == oag_gameplay::Controller::Ai)
            .collect();
        apply(floor, &mut self.world.ships[..count], &slots);
    }

    /// The floor this race is on, `None` where the title has no such rule or its file
    /// authors none for the class.
    #[must_use]
    pub fn ai_kill_floor(&self) -> Option<f32> {
        self.ai_kill_floor.map(|floor| floor.floor)
    }
}

#[cfg(test)]
mod tests;
