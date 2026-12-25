//! Where the Quake wave is on the road, and what a craft's lock-on says: the two things the
//! sound of a race needs that a drawing would otherwise work out.

use oag_core::math::Vec3;
use oag_race::sight;
use oag_race::Course;

use crate::SimRace;

impl SimRace {
    /// The midpoint of the road under the Quake wave, while one travels: where
    /// [`oag_gameplay::cue::Cue::QuakeTravel`] is heard from. The title's own law; a
    /// drawing with QUAKE LIFTS SHIPS keeps its own point on the line its hulls ride.
    #[must_use]
    pub fn quake_heard_from(&self) -> Option<Vec3> {
        let wave = self.sim.world.quake?;
        let (left, right, _) = if self.sim.quake_hit.rides_wave() {
            ridden_road(self, &wave)
        } else {
            road_near(self, wave.progress)
        }?;
        Some((left + right) * 0.5)
    }

    /// What the player's lock-on is doing, off the lock the simulation itself keeps
    /// ([`crate::RaceSim::lock_of`]): the value `~ROCKLOCK` plays off where no reticle is drawn.
    #[must_use]
    pub fn lock_state(&self) -> sight::State {
        self.sim.lock_of(self.player_slot()).state()
    }
}

/// The road's two edges and its up at the ring point nearest `progress`.
pub(crate) fn road_near(core: &SimRace, progress: f32) -> Option<(Vec3, Vec3, Vec3)> {
    let course = core.sim.course.as_deref()?;
    let position = course.position(course_index_near_progress(course, progress)?)?;
    let (_, sample, _) = core.sim.spline.nearest(position)?;
    let lateral = Vec3::from_array(sample.lateral);
    let centre = Vec3::from_array(sample.pos);
    Some((
        centre - lateral * sample.half_width_left,
        centre + lateral * sample.half_width_right,
        up_of(sample),
    ))
}

/// The two ends of the line HD's law lifts the road along, and the road's up under it.
pub(crate) fn ridden_road(
    core: &SimRace,
    wave: &oag_weapons::projectile::quake::Wave,
) -> Option<(Vec3, Vec3, Vec3)> {
    let line = core.sim.quake_line(wave)?;
    let (_, sample, _) = core.sim.spline.nearest((line.left + line.right) * 0.5)?;
    Some((line.left, line.right, up_of(sample)))
}

/// A track sample's up, `Y` where it authors no axis.
fn up_of(sample: &oag_vex::track::Sample) -> Vec3 {
    (-Vec3::from_array(sample.down))
        .try_normalize()
        .unwrap_or(Vec3::Y)
}

/// The course ring point whose own progress is nearest `progress`, by
/// circular distance.
///
/// A full scan rather than a binary search: `Course::progress_at` wraps at
/// the ring's own start index and is not monotonic in ring-index order
/// across that wrap, so a search that assumed monotonicity would find the
/// wrong point near the start line. The same "flat scan rather than a
/// spatial index" shape `Course::locate`'s own module doc comment argues
/// for, determinism aside: an occasional per-tick walk over a few thousand
/// points is cheap next to a wrong answer at a wrap, and this runs once a
/// tick for the one Quake wave that can ever exist, not once per craft.
///
/// `None` for an empty course.
fn course_index_near_progress(course: &Course, progress: f32) -> Option<usize> {
    let length = course.length();
    (0..course.len())
        .filter_map(|index| {
            let at = course.progress_at(index)?;
            let raw = (at - progress).abs();
            let delta = if length > 0.0 {
                raw.min(length - raw)
            } else {
                raw
            };
            Some((index, delta))
        })
        .min_by(|(_, a), (_, b)| a.total_cmp(b))
        .map(|(index, _)| index)
}
