//! Whether a craft at a given speed leaves the road over a crest and comes down
//! off it: what a boost has to know that the corner model does not.
//!
//! The corner model ([`Line::curvature`]) is a grip law: it reads a crest as a
//! bend and asks whether the hull can turn through it. It has no notion of the
//! craft leaving the ground, and a boosted craft over a long convex climb does:
//! it then flies straight on while the road turns under it.

use oag_core::math::Vec3;

use super::Line;

/// The two pulls the physics puts on a craft (`oag_physics::passive::gravity`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gravity {
    /// Units/s² while grounded: a crest is left once `speed² x crest` exceeds it.
    ///
    /// The hover spring pulls a lifting craft back down as well, so this alone
    /// calls some crests left that the craft would hold: the side a boost should
    /// err on.
    pub grounded: f32,
    /// Units/s² in the air.
    pub flight: f32,
}

/// The chord a crest is read over, about a hull's length. **Chosen, not measured.**
const CREST_CHORD: f32 = 10.0;

/// How far apart along the line a crest is looked for. **Chosen, not measured.**
const CREST_STEP: f32 = 5.0;

/// The fixed timestep a flight is followed at (ADR-0007).
const DT: f32 = 1.0 / 60.0;

/// Ticks of flight followed before it counts as never coming down on the road.
const FLIGHT_TICKS: u32 = 240;

/// The least the road's up may share with world up for a crest on it to be
/// read: a loop or a wall ride is held by its magstrip, not by gravity.
const UPRIGHT: f32 = 0.8;

/// How many samples either side of the last one a flight's place on the line is
/// looked for in.
const FLIGHT_WINDOW: usize = 48;

impl Line {
    /// Whether a craft holding `speed` from `index` for `distance` leaves the
    /// road over a crest and is further from the line than the corridor is
    /// wide at any tick before it is back down on the road.
    ///
    /// From every crest that launches it, it flies along the chord it climbed at
    /// `speed`, falling at `gravity.flight`, with the line followed under it; a
    /// hop that comes down on the road is no stray. `false` on a line with no corridor (no room is known)
    /// and over road that is not upright.
    #[must_use]
    pub fn flight_strays(&self, index: usize, distance: f32, speed: f32, gravity: Gravity) -> bool {
        if self.points.len() < 3 || self.corridor.is_empty() || gravity.grounded <= 0.0 {
            return false;
        }
        let along = self.spaced(index, distance + 2.0 * CREST_CHORD, CREST_STEP);
        let chord = (CREST_CHORD / CREST_STEP) as usize;
        along.windows(2 * chord + 1).any(|w| {
            self.launch(w[0], w[chord], w[2 * chord], speed, gravity.grounded)
                .is_some_and(|(from, start, velocity)| {
                    self.comes_down_off(from, start, velocity, gravity.flight)
                })
        })
    }

    /// Points every `step` along the line from `index` for `distance`, each
    /// with the segment it lies on.
    fn spaced(&self, index: usize, distance: f32, step: f32) -> Vec<(usize, Vec3)> {
        let count = self.points.len();
        let mut out = Vec::new();
        let mut at = index % count;
        // How far along segment `at` the next point lies.
        let mut into = 0.0;
        let mut walked = 0.0;
        while walked <= distance && out.len() <= count * 8 {
            let next = (at + 1) % count;
            let length = self.points[at].distance(self.points[next]);
            if into > length {
                into -= length;
                at = next;
                if at == index % count {
                    break;
                }
                continue;
            }
            let fraction = if length > f32::EPSILON {
                into / length
            } else {
                0.0
            };
            out.push((
                at,
                self.points[at] + (self.points[next] - self.points[at]) * fraction,
            ));
            into += step;
            walked += step;
        }
        out
    }

    /// Where a craft at `speed` over the crest the three points `a`, `b`, `c`
    /// trace leaves the road: the segment, the point and its velocity, or `None`
    /// where the road holds it.
    fn launch(
        &self,
        (at, a): (usize, Vec3),
        (from, b): (usize, Vec3),
        (_, c): (usize, Vec3),
        speed: f32,
        grounded: f32,
    ) -> Option<(usize, Vec3, Vec3)> {
        // A gap is a takeoff, refused on its own (`Line::takeoff_within`).
        if self.is_unsupported(at) || self.is_unsupported(from) {
            return None;
        }
        let into = b - a;
        let out_of = c - b;
        if into.length() <= f32::EPSILON || out_of.length() <= f32::EPSILON {
            return None;
        }
        let travelled = (into.length() + out_of.length()) * 0.5;
        let into = into.normalize_or_zero();
        let out_of = out_of.normalize_or_zero();
        let up = self.corridor_at(at)?.lateral.cross(into);
        if up.y < UPRIGHT {
            return None;
        }
        // The climb angle of a unit chord is `pi/2 - acos(y)`; the `pi/2` cancels.
        let crest = oag_core::math::acos(out_of.y.clamp(-1.0, 1.0))
            - oag_core::math::acos(into.y.clamp(-1.0, 1.0));
        (crest > 0.0 && speed * speed * (crest / travelled) > grounded).then_some((
            from,
            b,
            into * speed,
        ))
    }

    /// Whether a craft flying from `start` at `velocity`, falling at `flight`,
    /// is further from the line than its corridor is wide before it is back
    /// down on the road under it.
    fn comes_down_off(&self, from: usize, start: Vec3, velocity: Vec3, flight: f32) -> bool {
        let mut position = start;
        let mut velocity = velocity;
        let mut near = from;
        for _ in 0..FLIGHT_TICKS {
            velocity = Vec3::new(velocity.x, velocity.y - flight * DT, velocity.z);
            position += velocity * DT;
            near = self.nearest(position, near, FLIGHT_WINDOW);
            let (on, road) = self.under(near, position);
            let Some(frame) = self.corridor_at(on) else {
                return false;
            };
            // The line may run along either edge of its corridor, so the room the field is
            // known to have either side of it is the corridor's whole width.
            let across = (position - road).dot(frame.lateral);
            if across.abs() > frame.right - frame.left {
                return true;
            }
            if position.y <= road.y {
                return false;
            }
        }
        true
    }

    /// The point of the line nearest `position` on the segments either side of
    /// sample `near`, and the segment it lies on.
    fn under(&self, near: usize, position: Vec3) -> (usize, Vec3) {
        let count = self.points.len();
        let closest = |at: usize| {
            let a = self.points[at];
            let b = self.points[(at + 1) % count];
            let along = b - a;
            let length = along.length_squared();
            let t = if length > f32::EPSILON {
                ((position - a).dot(along) / length).clamp(0.0, 1.0)
            } else {
                0.0
            };
            a + along * t
        };
        let before = (near + count - 1) % count;
        let (p, q) = (closest(before), closest(near));
        if p.distance_squared(position) < q.distance_squared(position) {
            (before, p)
        } else {
            (near, q)
        }
    }
}
