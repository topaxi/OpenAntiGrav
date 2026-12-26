//! The Omega Collection's hull contacts: one per box point, against the nearest triangle, at the
//! depth along the probe (`docs/ghidra/functions/ps4-omega-eu/box-mesh-contacts.md`).
//!
//! Three things part it from Pulse's ([`super::hull_contacts`]), and each moves a scrape:
//!
//! - **One contact a point.** The search keeps the nearest triangle that faces the box centre and
//!   nothing else, so a corner behind two triangles of a wall is pushed once.
//! - **The depth is measured along the probe**, from where the segment met the triangle to the box
//!   point, and the push-out still runs along the normal. A front corner grazing a wall alongside
//!   is thrown out more than twice its perpendicular depth, which decides the step the next touch
//!   lands on. There is no depth limit and no test of where the point projects.
//! - **The left points come first.** The body's first row is its left axis.
//!
//! A race under the 2048 rules then shares a touch among the points that made it ([`share`]).

use oag_core::math::Vec3;

use super::{HULL_CONTACTS, HULL_PROBES, MIN_HULL_EXTENT, WallContact, hull_probes, probe_bounds};
use crate::collide::{Ray, RaycastHit, Raycaster, Region};
use crate::forces::Environment;
use crate::params::Handling;
use crate::ship::{Body, ShipState};

/// How a hull's points turn into contacts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HullContacts {
    /// Pulse's: every triangle a point is behind, at its perpendicular depth.
    EveryTriangle,
    /// Omega's: the nearest triangle alone, at the depth along the probe.
    Nearest {
        /// The race runs under the 2048 rules, which share a touch among the points that made it.
        shared: bool,
    },
}

/// This crate's probe index of each of the original's ten points: left before right, front before
/// rear, lower before upper, then the two flanks.
const ORDER: [usize; HULL_PROBES] = [2, 3, 0, 1, 6, 7, 4, 5, 9, 8];

/// Triangles a probe can cross before the nearest is picked. **Chosen, not measured**: the
/// original walks a candidate list of 1,024 indices.
const CANDIDATES: usize = 16;

/// A point's contact and how far along its probe the triangle stood, `0` at the box centre.
#[derive(Debug, Clone, Copy)]
struct Touch {
    contact: WallContact,
    along: f32,
}

/// The nearest triangle along `ray` that faces its origin, and whether the ray ran out of
/// [`CANDIDATES`].
pub(super) fn nearest_facing<R: Raycaster + ?Sized>(
    raycaster: &R,
    region: &Region,
    ray: Ray,
    skip: Option<u32>,
) -> (Option<RaycastHit>, bool) {
    let mut hits = [None; CANDIDATES];
    let count = raycaster.raycast_all_in(region, ray, skip, false, &mut hits);
    let mut nearest: Option<RaycastHit> = None;
    for hit in hits.iter().flatten().take(count) {
        let faces = hit.normal.dot(ray.direction) < 0.0;
        if faces && nearest.is_none_or(|best| hit.distance < best.distance) {
            nearest = Some(*hit);
        }
    }
    (nearest, count == CANDIDATES)
}

/// The nearest triangle of each point, in [`ORDER`], written to `out`. Returns how many there are
/// and how many probes ran out of [`CANDIDATES`].
pub(super) fn hull_contacts<R: Raycaster + ?Sized>(
    state: &ShipState,
    handling: &Handling,
    env: &Environment,
    raycaster: &R,
    shared: bool,
    out: &mut [Option<WallContact>; HULL_CONTACTS],
) -> (usize, u32) {
    let probes = hull_probes(&state.body, handling);
    let region = raycaster.region(&probe_bounds(&probes, 0.0));
    let mut touches = [None; HULL_PROBES];
    let mut dropped = 0;
    for (touch, probe) in touches.iter_mut().zip(ORDER) {
        let (origin, direction, reach) = probes[probe];
        let probeable = reach > MIN_HULL_EXTENT;
        if !probeable {
            continue;
        }
        let ray = Ray::new(origin, direction, reach);
        let (hit, full) = nearest_facing(raycaster, &region, ray, env.self_collider);
        dropped += u32::from(full);
        let Some(hit) = hit else { continue };
        let depth = reach - hit.distance;
        if depth > 0.0 {
            *touch = Some(Touch {
                contact: WallContact {
                    point: origin + direction * reach,
                    normal: hit.normal,
                    depth,
                    surface: hit.surface,
                    collider: hit.collider,
                },
                along: hit.distance / reach,
            });
        }
    }
    if shared {
        turn_the_nose(&mut touches, &state.body);
        share(&mut touches, &state.body);
    }
    let mut found = 0;
    for touch in touches.iter().flatten() {
        out[found] = Some(touch.contact);
        found += 1;
    }
    (found, dropped)
}

/// A normal's components along the body's left, up and forward rows, scaled and put back.
fn scale_in_rows(normal: Vec3, body: &Body, scale: Vec3) -> Vec3 {
    let (left, up, forward) = (-body.right(), body.up(), body.forward());
    left * (normal.dot(left) * scale.x)
        + up * (normal.dot(up) * scale.y)
        + forward * (normal.dot(forward) * scale.z)
}

/// The points on the front and the flanks, by [`ORDER`]'s places: the left three, the right three.
const NOSE: [[usize; 3]; 2] = [[0, 4, 8], [2, 6, 9]];

/// A wall that would turn the craft the way its touching corner already points is made to push the
/// other way: the normal's sideways part changes sign and grows by a quarter.
///
/// It takes a front or flank point past a quarter of its probe, a wall within `0.2` of upright and
/// a sideways part over `0.3`. With both sides touching such a wall one side alone turns: the left,
/// unless its wall is the nearer.
fn turn_the_nose(touches: &mut [Option<Touch>; HULL_PROBES], body: &Body) {
    let turns = |place: usize, sense: f32| {
        touches[place].is_some_and(|touch| {
            let normal = touch.contact.normal;
            !touch.contact.surface.is_hoverable()
                && touch.along > 0.25
                && normal.dot(body.up()).abs() < 0.2
                && normal.dot(-body.right()) * sense > 0.3
        })
    };
    let mut turning = [
        NOSE[0].map(|p| turns(p, 1.0)),
        NOSE[1].map(|p| turns(p, -1.0)),
    ];
    if turning[0].contains(&true) && turning[1].contains(&true) {
        let along = |side: usize, nth: usize| {
            turning[side][nth]
                .then_some(touches[NOSE[side][nth]])
                .flatten()
                .map(|touch| touch.along)
        };
        // Each later point replaces the reading of the ones before it. The right side's last two are
        // held against the left's reading and not their own.
        let mut left = along(0, 0).unwrap_or(1.0);
        for nth in [1, 2] {
            left = along(0, nth).filter(|t| *t < 1.0).unwrap_or(left);
        }
        let mut right = along(1, 0).unwrap_or(1.0);
        for nth in [1, 2] {
            right = along(1, nth).filter(|t| *t < left).unwrap_or(right);
        }
        turning[usize::from(right <= left)] = [false; 3];
    }
    for (places, turning) in NOSE.iter().zip(turning) {
        for (place, _) in places.iter().zip(turning).filter(|(_, turns)| *turns) {
            if let Some(touch) = &mut touches[*place] {
                let turned = Vec3::new(-1.25, 1.0, 1.0);
                touch.contact.normal = scale_in_rows(touch.contact.normal, body, turned);
            }
        }
    }
}

/// How far along its probe a triangle must stand for its touch to be shared.
const SHARED_FROM: f32 = 0.2;

/// Pairs of corners that share a touch, by [`ORDER`]'s places, and what each keeps along the
/// body's left, up and forward: the whole along the edge that joins them, half across it.
const PAIRS: [([(usize, usize); 4], Vec3); 3] = [
    ([(2, 6), (0, 4), (3, 7), (1, 5)], Vec3::new(0.5, 1.0, 0.5)),
    ([(0, 2), (4, 6), (5, 7), (1, 3)], Vec3::new(1.0, 0.5, 0.5)),
    ([(0, 1), (2, 3), (4, 5), (6, 7)], Vec3::new(0.5, 0.5, 1.0)),
];

/// Shortens the normals of points that touched together, so two corners against one wall push once
/// between them and not twice. The shortened normal carries through the whole resolver: the impulse,
/// the tangential speed it leaves and the push-out.
fn share(touches: &mut [Option<Touch>; HULL_PROBES], body: &Body) {
    let touched = touches.map(|touch| touch.is_some());
    let deep = touches.map(|touch| touch.is_some_and(|touch| touch.along > SHARED_FROM));
    let mut scale = |place: usize, by: Vec3| {
        if let Some(touch) = &mut touches[place] {
            touch.contact.normal = scale_in_rows(touch.contact.normal, body, by);
        }
    };
    for (pairs, by) in PAIRS {
        for (one, other) in pairs {
            if deep[one] && deep[other] {
                scale(one, by);
                scale(other, by);
            }
        }
    }
    // The corners a flank shares with are the ones that touched, and none too near the centre.
    for (flank, corners) in [(8, [0, 4]), (9, [2, 6])] {
        let touching = corners.map(|corner| touched[corner]);
        let far = corners
            .iter()
            .all(|&corner| deep[corner] || !touched[corner]);
        if !deep[flank] || !far || touching == [false; 2] {
            continue;
        }
        let (corner, own) = if touching == [true; 2] {
            (0.66, 0.33)
        } else {
            (0.5, 0.5)
        };
        for place in corners {
            scale(place, Vec3::splat(corner));
        }
        scale(flank, Vec3::splat(own));
    }
}

#[cfg(test)]
mod tests;
