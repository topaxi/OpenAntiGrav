//! A craft that comes down on another stretch of the track than the one it left: its place, its
//! driver and its way back move to the road it is on (`docs/gameplay/lap-counting.md`, "A craft
//! that lands on another road").

use oag_core::math::Vec3;
use oag_gameplay::MAX_SHIPS;
use oag_race::course::RoadPoint;
use oag_vex::track::Sample;

use super::*;

/// How far over or under a road's line a craft on the ground can be and still be on that road.
///
/// A grounded craft is nearly always within 8 of its own, and roads that cross are 15
/// apart at the least. Ours: the original looks again past 100 units, whatever the craft
/// touches.
const ON_ROAD: f32 = 12.0;

/// Which craft are off the ground as a tick begins, each with the put-backs it has had: a craft
/// put back during the tick is on the ground too, and has not landed.
pub(super) type Flights = [Option<u32>; MAX_SHIPS];

impl RaceSim {
    /// The craft off the ground now, for [`Self::follow_landed_craft`] at the tick's end.
    pub(super) fn flights(&self) -> Flights {
        std::array::from_fn(|slot| {
            (self.world.ships[slot].physics.time_airborne > 0.0).then_some(self.respawns[slot])
        })
    }

    /// Moves every craft that touched down this tick on another road than its own to that road.
    ///
    /// The whole track is searched only for a craft that came down off its own road.
    // Out of line: `Race::tick_body` is close to what a MIPS branch reaches.
    #[inline(never)]
    pub(super) fn follow_landed_craft(&mut self, flights: &Flights) {
        for (slot, flight) in flights.iter().enumerate() {
            let ship = &self.world.ships[slot];
            let landed = *flight == Some(self.respawns[slot])
                && ship.in_world()
                && ship.physics.time_airborne == 0.0;
            if !landed {
                continue;
            }
            let position = ship.physics.body.position;
            let hint = ship.standing.course_index.map(|index| index as usize);
            let Some(index) = self.landed_elsewhere(position, hint) else {
                continue;
            };
            let index = u32::try_from(index).ok();
            self.world.ships[slot].standing.course_index = index;
            // The race rules follow only a craft a person flies.
            let rules = self.world.race.get_mut(slot);
            if let Some(race) = rules.filter(|race| race.course_index.is_some()) {
                race.course_index = index;
            }
            self.seat_driver(slot, position);
            // What is behind the craft now is this road, not the one it fell from.
            self.breadcrumbs[slot].start_from(position);
        }
    }

    /// The ring point of the road a craft on the ground at `position` is on, when that is not
    /// the one it is tracked on from `hint`.
    fn landed_elsewhere(&self, position: Vec3, hint: Option<usize>) -> Option<usize> {
        let course = self.course.as_deref()?;
        let own = self.sample_at(course.tracked_point(position, hint)?)?;
        if height_over(own, position).abs() <= ON_ROAD {
            return None;
        }
        let (point, index) = course.nearest_point(position)?;
        let under = self.sample_at(point)?;
        let across = (position - Vec3::from_array(under.pos)).dot(Vec3::from_array(under.lateral));
        let inside = across >= -under.half_width_left && across <= under.half_width_right;
        (inside && height_over(under, position).abs() <= ON_ROAD).then_some(index)
    }

    /// The spline's sample at a point of the course: the ring and each route are sampled alike in
    /// both. `None` on a route no line was built for.
    pub(super) fn sample_at(&self, point: RoadPoint) -> Option<&Sample> {
        match point {
            RoadPoint::Ring(index) => self.ai_sample(index),
            RoadPoint::Route { route, sample } => {
                let line = self.routes.iter().find(|r| r.course_route == route)?;
                self.spline
                    .sample(*line.order.get(line.kept + sample)? as usize)
            }
        }
    }
}

/// How high `position` is over the road at `sample`, along the road's own up.
fn height_over(sample: &Sample, position: Vec3) -> f32 {
    let up = -Vec3::from_array(sample.down).normalize_or_zero();
    (position - Vec3::from_array(sample.pos)).dot(up)
}
