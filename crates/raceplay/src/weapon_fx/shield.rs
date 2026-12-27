//! A fired Shield's shell: each craft's `ShipShield` state, one tick at a time, for the view and
//! for a race with no view. The law and its evidence are `oag_fx::shield`'s; a port draws the
//! shell [`worn`] names: the title's `shipshield.vex` with [`ShipShield::scale`] and
//! [`ShipShield::shell_colour`], or the cockpit sphere with [`ShipShield::cockpit_scale`] and
//! [`ShipShield::colour`].
//!
//! **Zone Battle's absorb also raises a shell in the view and is not here.**

use oag_fx::shield::{Palette, ShipShield};
use oag_gameplay::MAX_SHIPS;

use crate::{Race, SimRace};

/// The model a craft's shield shows as in one view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shell {
    /// The hull-shaped shell, seen from outside.
    Hull,
    /// The sphere the original draws **instead** when the camera is inside the craft.
    Cockpit,
}

/// Which shell a shield that is `up` shows as, in a view that leaves this craft's hull out
/// (`hull_hidden`); `own` for the viewed craft, the only one that can have the sphere
/// (`ShipShield_Update` branches on `craft+0x6d`, set for the local player alone).
#[must_use]
pub fn worn(up: bool, hull_hidden: bool, own: bool) -> Option<Shell> {
    match (up, hull_hidden, own) {
        (false, ..) | (true, true, false) => None,
        (true, false, _) => Some(Shell::Hull),
        (true, true, true) => Some(Shell::Cockpit),
    }
}

/// One tick of every shell.
///
/// **The fade is started by the timer running out, not by a second timer of its own**, so the
/// thing a player sees cannot outlive or undershoot the thing that protected. The original has
/// the same single source: `Shield_Update` (`0x08861630`) is what both lowers the fire flag and
/// calls the visual's deactivate, in that order, on the tick the countdown reaches zero.
///
/// The shell is **not** hidden here - `ShipShield::deactivate` starts a fade the shell finishes
/// on its own, so a shell outlives its craft's protection by a few frames, on purpose.
///
/// Runs over every slot rather than the active ones: skipping the advance would freeze a
/// mid-fade shell for a craft that comes back.
pub(crate) fn advance(shields: &mut [ShipShield; MAX_SHIPS], core: &SimRace) {
    for (slot, shield) in shields.iter_mut().enumerate() {
        if core.sim.world.ships[slot].physics.shield_pickup_timer <= 0.0 {
            shield.deactivate();
        }
        shield.advance(core.sim.dt);
    }
}

/// The shell tint a title's [`oag_title::ShieldPalette`] names.
#[must_use]
pub fn palette_of(name: oag_title::ShieldPalette) -> Palette {
    match name {
        oag_title::ShieldPalette::Hd => oag_fx::shield::HD_PALETTE,
        oag_title::ShieldPalette::Omega => oag_fx::shield::OMEGA_PALETTE,
        oag_title::ShieldPalette::Ps2Pulse => oag_fx::shield::PS2_PULSE_PALETTE,
        oag_title::ShieldPalette::Pulse => oag_fx::shield::PULSE_PALETTE,
    }
}

impl Race {
    /// One craft's shield shell, by slot.
    #[must_use]
    pub fn shield_of(&self, slot: usize) -> &ShipShield {
        #[cfg(feature = "view")]
        return &self.view.shield[slot];
        #[cfg(not(feature = "view"))]
        return &self.fx.weapons.shields[slot];
    }

    /// `slot`'s shield coming up, if this tick is drawn.
    pub(crate) fn shield_activate(&mut self, slot: usize) {
        #[cfg(feature = "view")]
        crate::stage::stage!(self).shield_activate(slot);
        #[cfg(not(feature = "view"))]
        if !self.quiet {
            self.fx.weapons.shields[slot].activate();
        }
    }

    /// An absorbed hit on `slot`'s shell, which bulges it. The view journals it too, for a
    /// network client's replayed tick.
    pub(crate) fn shield_hit(&mut self, slot: usize) {
        #[cfg(feature = "view")]
        crate::stage::stage!(self).shield_hit(&self.core, slot);
        #[cfg(not(feature = "view"))]
        if !self.quiet {
            self.fx.weapons.shields[slot].hit();
        }
    }

    /// The shell `slot` shows in a race with no view ([`worn`]), from what the port last told
    /// [`Race::set_own_hull_hidden`].
    #[cfg(not(feature = "view"))]
    #[must_use]
    pub fn shield_worn(&self, slot: usize) -> Option<Shell> {
        let own = slot == self.core.player_slot();
        worn(
            self.core.sim.world.ships[slot].in_world() && self.shield_of(slot).visible(),
            own && self.fx.weapons.own_hull_hidden,
            own,
        )
    }

    /// The palette of a port's shells, and each slot's own settled colour where its livery
    /// gives one.
    #[cfg(not(feature = "view"))]
    pub fn set_shields(&mut self, palette: Palette, targets: &[Option<[f32; 4]>]) {
        self.fx.weapons.shields = std::array::from_fn(|slot| {
            ShipShield::with_palette(Palette {
                target: targets
                    .get(slot)
                    .copied()
                    .flatten()
                    .unwrap_or(palette.target),
                ..palette
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{Shell, worn};

    /// The cockpit sphere is the viewed craft's alone, in place of its shell.
    #[test]
    fn a_shield_shows_as_the_shell_or_the_sphere_and_never_both() {
        assert_eq!(worn(false, false, true), None);
        assert_eq!(worn(true, false, false), Some(Shell::Hull));
        assert_eq!(worn(true, false, true), Some(Shell::Hull));
        assert_eq!(worn(true, true, true), Some(Shell::Cockpit));
        assert_eq!(worn(true, true, false), None);
    }
}
