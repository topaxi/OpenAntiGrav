//! What keeps a craft on its grid slot until the green light.
//!
//! The force law runs in the grid state as it does in a race, so a craft on a slope is pulled
//! down it and turned by the hover's lean. Omega's ship update undoes both after every step
//! (`docs/ghidra/functions/ps4-omega-eu/grid-hold.md`): the craft is put back over its spawn
//! point, free only along its own up axis, and faces its spawn heading again, with the pitch and
//! the roll the physics gave it. On its 2048-era circuits the whole spawn pose comes back. The
//! velocity and the angular rate are left as they are.

use oag_core::math::{Mat3, Quat, Vec3};

use crate::ship::Body;

/// Where a craft was put on the grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridSlot {
    /// The spawn position, world space.
    pub position: Vec3,
    /// The spawn heading, a unit vector.
    pub forward: Vec3,
    /// The spawn attitude, whose nose [`Self::forward`] is.
    pub orientation: Quat,
}

impl GridSlot {
    /// The slot `body` stands on.
    #[must_use]
    pub fn of(body: &Body) -> Self {
        Self {
            position: body.position,
            forward: body.forward(),
            orientation: body.orientation,
        }
    }

    /// Puts `body` back into the whole pose it was placed in, height and lean included.
    pub fn pin(&self, body: &mut Body) {
        body.position = self.position;
        body.orientation = self.orientation;
    }

    /// Puts `body` back on the slot. A body standing on end over its heading, which has no
    /// heading to give back, keeps its attitude.
    pub fn hold(&self, body: &mut Body) {
        let up = body.up();
        let off = self.position - body.position;
        body.position += off - up * off.dot(up);
        let level = self.forward - up * self.forward.dot(up);
        if let Some(forward) = level.try_normalize() {
            let back = -forward;
            body.orientation =
                Quat::from_mat3(&Mat3::from_cols(up.cross(back), up, back)).normalize();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_core::math::quat_from_axis_angle;

    fn body() -> Body {
        let mut body = crate::ShipState::default().body;
        body.position = Vec3::new(10.0, 5.0, -3.0);
        body.orientation = quat_from_axis_angle(Vec3::X, 0.2);
        body
    }

    /// A craft pushed off its slot and turned comes back over it, at the height, the pitch and
    /// the speed the step gave it.
    #[test]
    fn a_pushed_craft_comes_back_over_its_slot_at_its_new_height() {
        let mut held = body();
        let slot = GridSlot::of(&held);
        let up = held.up();
        held.position += held.right() * 0.4 + held.forward() * 0.3 + up * 0.25;
        held.orientation = quat_from_axis_angle(up, 0.1) * held.orientation;
        held.linear_velocity = Vec3::new(1.0, 2.0, 3.0);
        slot.hold(&mut held);
        assert!((held.position - (slot.position + up * 0.25)).length() < 1e-5);
        assert!(held.forward().dot(slot.forward) > 1.0 - 1e-6);
        assert!((held.up() - up).length() < 1e-5);
        assert_eq!(held.linear_velocity, Vec3::new(1.0, 2.0, 3.0));
    }

    /// A pinned craft gives back its height and its lean too, and keeps its speed.
    #[test]
    fn a_pinned_craft_is_back_in_its_spawn_pose() {
        let placed = body();
        let mut held = placed;
        let slot = GridSlot::of(&held);
        held.position += held.up() * 0.25;
        held.orientation = quat_from_axis_angle(held.right(), 0.05) * held.orientation;
        held.linear_velocity = Vec3::new(1.0, 2.0, 3.0);
        slot.pin(&mut held);
        assert_eq!(held.position, placed.position);
        assert_eq!(held.orientation, placed.orientation);
        assert_eq!(held.linear_velocity, Vec3::new(1.0, 2.0, 3.0));
    }

    /// The nose follows the lean: only the heading is the slot's.
    #[test]
    fn a_settled_lean_is_kept() {
        let mut held = body();
        let slot = GridSlot::of(&held);
        held.orientation = quat_from_axis_angle(held.right(), 0.05) * held.orientation;
        let leaned = held.orientation;
        slot.hold(&mut held);
        assert!(held.orientation.dot(leaned).abs() > 1.0 - 1e-6);
    }
}
