//! What can be seen from a place: the section mask of the nearest point of the camera's path.
//!
//! The points are kept in order along one axis, so the search walks outwards from the place
//! and stops where that axis alone is already farther than the best found.

use oag_console_pack as pack;
use oag_core::math::Vec3;

/// The radius a craft is culled as. **Chosen**.
pub const CRAFT_RADIUS: f32 = 8.0;

#[derive(Debug)]
struct Point {
    at: Vec3,
    /// Its place in the pack: of two equally near, the earlier one wins.
    order: u32,
    visible: u64,
}

#[derive(Debug)]
pub struct Sight {
    points: Vec<Point>,
}

impl Sight {
    #[must_use]
    pub fn new(path: &[pack::PathPoint]) -> Self {
        let mut points: Vec<Point> = path
            .iter()
            .enumerate()
            .map(|(order, point)| Point {
                at: Vec3::from_array(point.position),
                order: order as u32,
                visible: point.visible,
            })
            .collect();
        points.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
        Self { points }
    }

    /// Everything where there is no path.
    #[must_use]
    pub fn from(&self, place: Vec3) -> u64 {
        let split = self.points.partition_point(|point| point.at.x < place.x);
        let mut best = (f32::INFINITY, u32::MAX, u64::MAX);
        let mut take = |point: &Point| {
            let along = point.at.x - place.x;
            if along * along > best.0 {
                return false;
            }
            let far = point.at.distance_squared(place);
            if far < best.0 || (far == best.0 && point.order < best.1) {
                best = (far, point.order, point.visible);
            }
            true
        };
        for point in &self.points[split..] {
            if !take(point) {
                break;
            }
        }
        for point in self.points[..split].iter().rev() {
            if !take(point) {
                break;
            }
        }
        best.2
    }
}
