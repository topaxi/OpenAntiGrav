//! The part of a world that moves: a lift, a gate, a sliding wall.
//!
//! Every part keeps its triangles, and the tree over them, in its own space, and a query's ray
//! is taken into that space: nothing is built again when a part moves. Where a part stands is a
//! function of the race's tick and its start alone ([`Path::place`]), so a replay, a rewind and
//! another machine arrive at the same world from the same tick
//! (`docs/physics/moving-collision.md`).

mod path;

#[cfg(target_os = "psp")]
use alloc::{sync::Arc, vec::Vec};
#[cfg(not(target_os = "psp"))]
use std::sync::Arc;

use oag_core::TickRate;
use oag_core::math::Vec3;

use super::{Aabb, Ray, RaycastHit, Raycaster, Surface, Tie, TriangleSoup};

pub use path::{Keys, Path, Place};

/// What a part's motion counts its ticks from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Start {
    /// The race's first tick.
    #[default]
    Clock,
    /// The start with this index of those [`super::CollisionWorld::move_parts_to`] is given. The
    /// part stands at its beginning until there is one.
    Trigger(usize),
}

/// One collider and how it moves.
#[derive(Debug, Clone)]
pub struct Part {
    soup: TriangleSoup,
    path: Path,
    start: Start,
}

impl Part {
    /// `soup`, whose vertices are in the part's own space, moved along `path` from `start`. The
    /// world gives it its collider index.
    #[must_use]
    pub fn new(soup: TriangleSoup, path: Path, start: Start) -> Self {
        Self { soup, path, start }
    }

    /// Ticks into the motion at `tick`.
    fn elapsed(&self, tick: u64, starts: &[Option<u64>]) -> u64 {
        match self.start {
            Start::Clock => tick,
            Start::Trigger(index) => match starts.get(index) {
                Some(&Some(start)) => tick.saturating_sub(start),
                _ => 0,
            },
        }
    }
}

/// Where a part is this tick.
#[derive(Debug, Clone, Copy)]
struct Placed {
    now: Place,
    /// Where it was a tick earlier.
    before: Place,
    /// A box round it, in the world.
    bounds: Aabb,
}

/// The parts of a world and where they are.
#[derive(Debug, Clone)]
pub(super) struct Moving {
    parts: Arc<[Part]>,
    placed: Vec<Placed>,
    /// The first part's collider index; the others follow it.
    first: u32,
}

impl Moving {
    /// `parts` as they stand at tick 0, their collider indices counted from `first`.
    pub(super) fn new(mut parts: Vec<Part>, first: u32) -> Self {
        for (index, part) in parts.iter_mut().enumerate() {
            part.soup.collider = first + index as u32;
            // Here and not on the first query: the parts are shared by every copy of the world.
            let _ = part.soup.tree();
        }
        let mut moving = Self {
            parts: parts.into(),
            placed: Vec::new(),
            first,
        };
        moving.move_to(0, &[]);
        moving
    }

    pub(super) fn move_to(&mut self, tick: u64, starts: &[Option<u64>]) {
        self.placed.clear();
        self.placed.extend(self.parts.iter().map(|part| {
            let elapsed = part.elapsed(tick, starts);
            let now = part.path.place(elapsed);
            Placed {
                now,
                before: part.path.place(elapsed.saturating_sub(1)),
                bounds: bounds(&part.soup, &now),
            }
        }));
    }

    /// The parts a query over `reach` with these arguments asks, in collider order.
    fn asked(
        &self,
        reach: Aabb,
        skip: Option<u32>,
        include_reset: bool,
    ) -> impl Iterator<Item = (&TriangleSoup, &Placed)> {
        self.parts
            .iter()
            .zip(&self.placed)
            .map(|(part, placed)| (&part.soup, placed))
            .filter(move |(soup, placed)| {
                super::Fixed::asks(soup, skip, include_reset) && reach.overlaps(&placed.bounds)
            })
    }

    /// `nearest`, or the hit on a part that replaces it.
    pub(super) fn nearer(
        &self,
        mut nearest: Option<RaycastHit>,
        ray: Ray,
        skip: Option<u32>,
        include_reset: bool,
        tie: Tie,
    ) -> Option<RaycastHit> {
        let _span = crate::tick_span::enter(crate::tick_span::Part::Collision);
        for (soup, placed) in self.asked(segment(&ray), skip, include_reset) {
            let Some(hit) = soup.raycast(inside(&ray, &placed.now), skip, include_reset) else {
                continue;
            };
            if nearest.is_none_or(|best| tie.replaces(hit.distance, best.distance)) {
                nearest = Some(outside(&hit, &ray, &placed.now));
            }
        }
        nearest
    }

    /// [`Self::nearer`] among the [`Surface::Reset`] parts alone.
    pub(super) fn nearer_reset(
        &self,
        mut nearest: Option<RaycastHit>,
        ray: Ray,
        skip: Option<u32>,
        tie: Tie,
    ) -> Option<RaycastHit> {
        for (soup, placed) in self.asked(segment(&ray), skip, true) {
            if soup.surface != Surface::Reset {
                continue;
            }
            let Some(hit) = soup.raycast(inside(&ray, &placed.now), skip, true) else {
                continue;
            };
            if nearest.is_none_or(|best| tie.replaces(hit.distance, best.distance)) {
                nearest = Some(outside(&hit, &ray, &placed.now));
            }
        }
        nearest
    }

    /// Whether a [`Surface::Reset`] part may meet `bounds`.
    pub(super) fn reset_near(&self, bounds: &Aabb) -> bool {
        self.asked(*bounds, None, true)
            .any(|(soup, _)| soup.surface == Surface::Reset)
    }

    /// Every hit on a part, written to `out` from slot `found` on. The slots filled in all.
    pub(super) fn append_all(
        &self,
        ray: Ray,
        skip: Option<u32>,
        include_reset: bool,
        out: &mut [Option<RaycastHit>],
        mut found: usize,
    ) -> usize {
        for (soup, placed) in self.asked(segment(&ray), skip, include_reset) {
            let slots = &mut out[found..];
            let more = soup.raycast_all(inside(&ray, &placed.now), skip, include_reset, slots);
            for slot in &mut slots[..more] {
                *slot = slot.map(|hit| outside(&hit, &ray, &placed.now));
            }
            found += more;
        }
        found
    }

    /// Hands `each` every triangle that may meet `bounds`, where it stands now.
    pub(super) fn triangles(&self, bounds: &Aabb, mut each: impl FnMut(Surface, [Vec3; 3])) {
        for (soup, placed) in self.asked(*bounds, None, true) {
            for index in 0..soup.triangles.len() as u32 {
                let corners = soup.corners(index).map(|at| placed.now.to_world(at));
                let mut round = Aabb::EMPTY;
                for corner in corners {
                    round.expand(corner);
                }
                if bounds.overlaps(&round) {
                    each(soup.surface, corners);
                }
            }
        }
    }

    /// How fast the part with this collider index moves where it is at `point`, in units a
    /// second: its way since the last tick.
    pub(super) fn velocity(&self, collider: u32, point: Vec3) -> Vec3 {
        let placed = collider
            .checked_sub(self.first)
            .and_then(|index| self.placed.get(index as usize));
        let Some(placed) = placed else {
            return Vec3::ZERO;
        };
        let own = placed.now.to_local(point);
        (placed.now.to_world(own) - placed.before.to_world(own)) * TickRate::DEFAULT.hz() as f32
    }
}

fn segment(ray: &Ray) -> Aabb {
    Aabb::from_segment(ray.origin, ray.end())
}

/// `ray` in the space of a part at `place`. Its length is the same there.
fn inside(ray: &Ray, place: &Place) -> Ray {
    Ray::new(
        place.to_local(ray.origin),
        place.turned_in(ray.direction),
        ray.length,
    )
}

/// `hit`, reported in the space of a part at `place`, as the world has it.
fn outside(hit: &RaycastHit, ray: &Ray, place: &Place) -> RaycastHit {
    RaycastHit {
        point: ray.origin + ray.direction * hit.distance,
        normal: place.turned_out(hit.normal).normalize_or_zero(),
        triangle: hit
            .triangle
            .map(|corners| corners.map(|corner| place.to_world(corner))),
        ..*hit
    }
}

/// A box round `soup` at `place`: round its own box's corners, with room for their rounding.
fn bounds(soup: &TriangleSoup, place: &Place) -> Aabb {
    const ROOM: f32 = 1e-5;
    let own = soup.bounds;
    let mut bounds = Aabb::EMPTY;
    if own.min.x > own.max.x {
        return bounds;
    }
    for corner in 0..8 {
        let end = |bit: u32, low: f32, high: f32| if corner & bit == 0 { low } else { high };
        bounds.expand(place.to_world(Vec3::new(
            end(1, own.min.x, own.max.x),
            end(2, own.min.y, own.max.y),
            end(4, own.min.z, own.max.z),
        )));
    }
    let room = Vec3::splat(bounds.min.abs().max(bounds.max.abs()).max_element() * ROOM);
    bounds.min -= room;
    bounds.max += room;
    bounds
}

#[cfg(test)]
mod tests;
