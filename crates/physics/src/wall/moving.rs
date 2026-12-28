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

/// Rounds of setting a hull back: one for each part and face it may be in.
const ROUNDS: usize = 4;

/// The hull's deepest sample behind a part, and how deep.
fn deepest<R: Raycaster + ?Sized>(
    body: &Body,
    handling: &Handling,
    env: &Environment,
    raycaster: &R,
    from: Vec3,
) -> Option<(RaycastHit, f32)> {
    let mut deepest: Option<(RaycastHit, f32)> = None;
    for sample in hull_sample_points(body, handling) {
        let Some(hit) = raycaster.came_through(from, sample, env.self_collider) else {
            continue;
        };
        let depth = (hit.point - sample).dot(hit.normal);
        if deepest.is_none_or(|(_, most)| depth > most) {
            deepest = Some((hit, depth));
        }
    }
    deepest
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
    let extents = hull_half_extents(body, handling);
    let mut way = Aabb::from_segment(from, body.position);
    way.min -= extents;
    way.max += extents;
    let usable = extents.max_element() > MIN_HULL_EXTENT;
    if !usable || !raycaster.moves_near(&way) {
        return;
    }
    for _ in 0..ROUNDS {
        match deepest(body, handling, env, raycaster, from) {
            Some((hit, depth)) if depth > OVERLAP => {
                body.position += hit.normal * (depth - OVERLAP);
            }
            _ => return,
        }
    }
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
