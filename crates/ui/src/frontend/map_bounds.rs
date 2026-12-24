//! How far the campaign map's view may travel: the original's scroll bounds,
//! rebuilt every frame from where the events' ground points stand.
//!
//! Law and evidence:
//! `docs/ghidra/functions/vita-2048-eu-v104/campaign-map-projection.md`, "Scroll bounds".

use super::campaign_map::{CampaignMap, MapEvent};
use super::canvas_camera::{self, Camera, VIEWPORT};
use super::*;

/// How far past the outermost ground points the bounds reach, across and down.
const MARGIN: (f32, f32) = (650.0, 300.0);

/// What a title's files give the single-player map: its events, and the cells
/// of the ones it gives no tile.
#[derive(Debug, Clone, Default)]
pub struct CampaignEvents {
    pub shown: Vec<MapEvent>,
    pub unshown: Vec<(f32, f32)>,
}

impl std::ops::Deref for CampaignEvents {
    type Target = [MapEvent];

    fn deref(&self) -> &[MapEvent] {
        &self.shown
    }
}

impl<'a> IntoIterator for &'a CampaignEvents {
    type Item = &'a MapEvent;
    type IntoIter = std::slice::Iter<'a, MapEvent>;

    fn into_iter(self) -> Self::IntoIter {
        self.shown.iter()
    }
}

impl CampaignMap {
    /// The least and greatest view offset along one axis: the content is the
    /// events' ground points widened by [`MARGIN`], and the view stays inside it.
    ///
    /// Across, the camera's shear makes the content move with the view, so each
    /// end is where a view comes to rest against bounds rebuilt around it.
    pub(super) fn limits(&self, axis: usize) -> (f32, f32) {
        let view = [VIEWPORT.0, VIEWPORT.1][axis];
        let now = self.scroll();
        let down = if axis == 0 {
            let (min, max) = self.limits(1);
            now.1.clamp(min, max)
        } else {
            now.1
        };
        let rest = |upper: bool| {
            (0..3).fold(now.0, |across, _| {
                let (min, max) = self.content(axis, (across, down));
                if upper { (max - view).max(min) } else { min }
            })
        };
        if axis == 0 {
            (rest(false), rest(true))
        } else {
            let (min, max) = self.content(axis, now);
            (min, (max - view).max(min))
        }
    }

    /// The scroll content along one axis, `(0, view)` on a map with no event.
    ///
    /// Every event counts, the ones with no tile included: hidden ones and,
    /// on the single-player map, the cells of [`CampaignMap::unshown`]. A
    /// downloadable node counts without its odd-column row. `offset` is the
    /// view the ground points are seen from.
    pub(super) fn content(&self, axis: usize, offset: (f32, f32)) -> (f32, f32) {
        let camera = Camera::scrolled(offset);
        let shown = self.events.iter().map(|event| match &event.tier {
            Some(tier) => (f32::from(tier.anchor.0), f32::from(tier.anchor.1)),
            None => Self::cell(event),
        });
        let unshown = self.tile.is_none().then_some(&self.unshown);
        let (low, high) = shown
            .chain(unshown.into_iter().flatten().copied())
            .map(|cell| {
                let at = camera.project(canvas_camera::cell_ground(cell));
                match axis {
                    0 => at.0 + offset.0,
                    _ => at.1 + offset.1,
                }
            })
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), at| {
                (low.min(at), high.max(at))
            });
        if low > high {
            return (0.0, [VIEWPORT.0, VIEWPORT.1][axis]);
        }
        let margin = [MARGIN.0, MARGIN.1][axis];
        (low - margin, high + margin)
    }
}

impl Frontend {
    /// The canvas cells of events the single-player map never draws but whose
    /// places still widen how far it scrolls.
    pub fn set_campaign_unshown(&mut self, cells: Vec<(f32, f32)>) {
        self.campaign.unshown = cells;
    }
}
