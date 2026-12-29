//! The part of a world that moves: a lift, a gate, a sliding wall.
//!
//! Every part keeps its triangles, and the tree over them, in its own space, and a query's ray
//! is taken into that space: nothing is built again when a part moves. Where a part stands is a
//! function of the race's tick and its start alone ([`Path::place`]), so a replay, a rewind and
//! another machine arrive at the same world from the same tick
//! (`docs/physics/moving-collision.md`).

mod path;
mod run;

#[cfg(target_os = "psp")]
use alloc::{sync::Arc, vec::Vec};
#[cfg(not(target_os = "psp"))]
use std::sync::Arc;

use oag_core::TickRate;
use oag_core::math::Vec3;

use super::{Aabb, Ray, RaycastHit, Raycaster, Surface, Tie, TriangleSoup};

pub use path::{Keys, Path, Place};
pub use run::{Run, Way};

/// What a part's motion counts its ticks from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Start {
    /// The race's first tick.
    #[default]
    Clock,
    /// The run with this index of those [`super::CollisionWorld::move_parts_to`] is given. The
    /// part stands at its beginning where there is none.
    Trigger(usize),
}

/// One collider and how it moves.
#[derive(Debug, Clone)]
pub struct Part {
    soup: TriangleSoup,
    path: Path,
    start: Start,
    carries: bool,
}

impl Part {
    /// `soup`, whose vertices are in the part's own space, moved along `path` from `start`. The
    /// world gives it its collider index.
    #[must_use]
    pub fn new(soup: TriangleSoup, path: Path, start: Start) -> Self {
        Self {
            soup,
            path,
            start,
            carries: true,
        }
    }

    /// This part, taking a craft that hovers over it along (as without this call) or sliding away
    /// under it. Either way a floor that rises lifts the craft.
    #[must_use]
    pub fn carrying(mut self, carries: bool) -> Self {
        self.carries = carries;
        self
    }

    /// How it moves.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Its triangles, in its own space.
    #[must_use]
    pub fn soup(&self) -> &TriangleSoup {
        &self.soup
    }

    /// The box round it `elapsed` ticks into its motion, in the world.
    #[must_use]
    pub fn bounds_at(&self, elapsed: u64) -> Aabb {
        bounds(&self.soup, &self.path.place(elapsed))
    }

    /// What `ray` meets of it `elapsed` ticks into its motion.
    #[must_use]
    pub fn raycast_at(&self, elapsed: u64, ray: Ray) -> Option<RaycastHit> {
        let place = self.path.place(elapsed);
        let hit = self.soup.raycast(inside(&ray, &place), None, true)?;
        Some(outside(&hit, &ray, &place))
    }

    /// The run it goes by, of those [`super::CollisionWorld::move_parts_to`] takes; `None` for one
    /// that goes by the clock.
    #[must_use]
    pub fn run(&self, runs: &[Run]) -> Option<Run> {
        match self.start {
            Start::Clock => None,
            Start::Trigger(index) => Some(runs.get(index).copied().unwrap_or_default()),
        }
    }

    /// Which of those runs it goes by.
    #[must_use]
    pub fn trigger(&self) -> Option<usize> {
        match self.start {
            Start::Clock => None,
            Start::Trigger(index) => Some(index),
        }
    }

    /// Ticks into the motion at `tick`.
    #[must_use]
    pub fn elapsed(&self, tick: u64, runs: &[Run]) -> u64 {
        self.run(runs).map_or(tick, |run| run.elapsed(tick))
    }
}

/// Where a part is this tick.
#[derive(Debug, Clone, Copy)]
struct Placed {
    now: Place,
    /// Where it was one tick earlier, and two.
    before: [Place; 2],
    /// A box round it, in the world.
    bounds: Aabb,
    /// A box round where it is and where it was a tick earlier.
    swept: Aabb,
}

/// How a part moves where it is at one point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    /// Its way since the last tick, in units a second.
    pub velocity: Vec3,
    /// What [`Self::velocity`] is more than a tick earlier, for the same spot of the part.
    pub change: Vec3,
    /// Its turning since the last tick, in radians a second about each world axis.
    pub turning: Vec3,
    /// What [`Self::turning`] is more than a tick earlier.
    pub turning_change: Vec3,
    /// [`Part::carrying`].
    pub carries: bool,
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

    pub(super) fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// The parts of these that are no wall, at tick 0.
    pub(super) fn floors(&self) -> Vec<Part> {
        let floors = self
            .parts
            .iter()
            .filter(|p| p.soup.surface != Surface::Wall);
        floors.cloned().collect()
    }

    pub(super) fn move_to(&mut self, tick: u64, runs: &[Run]) {
        self.placed.clear();
        self.placed.extend(self.parts.iter().map(|part| {
            let at = |tick| part.path.place(part.elapsed(tick, runs));
            let now = at(tick);
            let before = [1, 2].map(|ticks| at(tick.saturating_sub(ticks)));
            let round = bounds(&part.soup, &now);
            let mut swept = bounds(&part.soup, &before[0]);
            swept.expand(round.min);
            swept.expand(round.max);
            Placed {
                now,
                before,
                bounds: round,
                swept,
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

    /// How the part with this collider index moves where it is at `point`.
    pub(super) fn motion(&self, collider: u32, point: Vec3) -> Option<Motion> {
        let index = collider.checked_sub(self.first)? as usize;
        let placed = self.placed.get(index)?;
        let own = placed.now.to_local(point);
        let hz = TickRate::DEFAULT.hz() as f32;
        let [one, two] = placed.before;
        let velocity = (placed.now.to_world(own) - one.to_world(own)) * hz;
        let turning = placed.now.turned_since(&one) * hz;
        Some(Motion {
            velocity,
            change: velocity - (one.to_world(own) - two.to_world(own)) * hz,
            turning,
            turning_change: turning - one.turned_since(&two) * hz,
            carries: self.parts[index].carries,
        })
    }

    /// The nearest face met by a point on its way from `from` a tick ago to `to` now, among those
    /// that faced it.
    pub(super) fn came_through(
        &self,
        from: Vec3,
        to: Vec3,
        skip: Option<u32>,
    ) -> Option<RaycastHit> {
        let mut nearest: Option<RaycastHit> = None;
        for (part, placed) in self.parts.iter().zip(&self.placed) {
            let soup = &part.soup;
            // Where `from` would be had it been fixed to the part.
            let start = placed.now.to_world(placed.before[0].to_local(from));
            let Some(ray) = toward(start, to) else {
                continue;
            };
            if !segment(&ray).overlaps(&placed.bounds) {
                continue;
            }
            let Some(hit) = nearest_faced(soup, inside(&ray, &placed.now), skip) else {
                continue;
            };
            if nearest.is_none_or(|best| hit.distance < best.distance) {
                nearest = Some(outside(&hit, &ray, &placed.now));
            }
        }
        nearest
    }

    /// Whether a part that can be touched came through `bounds` since the last tick.
    pub(super) fn near(&self, bounds: &Aabb) -> bool {
        self.parts.iter().zip(&self.placed).any(|(part, placed)| {
            part.soup.surface != Surface::Reset && bounds.overlaps(&placed.swept)
        })
    }
}

/// The ray from `from` to `to`; `None` between one point and itself.
pub(super) fn toward(from: Vec3, to: Vec3) -> Option<Ray> {
    let way = to - from;
    let length = way.length();
    (length > 0.0).then(|| Ray::new(from, way / length, length))
}

/// The nearest of the first few faces along `ray` that face where it comes from.
pub(super) fn nearest_faced<R: Raycaster>(
    geometry: &R,
    ray: Ray,
    skip: Option<u32>,
) -> Option<RaycastHit> {
    const FACES: usize = 8;
    let mut hits = [None; FACES];
    let count = geometry.raycast_all(ray, skip, false, &mut hits);
    let mut nearest: Option<RaycastHit> = None;
    for hit in hits[..count].iter().flatten() {
        let faced = hit.normal.dot(ray.direction) < 0.0;
        if faced && nearest.is_none_or(|best| hit.distance < best.distance) {
            nearest = Some(*hit);
        }
    }
    nearest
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
