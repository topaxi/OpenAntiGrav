//! The few road triangles one hull's shadow can stand on, for the hundreds of points it is
//! laid on them by.

use std::sync::Arc;

use oag_core::math::Vec3;
use oag_physics::collide::{
    Aabb, CollisionWorld, Fixed, Ray, Surface, TriangleSoup, segment_triangle,
};

use super::MAX_HITS;

/// One triangle a cast can meet.
#[derive(Debug, Clone, Copy)]
struct Tile {
    bounds: Aabb,
    corners: [Vec3; 3],
    hoverable: bool,
}

impl Tile {
    fn new(surface: Surface, corners: [Vec3; 3]) -> Self {
        let mut bounds = Aabb::EMPTY;
        for corner in corners {
            bounds.expand(corner);
        }
        Self {
            bounds,
            corners,
            hoverable: surface.is_hoverable(),
        }
    }
}

/// The circuit's triangles near one hull, gathered once and asked by every point of it.
///
/// [`Self::nearest_floor`] answers what `CollisionWorld::raycast_all` and a search of its hits
/// for the nearest hoverable one do, to the bit, but tests a crossed triangle once and
/// works out only where it is crossed: a hull asks about a hundred times a tick.
#[derive(Debug, Default)]
pub(super) struct FloorPatch {
    tiles: Vec<Tile>,
    /// The circuit's standing half, which [`Self::strips`] was read off.
    world: Option<Arc<Fixed>>,
    /// Every triangle of each collider a hull has come near, by collider: a craft stays over the
    /// same few for many ticks. Empty until then.
    strips: Vec<Vec<Tile>>,
}

impl FloorPatch {
    /// Refills the patch with what a cast inside `bounds` can meet, in the world's query order.
    /// What moves is asked for every time: only the ground is kept.
    pub(super) fn gather(&mut self, world: &CollisionWorld, bounds: &Aabb) {
        if !self
            .world
            .as_ref()
            .is_some_and(|kept| Arc::ptr_eq(kept, world.fixed()))
        {
            self.strips.clear();
            self.strips.resize_with(world.colliders().len(), Vec::new);
            self.world = Some(Arc::clone(world.fixed()));
        }
        self.tiles.clear();
        for (soup, strip) in world.colliders().iter().zip(&mut self.strips) {
            if soup.surface().is_skipped_by_default() || !bounds.overlaps(&soup.bounds()) {
                continue;
            }
            if strip.is_empty() {
                strip.extend(tiles_of(soup));
            }
            self.tiles
                .extend(strip.iter().filter(|tile| bounds.overlaps(&tile.bounds)));
        }
        let tiles = &mut self.tiles;
        world.moving_triangles(bounds, |surface, corners| {
            if !surface.is_skipped_by_default() {
                tiles.push(Tile::new(surface, corners));
            }
        });
    }

    /// Where `ray`, which lies inside the gathered bounds, first meets a hoverable surface among
    /// the first [`MAX_HITS`] triangles it crosses.
    pub(super) fn nearest_floor(&self, ray: Ray) -> Option<Vec3> {
        let (from, to) = (ray.origin, ray.end());
        let segment = Aabb::from_segment(from, to);
        let mut nearest: Option<(f32, f32)> = None;
        let mut crossed = 0;
        for tile in &self.tiles {
            if crossed == MAX_HITS {
                break;
            }
            if !segment.overlaps(&tile.bounds) {
                continue;
            }
            let [a, b, c] = tile.corners;
            let Some(hit) = segment_triangle(from, to, a, b, c) else {
                continue;
            };
            crossed += 1;
            let distance = hit.t * ray.length;
            if tile.hoverable && nearest.is_none_or(|(best, _)| distance < best) {
                nearest = Some((distance, hit.t));
            }
        }
        nearest.map(|(_, t)| from + (to - from) * t)
    }
}

fn tiles_of(soup: &TriangleSoup) -> impl Iterator<Item = Tile> {
    (0..soup.triangle_count())
        .filter_map(|at| soup.triangle(at))
        .map(|corners| Tile::new(soup.surface(), corners))
}

#[cfg(test)]
mod tests;
