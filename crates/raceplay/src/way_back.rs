//! Whether the road an opponent is on under its line is the circuit's own: it climbs back to
//! the line inside the corridor.
//!
//! **Ours.** 2048's and Omega's `arena` run their line over a deck, and the field drives the
//! road under it, which a ramp brings back up to the line. Pulse's `23_Track` has a road under
//! its line too, and that one ends at a wall. A craft pushed out of its corridor for a moment
//! on the way down to either looks the same to the rescue for a road under the circuit: inside
//! the corridor again, at racing speed. What tells them apart is where the road goes
//! (`docs/gameplay/ai.md`, "The race's beneath rescue asks the same").

use oag_core::math::Vec3;
use oag_physics::{Ray, Raycaster};

use crate::RaceSim;

/// How far ahead the road is followed, in world units. **Chosen**: `arena`'s
/// road runs 365 under the line.
const REACH: f32 = 600.0;

/// How far over the road it is followed, so that a bump in it is not a wall. **Chosen**.
const CLEARANCE: f32 = 2.0;

/// How far the road may rise or drop from one line sample to the next. **Chosen**.
const STEP: f32 = 8.0;

/// How near under the line the road has to come. **Chosen**.
const AT_THE_LINE: f32 = 5.0;

impl RaceSim {
    /// Whether the road under opponent `slot`, followed along its line at the craft's own
    /// distance across it, comes back up to the line without a gap, a wall or an edge of the
    /// corridor. Only for a craft inside its corridor.
    pub(super) fn road_leads_back(&self, slot: usize) -> bool {
        let line = self.line_of(slot);
        let position = self.world.ships[slot].physics.body.position;
        let from = self.world.ships[slot].driver.index as usize;
        if line.outside_the_corridor(from, position) {
            return false;
        }
        let Some(frame) = line.corridor_at(from) else {
            return false;
        };
        let across = (position - line.point(from)).dot(frame.lateral);
        let mut here = position;
        let mut travelled = 0.0;
        for index in from + 1..from + line.len() {
            travelled += line.point(index - 1).distance(line.point(index));
            let (Some(frame), Some(sample)) = (
                line.corridor_at(index),
                self.ai_sample_for(slot, index % line.len()),
            ) else {
                return false;
            };
            if travelled > REACH {
                return false;
            }
            let up = -Vec3::from_array(sample.down).normalize_or_zero();
            let over = line.point(index) + frame.lateral * across.clamp(frame.left, frame.right);
            let level = over + up * (here - over).dot(up);
            let ray = Ray::new(level + up * STEP, -up, 2.0 * STEP + CLEARANCE);
            let Some(road) = Raycaster::raycast(self.collision(), ray, None, true)
                .filter(|hit| hit.surface.is_hoverable())
            else {
                return false;
            };
            let next = road.point + up * CLEARANCE;
            let way = next - here;
            let length = way.length();
            if length > 0.0
                && Raycaster::raycast(
                    self.collision(),
                    Ray::new(here, way / length, length),
                    None,
                    true,
                )
                .is_some()
            {
                return false;
            }
            if (over - next).dot(up) < AT_THE_LINE && !line.is_unsupported(index) {
                return true;
            }
            here = next;
        }
        false
    }
}
