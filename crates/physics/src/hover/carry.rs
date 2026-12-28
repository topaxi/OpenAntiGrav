//! A craft over a floor that moves (`docs/physics/moving-collision.md`, "Over a floor").
//!
//! The forces of a tick are evaluated as the floor sees the craft: its velocity less the floor's.
//! Grip, drag and brakes then hold it to the floor, and the hover spring damps the speed at which
//! the two close.
//!
//! Forces alone would let a craft fall behind a floor that starts, stops or turns round between
//! two keys, so a craft that was hovering takes the floor's own change of speed at once. It takes
//! no more than that: a floor that drops away or stops rising is left by a craft that flies on.

use oag_core::math::Vec3;

use crate::collide::{Aabb, Ray, Raycaster};
use crate::forces::Environment;
use crate::params::Handling;
use crate::ship::{Body, ShipState};

/// The motion taken off a craft's while its forces are evaluated.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Floor {
    velocity: Vec3,
    turning: Vec3,
}

impl Floor {
    /// Gives `body` back what [`onto`] took.
    pub(crate) fn off(self, body: &mut Body) {
        if self != Self::default() {
            body.linear_velocity += self.velocity;
            body.angular_velocity += self.turning;
        }
    }
}

/// Finds the moving floor under the craft's centre, gives the craft the floor's change of speed
/// and leaves its velocity relative to the floor.
///
/// A floor that does not carry counts along its normal alone: it lifts and slides away.
pub(crate) fn onto<R: Raycaster + ?Sized>(
    state: &mut ShipState,
    handling: &Handling,
    env: &Environment,
    raycaster: &R,
    dt: f32,
) -> Floor {
    let up = state.body.up();
    let target = super::capped_target_height(
        handling,
        state.mag_lock_blend,
        state.slowdown_timer,
        state.hover_cap,
    );
    let drop = (state.hover_rig.offsets().iter()).fold(0.0f32, |drop, probe| drop.max(-probe.y));
    let ray = Ray::new(state.body.position, -up, target + drop);
    if !raycaster.moves_near(&Aabb::from_segment(ray.origin, ray.end())) {
        return Floor::default();
    }
    let hit = raycaster
        .raycast(ray, env.self_collider, false)
        .filter(|hit| hit.surface.is_hoverable());
    let Some((hit, motion)) =
        hit.and_then(|hit| Some((hit, raycaster.motion(hit.collider, hit.point)?)))
    else {
        return Floor::default();
    };

    let normal = hit.normal;
    let rising = motion.velocity.dot(normal);
    let body = &mut state.body;
    if state.grounded > 0.0 {
        // Never past the floor's own speed: a craft already leaving it needs no push.
        let short = rising - body.linear_velocity.dot(normal);
        let rise = motion.change.dot(normal);
        let mut change = normal * rise.min(short).max(0.0);
        if motion.carries {
            change += motion.change - normal * rise;
            body.angular_velocity += motion.turning_change;
        }
        body.linear_velocity += change;
        // The floor has gone this tick's way already; the integrator takes the craft there only
        // at the end of it.
        body.position += change * dt;
    }

    let floor = if motion.carries {
        Floor {
            velocity: motion.velocity,
            turning: motion.turning,
        }
    } else {
        Floor {
            velocity: normal * rising,
            turning: Vec3::ZERO,
        }
    };
    body.linear_velocity -= floor.velocity;
    body.angular_velocity -= floor.turning;
    floor
}

#[cfg(test)]
mod tests;
