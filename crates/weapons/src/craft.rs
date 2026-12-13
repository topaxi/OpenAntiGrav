//! The craft, as the weapons see it.
//!
//! `oag_gameplay::Ship` carries a driver, a standing, handling and more, none of
//! which a weapon reads. This trait is the handful of fields a weapon does read
//! or write, so the weapons crate can sit below the crate that owns `Ship`.
//! Generic use, not `dyn`: monomorphisation keeps the float operations exactly
//! as they were when the code named `Ship` directly.

use oag_core::math::Vec3;
use oag_physics::{ShipState, params::Dimensions};

use crate::disruption::Disruption;

/// What a weapon needs of a craft.
pub trait Craft {
    /// Whether the slot holds a craft at all. An inactive slot is neither hit
    /// nor drained.
    fn active(&self) -> bool;

    /// The craft's dynamics: pose, velocity, shield.
    fn physics(&self) -> &ShipState;

    /// [`Self::physics`], writable.
    fn physics_mut(&mut self) -> &mut ShipState;

    /// The authored hull dimensions, which size a blast's reach and a beam's
    /// anchor.
    fn dimensions(&self) -> Dimensions;

    /// The hull's `Ship Muzzle` locator in the hull's own model space, the
    /// weapon node a Plasma bolt charges on and leaves from
    /// ([`crate::projectile::plasma::muzzle`]); `None` where the hull authors
    /// none or its class id is unread.
    fn muzzle(&self) -> Option<Vec3>;

    /// Seconds of slowdown credited this tick and not yet drained into the
    /// engine's timer; see [`crate::slowdown::drain`].
    fn pending_slowdown(&self) -> f32;

    /// [`Self::pending_slowdown`], writable.
    fn pending_slowdown_mut(&mut self) -> &mut f32;

    /// The smoothed height of a Quake's wave at this craft, `entity+0x870`.
    /// See [`crate::projectile::quake::smooth_lift`].
    fn quake_lift(&self) -> f32;

    /// [`Self::quake_lift`], writable.
    fn quake_lift_mut(&mut self) -> &mut f32;

    /// The thrust scale the craft's next engine step consumes; a beam's slow
    /// effect arms it.
    fn pending_thrust_scale_mut(&mut self) -> &mut f32;

    /// The disruption currently running on the craft.
    fn disruption(&self) -> &Disruption;

    /// [`Self::disruption`], writable.
    fn disruption_mut(&mut self) -> &mut Disruption;

    /// The up of the track sample the craft is located on (the original's
    /// `-(craft+0xb10)`), or `None` where it is not known or the title does not
    /// use it. See [`Self::launch_normal`].
    fn track_up(&self) -> Option<Vec3>;

    /// The normal a Rocket, Missile, Shuriken or Plasma bolt is born carrying:
    /// the located track's up, else the craft's own.
    fn launch_normal(&self) -> Vec3 {
        self.track_up().unwrap_or_else(|| self.physics().body.up())
    }

    /// Whether the craft's Cannon rounds are the heavy ones of the `GiftCannon` block.
    fn heavy_cannon(&self) -> bool {
        false
    }

    /// The scale this craft puts on the damage its weapons do to another craft: its authored
    /// `weapon_damage_multiplier`, `1` for a craft that authors none
    /// (`docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md`).
    fn damage_multiplier(&self) -> f32 {
        1.0
    }

    /// The scale this craft puts on the slowdown weapon hits owe it: its authored
    /// `weapon_slow_down_multiplier`, `1` for a craft that authors none
    /// (`docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md`).
    fn slow_down_multiplier(&self) -> f32 {
        1.0
    }

    /// The scale this craft puts on the push a blast gives it: its authored
    /// `weapon_blast_force_multiplier`, `1` for a craft that authors none (same page).
    fn blast_force_multiplier(&self) -> f32 {
        1.0
    }

    /// How far round the circuit the craft is, as the standings last computed
    /// it, or `None` before it has been located.
    fn progress(&self) -> Option<f32>;

    /// The ring point the craft was last located at on the course, which is
    /// where a repulser reads the corridor width.
    fn course_index(&self) -> Option<u32>;
}
