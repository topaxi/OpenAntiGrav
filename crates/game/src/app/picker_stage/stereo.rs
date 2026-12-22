//! The ship-select craft in stereo 3D (`docs/rendering/stereo.md`, "The ship-select craft").
//!
//! The session names the eye before each eye's draw ([`PickerStage::set_stereo_eye`]); only the
//! craft's camera reads it, so the screen's text, stills and panels stay at screen depth. The
//! track model and the slideshow stills are flat.

use oag_core::math::Mat4;
use oag_raceplay::stereo::Eye;
use oag_ui_screens::picker;

use super::PickerStage;

impl PickerStage {
    /// Draws the craft as `eye` sees it from here on; `None` draws mono.
    pub(crate) fn set_stereo_eye(&mut self, eye: Option<Eye>) {
        self.eye = eye;
    }

    /// Whether this screen draws a craft mesh, which is what 3D can put at depth.
    pub(crate) fn draws_craft(&self) -> bool {
        self.model.kind() == picker::Kind::Ship
            && (self.previews.meshes || self.previews.ship_hull.is_some())
    }

    /// The eye the craft is drawn for, `None` on a track screen.
    pub(super) fn craft_eye(&self) -> Option<Eye> {
        self.eye.filter(|_| self.draws_craft())
    }
}

/// `view_projection` of a camera standing at the origin and looking down `-Z`, as the craft's
/// screens pose it, through `eye`: the offset goes in the view, which is the identity, and the
/// shift after the projection.
pub(super) fn through(eye: Option<Eye>, view_projection: Mat4) -> Mat4 {
    eye.map_or(view_projection, |eye| {
        eye.projection(view_projection) * eye.view(Mat4::IDENTITY)
    })
}
