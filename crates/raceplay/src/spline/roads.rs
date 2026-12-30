//! Whether a place is on the road of a path, asked of only those control points it can be near.

use oag_core::math::Vec3;
use oag_vex::track::{Path, SplinePoint};

/// How far past its authored edges a craft is still on a road.
const EDGE: f32 = 2.0;

/// How far from the surface it may be.
const HEIGHT: f32 = 20.0;

/// How far along the road from the control point asked.
const ALONG: f32 = 8.0;

/// Far above the few roundings in [`over`].
const ROOM: f32 = 1.001;

/// The roads of a track's paths, in blocks of neighbouring control points.
///
/// A path has hundreds of points of over a hundred bytes each, and a Quake asks for every craft
/// and every laid mine on every tick: a console's cache holds these and not the points.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Roads(Vec<Vec<Block>>);

/// A block's first point, and how far from it a place on the road of any of its points can be.
#[derive(Debug, Clone, PartialEq)]
struct Block {
    first: Vec3,
    reach: f32,
}

impl Roads {
    /// Points in a block.
    const BLOCK: usize = 16;

    pub(super) fn of(paths: &[Path]) -> Self {
        let block = |points: &[SplinePoint]| {
            let first = lifted(&points[0]);
            let reach = points
                .iter()
                .map(|point| lifted(point).distance(first) + longest(point))
                .fold(0.0, f32::max);
            Block { first, reach }
        };
        let blocks = |path: &Path| path.points.chunks(Self::BLOCK).map(block).collect();
        Self(paths.iter().map(blocks).collect())
    }

    /// Whether `position` is on the road of any of `points`, which are those of `path`.
    pub(super) fn hold(&self, path: u16, points: &[SplinePoint], position: Vec3) -> bool {
        self.0[usize::from(path)]
            .iter()
            .zip(points.chunks(Self::BLOCK))
            .filter(|(block, _)| !past(position - block.first, block.reach))
            .flat_map(|(_, points)| points)
            .any(|point| {
                let away = position - lifted(point);
                !past(away, longest(point)) && over(point, away)
            })
    }
}

fn lifted(point: &SplinePoint) -> Vec3 {
    Vec3::from_array(point.lifted_pos())
}

/// Whether a place `away` from `point` stands on the road there.
fn over(point: &SplinePoint, away: Vec3) -> bool {
    let lateral = Vec3::from_array(point.lateral).normalize_or_zero();
    let tangent = Vec3::from_array(point.tangent).normalize_or_zero();
    let across = away.dot(lateral);
    let along = away.dot(tangent);
    along.abs() <= ALONG
        && across >= -(point.half_width_left + EDGE)
        && across <= point.half_width_right + EDGE
        && (away - lateral * across - tangent * along).length() <= HEIGHT
}

/// How far from `point` a place [`over`] takes can be: the furthest across, along and up put
/// together.
fn longest(point: &SplinePoint) -> f32 {
    point.half_width_left.max(point.half_width_right) + EDGE + ALONG + HEIGHT
}

/// Whether `away` is certainly longer than `reach`. A length that is not a number is not.
fn past(away: Vec3, reach: f32) -> bool {
    let most = reach * ROOM;
    away.length_squared() > most * most
}

#[cfg(test)]
mod tests;
