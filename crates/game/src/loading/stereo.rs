//! The loading screen in stereo 3D: the wave's lines at depths of their own, everything else at
//! screen depth (`docs/rendering/stereo.md`, "The loading wave").

use oag_raceplay::stereo::Side;
use oag_render::loading::{Quad, offset_bands};

use super::Screen;

impl Screen {
    /// Whether the wave stands in depth.
    #[must_use]
    pub fn wave_in_depth(&self) -> bool {
        self.has_wave() && self.wave_depth.is_some()
    }

    /// This frame's wave for one eye, or the mono one for `None`, the `f32` being the share of
    /// the authored depth drawn ([`oag_raceplay::stereo::Strength::depth_share`]).
    ///
    /// **One walk a frame.** The mono picture and the left eye walk it; the right eye draws
    /// the walk the left one took, so both eyes show the same line and the generator advances
    /// once.
    pub fn eye_quads(&mut self, eye: Option<(Side, f32)>) -> Vec<Quad> {
        if !matches!(eye, Some((Side::Right, _))) {
            self.walked = self.quads();
        }
        match (eye, self.wave_depth) {
            (Some((side, share)), Some(depth)) => {
                // Behind the screen the right eye's picture sits to the right of the left's.
                let half = match side {
                    Side::Left => -0.5,
                    Side::Right => 0.5,
                };
                offset_bands(&self.walked, depth.map(|d| d * share * half))
            }
            _ => self.walked.clone(),
        }
    }
}
