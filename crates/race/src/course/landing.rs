//! The two roads a craft that has just come down is weighed between: the one it is tracked on
//! and the nearest of the whole track (`docs/gameplay/lap-counting.md`, "A craft that lands on
//! another road").
//!
//! Points only: how high a craft stands over one is asked of the race's own samples, which keep
//! the road's axes and edges.

use oag_core::math::Vec3;

use super::{Course, Fix};

/// A sample of the track, on the ring or on a route off it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoadPoint {
    /// A ring point.
    Ring(usize),
    /// Sample `sample` of [`Course::routes`]' `route`.
    Route { route: usize, sample: usize },
}

impl From<Fix> for RoadPoint {
    fn from(fix: Fix) -> Self {
        match fix {
            Fix::Ring { index, .. } => Self::Ring(index),
            Fix::Route { route, sample, .. } => Self::Route { route, sample },
        }
    }
}

impl Course {
    /// The sample [`Self::locate`] finds `position` on.
    #[must_use]
    pub fn tracked_point(&self, position: Vec3, hint: Option<usize>) -> Option<RoadPoint> {
        self.fix(position, hint).map(RoadPoint::from)
    }

    /// The nearest sample of the whole track, and the ring point that is a craft's place there:
    /// the hint its next [`Self::locate`] finds the same road from.
    ///
    /// A search of the whole track, for a craft that has come down off its road and not for
    /// every tick.
    #[must_use]
    pub fn nearest_point(&self, position: Vec3) -> Option<(RoadPoint, usize)> {
        let fix = self.fix_anywhere(position)?;
        Some((fix.into(), self.located(fix).index))
    }
}
