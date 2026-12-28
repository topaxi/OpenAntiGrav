//! Which authored sections a craft and a camera are in, the input of the visibility sets:
//! the desktop's rule, and a console port's.

use oag_core::math::Vec3;
use oag_mesh::pvs::UNPLACED;

use crate::RaceSim;

/// How many half-widths from the nearest spline sample a point may be and still be trusted
/// to be in that sample's section. A craft that has fallen off, gone airborne over a gap or
/// been knocked into scenery is usually still inside some authored box, and culling to a
/// section there is the most visible way this could fail, so distance to the racing line
/// gates it instead.
///
/// Three half-widths is deliberately loose: it must not trip during ordinary wide cornering,
/// only when the craft is somewhere the authored partition was not drawn around. Widening it
/// costs nothing but a little culling; narrowing it risks pop-in. There is no recovered value
/// to match - the original does not have this problem, because it never culls to a camera.
pub(super) const OFF_TRACK_HALF_WIDTHS: f32 = 3.0;

/// How many samples either side of the craft's own the camera is looked for in.
///
/// At four samples per control-point interval this is a couple of dozen intervals of track,
/// far more than a chase camera trails by, and about thirty-five times cheaper than the
/// whole-table scan it replaces. Missing is safe - see [`Spline::nearest_within`].
const CAMERA_SEARCH_SAMPLES: usize = 96;

impl RaceSim {
    /// The sections of the craft in `slot` and of a camera at `camera`, for
    /// [`oag_mesh::pvs::VisibleSet::around`]; [`UNPLACED`] means "do not trust this", which
    /// the set turns into *draw everything*. See `Race::visibility_sections` for when.
    #[must_use]
    pub fn visibility_sections(&self, slot: usize, camera: Vec3) -> (u8, u8) {
        if self.respawn_cooldown[slot] > 0 {
            return (UNPLACED, UNPLACED);
        }
        let ship = &self.world.ships[slot];
        // The simulation already located the craft this tick and left the sample index in
        // `Ship::segment`, so the craft's half is a table read rather than a second scan of
        // the whole track. `u16::MAX` is the never-located sentinel, and it is out of range
        // of any real table, so the bounds check covers both.
        let Some(index) = self.located_sample(ship) else {
            return (UNPLACED, UNPLACED);
        };
        let craft = self.section_of(index, ship.physics.body.position);
        // The camera is a chase spring a few units behind, so it is a few samples away in the
        // same table. See `Spline::nearest_within` for why a local search is allowed to miss.
        let camera = match self
            .spline
            .nearest_within(camera, index, CAMERA_SEARCH_SAMPLES)
        {
            Some((camera_index, _, _)) => self.section_of(camera_index, camera),
            None => UNPLACED,
        };
        (craft, camera)
    }

    /// The section of the craft in `slot`, or [`UNPLACED`] where it cannot be told.
    #[cfg(feature = "camera")]
    pub(super) fn section_of_slot(&self, slot: usize) -> u8 {
        let ship = &self.world.ships[slot];
        let Some(index) = self.located_sample(ship) else {
            return UNPLACED;
        };
        self.section_of(index, ship.physics.body.position)
    }

    /// The spline sample under a craft: the one the last tick left in `Ship::segment`, or, **before any tick has
    /// run**, the nearest sample to where it stands. A posed capture runs no tick and a race's first frame is drawn
    /// before its first, so `segment` is still its start value, `0`, far from where the pose put the craft; the
    /// craft read as [`UNPLACED`] and the visible set fell to *draw everything*. On
    /// `pulse-psp-race/talons-alongside` the terrain and mountains the original's mask leaves out were drawn over
    /// the tunnel's ceiling. Read only: `segment` stays as the tick left it.
    ///
    /// **Only at tick 0.** Once a tick has run a craft that reads [`UNPLACED`] is off the track, airborne or under a
    /// stretch that crosses itself, and a global scan could take it to the wrong stretch (the bridge above the
    /// road): that stays *draw everything*, as `Race::visibility_sections` documents.
    pub(super) fn located_sample(&self, ship: &oag_gameplay::Ship) -> Option<usize> {
        self.located_from(ship, usize::from(ship.segment))
    }

    /// [`Self::located_sample`] from `index`, where the simulation last had the craft.
    pub(super) fn located_from(&self, ship: &oag_gameplay::Ship, index: usize) -> Option<usize> {
        if index < self.spline.len()
            && self.section_of(index, ship.physics.body.position) != UNPLACED
        {
            return Some(index);
        }
        if self.world.tick > 0 {
            return None;
        }
        let (index, _, _) = self.spline.nearest(ship.physics.body.position)?;
        Some(index)
    }

    /// The section of the sample at `index`, or [`UNPLACED`] when `position` is
    /// too far from it to trust. See `Race::visibility_sections`.
    pub(super) fn section_of(&self, index: usize, position: Vec3) -> u8 {
        let Some(sample) = self.spline.sample(index) else {
            return UNPLACED;
        };
        let distance = (Vec3::from_array(sample.pos) - position).length();
        let half_width = sample.half_width_left.max(sample.half_width_right);
        if distance > half_width * OFF_TRACK_HALF_WIDTHS {
            return UNPLACED;
        }
        sample.section_id
    }
}
