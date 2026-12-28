//! A hull and the parts of the track that move (`docs/physics/moving-collision.md`, "Against a
//! wall").
//!
//! [`super::resolve`] finds a surface between the hull's centre and its sample points, no deeper
//! than [`super::MAX_CONTACT_DEPTH`]. A part can come further than that in one tick, or past the
//! centre. So before the contacts are taken, each sample's whole way since the last tick is
//! followed in the part's own space, and a hull a part has come through is set back on the side
//! it was on, overlapping by [`OVERLAP`]: from there the title's own contact law answers, with the
//! speed of the part taken off the hull's ([`against`]).

use oag_core::math::Vec3;

use super::{MIN_HULL_EXTENT, WallContact, hull_half_extents, hull_sample_points};
use crate::collide::{Aabb, RaycastHit, Raycaster};
use crate::forces::Environment;
use crate::laws::Laws;
use crate::params::Handling;
use crate::ship::{Body, ShipState};

/// How deep a hull is left in a part for the contact law to find.
const OVERLAP: f32 = 0.5;

/// How deep a hull may be left between two surfaces that will not both let it out.
const SQUEEZED: f32 = 0.5;

/// Rounds of looking for a place between them: pushed out of one and then the other, a hull closes
/// in on a corner that has room for it.
const TRIES: usize = 16;

/// How far from the hull a part counts as near: a floor pushes the hover probes away before the
/// hull is down on it ([`crate::hover`]'s penetration escape).
const NEAR: f32 = 2.0;

/// Rounds of setting a hull back: one for each part and face it may be in.
const ROUNDS: usize = 4;

/// The way out of the surface the hull's deepest sample is behind, and how deep it is. `face`
/// finds the surface between a sample and where the hull came from.
fn deepest(
    body: &Body,
    handling: &Handling,
    face: impl Fn(Vec3) -> Option<RaycastHit>,
) -> Option<(Vec3, f32)> {
    let mut deepest: Option<(Vec3, f32)> = None;
    for sample in hull_sample_points(body, handling) {
        let Some(hit) = face(sample) else {
            continue;
        };
        let depth = (hit.point - sample).dot(hit.normal);
        if deepest.is_none_or(|(_, most)| depth > most) {
            deepest = Some((hit.normal, depth));
        }
    }
    deepest
}

/// Whether a part may have met the hull on its way from `from`.
fn parts_near<R: Raycaster + ?Sized>(
    body: &Body,
    handling: &Handling,
    raycaster: &R,
    from: Vec3,
) -> bool {
    let extents = hull_half_extents(body, handling);
    let mut way = Aabb::from_segment(from, body.position);
    way.min -= extents + Vec3::splat(NEAR);
    way.max += extents + Vec3::splat(NEAR);
    let usable = extents.max_element() > MIN_HULL_EXTENT;
    usable && raycaster.moves_near(&way)
}

/// Sets the hull back out of every part that came through it since it stood at `from`, all but
/// [`OVERLAP`].
pub(crate) fn set_back<R: Raycaster + ?Sized>(
    state: &mut ShipState,
    handling: &Handling,
    env: &Environment,
    raycaster: &R,
    from: Vec3,
) {
    let body = &mut state.body;
    if !parts_near(body, handling, raycaster, from) {
        return;
    }
    let part = |to| raycaster.came_through(from, to, env.self_collider);
    for _ in 0..ROUNDS {
        let Some((out, depth)) = deepest(body, handling, part) else {
            break;
        };
        if depth <= OVERLAP {
            break;
        }
        body.position += out * (depth - OVERLAP);
    }
}

/// After the contacts of a hull near a part: finds it a place clear of the part and of what stands
/// still, and says whether there is none. The contacts push once for every box point, which can
/// carry a hull clean through a part close by.
///
/// A hull that is caught ends the tick on the open side of what stands still, inside the part.
/// The part goes on through it, so the race must take the craft away in the same tick.
pub(crate) fn caught<R: Raycaster + ?Sized>(
    state: &mut ShipState,
    handling: &Handling,
    env: &Environment,
    raycaster: &R,
    from: Vec3,
) -> bool {
    let body = &mut state.body;
    if !parts_near(body, handling, raycaster, from) {
        return false;
    }
    let part = |to| raycaster.came_through(from, to, env.self_collider);
    let still = |to| raycaster.stands_between(from, to, env.self_collider);
    for _ in 0..TRIES {
        let moved = deepest(body, handling, part);
        let stood = deepest(body, handling, still);
        let deeper = match (moved, stood) {
            (Some(moved), Some(stood)) if stood.1 > moved.1 => Some(stood),
            (moved, stood) => moved.or(stood),
        };
        let Some((out, depth)) = deeper else {
            return false;
        };
        body.position += out * depth;
    }
    if let Some((out, depth)) = deepest(body, handling, still) {
        body.position += out * depth;
    }
    deepest(body, handling, part).is_some_and(|(_, depth)| depth > SQUEEZED)
}

/// The speed of the surface `contact` is with, and the laws it is resolved by: a moving floor
/// gives no bounce, so it never throws a craft faster than it moves itself.
pub(super) fn against<R: Raycaster + ?Sized>(
    raycaster: &R,
    contact: &WallContact,
    laws: &Laws,
) -> Option<(Vec3, Laws)> {
    let motion = raycaster.motion(contact.collider, contact.point)?;
    let laws = Laws {
        floor_restitution: Some(0.0),
        ..*laws
    };
    Some((motion.velocity, laws))
}

#[cfg(test)]
mod tests;
