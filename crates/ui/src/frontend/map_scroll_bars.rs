//! The campaign map's two scroll thumbs: what the shell's `<TouchScroll>` shows of where the view
//! is, down the right edge and along the bottom one.
//!
//! Law and evidence: `docs/formats/2048-frontend.md`, "The campaign map's scroll thumbs". The
//! scroll item hides them when it loses focus (`barOffOnBlur`), which an open event card does.

use super::canvas_camera::{CENTRE, VIEWPORT};
use super::*;

/// A thumb's width, in viewport units.
const THICKNESS: f32 = 10.0;

/// One thumb's start and length: the view's share of the content `min..max`, held inside the
/// view. `None` when there is nothing to scroll.
fn thumb(at: f32, min: f32, max: f32, view: f32) -> Option<(f32, f32)> {
    let content = max - min;
    (content > view).then(|| {
        let length = view * view / content;
        (
            ((at - min) / content * view).clamp(0.0, view - length),
            length,
        )
    })
}

impl Frontend {
    /// Each thumb's box in the canvas viewport, the vertical one first.
    #[must_use]
    pub fn map_scroll_thumbs(&self) -> Option<[[f32; 4]; 2]> {
        if self.campaign.events.is_empty() || self.campaign.card.is_some() {
            return None;
        }
        let offset = self.campaign.scroll();
        // The original's scroll content is the events' projected positions themselves, which
        // `limits` states from the view's centre.
        let along = |axis: usize, at: f32, view: f32, centre: f32| {
            let (min, max) = self.campaign.limits(axis);
            thumb(at, min + centre, max + centre, view)
        };
        let (top, height) = along(1, offset.1, VIEWPORT.1, CENTRE.1)?;
        let (left, width) = along(0, offset.0, VIEWPORT.0, CENTRE.0)?;
        Some([
            [VIEWPORT.0 - THICKNESS, top, THICKNESS, height],
            [left, VIEWPORT.1 - THICKNESS, width, THICKNESS],
        ])
    }

    pub(super) fn draw_map_scroll_bars(&self, scale: (f32, f32), out: &mut Vec<Draw>) {
        let color = self.global_colour("Blue2048");
        for [x, y, width, height] in self.map_scroll_thumbs().into_iter().flatten() {
            out.push(Draw::Fill {
                rect: [x * scale.0, y * scale.1, width * scale.0, height * scale.1],
                color,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The original's live bounds and two live scroll positions against the thumbs of frames
    /// `13` (the view the map opens on) and `12` (after a tap on a tile).
    #[test]
    fn the_thumbs_are_the_ones_the_original_frames_show() {
        for (at, min, max, view, start, length) in [
            (746.6, -28.8, 5197.8, VIEWPORT.0, 142.0, 177.0),
            (2000.6, 1495.3, 4386.1, VIEWPORT.1, 95.0, 103.0),
            (425.1, -28.8, 5197.8, VIEWPORT.0, 84.0, 177.0),
            (1714.2, 1495.3, 4386.1, VIEWPORT.1, 41.0, 103.0),
        ] {
            let got = thumb(at, min, max, view).expect("more content than view");
            assert!(
                (got.0 - start).abs() < 1.5 && (got.1 - length).abs() < 1.5,
                "{got:?} for ({start}, {length})"
            );
        }
    }
}
