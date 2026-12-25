//! Detecting contact with `Reset Collision` geometry.
//!
//! `docs/ghidra/functions/psp-pulse-usa/collision.md` records, at confidence **86**, that the
//! `Reset` class is excluded from ordinary raycasts and **a contact with it triggers a respawn**.
//! This module is the detection only: a respawn needs a track spline this crate does not know.
//!
//! # Not recovered, so not here
//!
//! **Where the ship goes.** Nothing found says where; that decision lives in
//! `crates/raceplay/src/lib.rs`, which owns the spline, scored there as the low-confidence guess
//! it is. Keeping the split here means this module cannot quietly acquire an invented constant.
//!
//! # Why this does not go through [`Raycaster`](crate::collide::Raycaster)
//!
//! [`Raycaster::raycast`](crate::collide::Raycaster::raycast) returns the **nearest** hit across every collider, and `include_reset`
//! only makes `Reset` a *candidate*. A reset volume is usually below or outside the track, so a
//! probe at one passes through the floor first and the floor wins: a trigger that essentially
//! never fires. So this asks only the `Reset` colliders ([`CollisionWorld::nearest_reset`]: their
//! triangles in a tree of their own, the narrowphase shared, and the answer each collider's
//! nearest hit in ascending collider order would give, as `docs/architecture/determinism.md`
//! requires).
//!
//! # The probes are the hull's
//!
//! [`crate::wall::hull_probes`] plus one swept ray along the frame's displacement, as
//! [`crate::wall`] does: two probe sets would drift, showing as a trigger that fires for one side
//! of the hull only. Unlike a wall contact **no penetration depth is required**: a reset volume
//! is a trigger, so touching it is the event. Nothing here reads friction.

use oag_core::math::Vec3;

use crate::collide::{Aabb, CollisionWorld, Ray};
use crate::forces::Environment;
use crate::params::Handling;
use crate::ship::{Body, ShipState};
use crate::wall::{self, MIN_HULL_EXTENT};

/// A touch of `Reset` geometry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResetContact {
    /// Where the probe met the triangle, in world space.
    pub point: Vec3,
    /// The triangle's normal, flipped to face the probe it came back along. Carried for a debug
    /// view: a respawn does not depend on which way the trigger's surface faces.
    pub normal: Vec3,
    /// Index of the reset collider that was touched.
    pub collider: u32,
    /// Set when the swept ray, not a hull probe, found it: a ship falling off the track crosses
    /// a reset volume's top face at speed, which a probe from the end position cannot see.
    pub swept: bool,
}

/// Whether the ship touched any `Reset` geometry this frame.
///
/// `previous_position` is where the body was before this frame moved it. Passing the position
/// from before force evaluation rather than before integration sweeps slightly further, the safe
/// direction for a trigger: a missed reset strands a ship, a marginally early one costs nothing.
#[must_use]
pub fn contact(
    state: &ShipState,
    handling: &Handling,
    env: &Environment,
    world: &CollisionWorld,
    previous_position: Vec3,
) -> Option<ResetContact> {
    let body = &state.body;

    let bounds = bounds(body, handling, previous_position);
    let bounded = bounds.min.is_finite() && bounds.max.is_finite();
    if bounded && !world.reset_near(&bounds) {
        return None;
    }

    // The swept ray first: it catches a ship dropping through a volume's face between frames.
    // Every ray is cast in one batch and the first that found something, in this order, wins.
    let mut rays = [Ray::new(Vec3::ZERO, Vec3::ZERO, 0.0); 1 + wall::HULL_PROBES];
    let mut directions = [Vec3::ZERO; 1 + wall::HULL_PROBES];
    let mut count = 0;
    let displacement = body.position - previous_position;
    let travelled = displacement.length();
    let moved = travelled > MIN_HULL_EXTENT;
    if moved {
        let direction = displacement / travelled;
        rays[count] = Ray::new(previous_position, direction, travelled);
        directions[count] = direction;
        count += 1;
    }
    for (origin, direction, reach) in wall::hull_probes(body, handling) {
        let probeable = reach > MIN_HULL_EXTENT;
        if !probeable {
            continue;
        }
        rays[count] = Ray::new(origin, direction, reach);
        directions[count] = direction;
        count += 1;
    }

    let mut hits = [None; 1 + wall::HULL_PROBES];
    world.nearest_reset_each(&rays[..count], env.self_collider, &mut hits[..count]);
    let (index, hit) = hits[..count]
        .iter()
        .enumerate()
        .find_map(|(index, hit)| hit.map(|hit| (index, hit)))?;
    Some(ResetContact {
        point: hit.point,
        normal: wall::facing(hit.normal, directions[index]),
        collider: hit.collider,
        swept: moved && index == 0,
    })
}

/// A box round every ray [`contact`] casts: the hull where it is now, and the way it came.
fn bounds(body: &Body, handling: &Handling, previous_position: Vec3) -> Aabb {
    /// Far above the few roundings in a ray's end.
    const ROOM: f32 = 1e-5;
    let half = wall::hull_half_extents(body, handling);
    let mut bounds = Aabb::from_segment(previous_position, body.position);
    bounds.expand(body.position - half);
    bounds.expand(body.position + half);
    // One for every axis: a ray's end is rounded by its whole length.
    let largest = bounds.min.abs().max(bounds.max.abs()).max(half);
    let room = Vec3::splat(largest.max_element() * ROOM);
    bounds.min -= room;
    bounds.max += room;
    bounds
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collide::{Surface, TriangleSoup};
    use crate::params::Dimensions;
    use oag_core::math::Quat;

    fn handling() -> Handling {
        Handling {
            dimensions: Dimensions {
                width: 2.0,
                height: 1.0,
                length: 4.0,
                ..Handling::ZERO.dimensions
            },
            ..Handling::ZERO
        }
    }

    /// A large quad in the plane `x = at`.
    fn quad(at: f32, surface: Surface, collider: u32) -> TriangleSoup {
        TriangleSoup::new(
            vec![
                [at, -100.0, -100.0],
                [at, 100.0, -100.0],
                [at, 100.0, 100.0],
                [at, -100.0, 100.0],
            ],
            vec![[0, 1, 2], [0, 2, 3]],
            Vec::new(),
            surface,
            collider,
        )
    }

    fn ship_at(x: f32) -> ShipState {
        ShipState {
            body: Body {
                position: Vec3::new(x, 0.0, 0.0),
                mass: 1.0,
                ..Body::default()
            },
            ..ShipState::default()
        }
    }

    fn world(colliders: Vec<TriangleSoup>) -> CollisionWorld {
        let mut world = CollisionWorld::new();
        for c in colliders {
            world.push(c);
        }
        world
    }

    #[test]
    fn a_hull_overlapping_a_reset_volume_reports_a_contact() {
        let state = ship_at(1.0);
        let found = contact(
            &state,
            &handling(),
            &Environment::default(),
            &world(vec![quad(1.6, Surface::Reset, 0)]),
            state.body.position,
        )
        .expect("a reset contact");
        assert_eq!(found.collider, 0);
        assert!(!found.swept);
    }

    /// The masking case, and the whole reason this does not go through
    /// `Raycaster`: a reset volume sits behind a floor, which every ordinary
    /// nearest-hit query would return instead. Delete the per-collider filter and
    /// this fails.
    #[test]
    fn a_reset_volume_behind_a_floor_is_still_found() {
        let state = ship_at(1.0);
        let found = contact(
            &state,
            &handling(),
            &Environment::default(),
            &world(vec![
                // Nearer, and not a reset: exactly what would win a nearest-hit.
                quad(1.4, Surface::Floor, 0),
                quad(1.6, Surface::Reset, 1),
            ]),
            state.body.position,
        )
        .expect("the reset behind the floor");
        assert_eq!(found.collider, 1);
    }

    /// A ship dropping through a volume's face between two frames must still
    /// trigger. Without the swept ray it lands clear on the far side and no hull
    /// probe reaches back to a zero-thickness shell.
    #[test]
    fn a_reset_volume_crossed_within_one_frame_is_caught_by_the_sweep() {
        let mut state = ship_at(20.0);
        state.body.linear_velocity = Vec3::new(200.0, 0.0, 0.0);
        let found = contact(
            &state,
            &handling(),
            &Environment::default(),
            &world(vec![quad(5.0, Surface::Reset, 3)]),
            Vec3::new(-5.0, 0.0, 0.0),
        )
        .expect("the swept reset contact");
        assert!(found.swept);
        assert_eq!(found.collider, 3);
    }

    /// Nothing but reset geometry may trigger a respawn, or a race ends the
    /// moment a ship touches the ground.
    #[test]
    fn no_other_surface_class_triggers_a_reset() {
        for surface in [Surface::Wall, Surface::Floor, Surface::MagFloor] {
            let state = ship_at(1.0);
            assert_eq!(
                contact(
                    &state,
                    &handling(),
                    &Environment::default(),
                    &world(vec![quad(1.6, surface, 0)]),
                    state.body.position,
                ),
                None,
                "{surface:?} triggered a reset"
            );
        }
    }

    #[test]
    fn open_space_triggers_nothing() {
        let state = ship_at(0.0);
        assert_eq!(
            contact(
                &state,
                &handling(),
                &Environment::default(),
                &CollisionWorld::new(),
                state.body.position,
            ),
            None
        );
    }

    /// A reset volume out of the hull's reach is not a contact: the trigger is
    /// touching it, not being near it.
    #[test]
    fn a_reset_volume_out_of_reach_is_not_a_contact() {
        let state = ship_at(0.0);
        assert_eq!(
            contact(
                &state,
                &handling(),
                &Environment::default(),
                &world(vec![quad(50.0, Surface::Reset, 0)]),
                state.body.position,
            ),
            None
        );
    }

    /// No ray of a contact leaves the box that decides whether any is cast.
    #[test]
    fn every_ray_ends_inside_the_bounds() {
        let mut rng = oag_core::rng::Rng::new(4);
        let mut spread = |by: f32| {
            let v = Vec3::new(rng.next_f32(), rng.next_f32(), rng.next_f32());
            (v - Vec3::splat(0.5)) * by
        };
        for round in 0..20_000 {
            let far = [0.0, 10.0, 5e3, 1e6][round % 4];
            let mut handling = handling();
            if round % 3 == 0 {
                handling.dimensions.height = 0.0;
            }
            let turn = spread(2.0);
            let body = Body {
                position: spread(far),
                orientation: Quat::from_xyzw(turn.x, turn.y, turn.z, 0.5).normalize(),
                ..Body::default()
            };
            let previous = body.position + spread([0.0, 1.0, 40.0][round % 3]);
            let bounds = bounds(&body, &handling, previous);
            let inside = |at: Vec3| at.cmpge(bounds.min).all() && at.cmple(bounds.max).all();
            for (origin, direction, reach) in wall::hull_probes(&body, &handling) {
                assert!(inside(origin) && inside(Ray::new(origin, direction, reach).end()));
            }
            let moved = body.position - previous;
            let travelled = moved.length();
            let sweep = Ray::new(previous, moved / travelled.max(1e-20), travelled);
            assert!(inside(previous) && inside(sweep.end()));
        }
    }

    /// A zero hull cannot probe, and a ship that has not moved has nothing to
    /// sweep, so a degenerate parameter set is a quiet no-op rather than a panic.
    #[test]
    fn a_degenerate_hull_that_has_not_moved_finds_nothing() {
        let state = ship_at(1.0);
        assert_eq!(
            contact(
                &state,
                &Handling::ZERO,
                &Environment::default(),
                &world(vec![quad(1.6, Surface::Reset, 0)]),
                state.body.position,
            ),
            None
        );
    }
}
