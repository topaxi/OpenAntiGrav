//! The look-back HUD's markers: every craft behind a view's own, and whether the player's
//! switch lets a title that hides its HUD draw them. The law of the picture is
//! `oag_hud::reverse_view`; where a craft lands on screen is the caller's, which knows its
//! camera.
//!
//! **Display only**, like the multiplayer tags: nothing here is read by the simulation.

use oag_hud::reverse_view::{FADE_DISTANCE, RearMarker, behind};
use oag_race::sight;

use crate::Race;

impl Race {
    /// Whether the player wants look-back markers (`REAR MARKERS`). Read only on a title
    /// whose look back takes the HUD off; the others always draw their own.
    pub fn set_rear_markers(&mut self, on: bool) {
        self.rear_markers_on = on;
    }

    /// The markers `viewer`'s look-back HUD draws: every other active craft behind it on the
    /// lap that `project`, given the craft and how far a marker reaches, places. The caller asks only while `viewer` looks back.
    #[must_use]
    pub fn rear_markers_over(
        &self,
        viewer: usize,
        mut project: impl FnMut(usize, f32) -> Option<sight::Projected>,
    ) -> Vec<RearMarker> {
        // Where looking back takes the HUD off the original draws no marker: ours are the
        // player's switch, against the computer alone. Several people keep the name tags.
        if self.rig().look_back_hides_hud && (!self.core.single_player() || !self.rear_markers_on) {
            return Vec::new();
        }
        let world = &self.core.sim.world;
        let length = self
            .core
            .sim
            .course
            .as_deref()
            .map(oag_race::Course::length);
        let own = world.ships[viewer].standing.progress;
        (0..usize::from(world.ship_count))
            .filter(|&target| target != viewer && world.ships[target].active)
            .filter(|&target| behind(own, world.ships[target].standing.progress, length))
            .filter_map(|target| {
                let projected = project(target, FADE_DISTANCE)?;
                Some(RearMarker {
                    slot: target,
                    screen: projected.screen,
                    distance: projected.distance,
                    armed: world.ships[target].pickup.weapon.is_some(),
                })
            })
            .collect()
    }
}

#[cfg(feature = "view")]
impl Race {
    /// Whether the view of the seat in `viewer` is looking back this frame.
    #[must_use]
    pub fn looks_back_from(&self, viewer: usize) -> bool {
        if viewer == self.core.player_slot() {
            self.view.looking_back(&self.core)
        } else {
            self.view.seat_looking_back(&self.core, viewer)
        }
    }

    /// [`Self::rear_markers_over`] through `viewer`'s own look-back camera, at the craft's drawn
    /// pose. Empty while it does not look back.
    pub(super) fn rear_markers_for(&self, viewer: usize) -> Vec<RearMarker> {
        if !self.looks_back_from(viewer) {
            return Vec::new();
        }
        let screen = self.sight_screen_of(viewer);
        let drawing = self.view.extra_viewpoint();
        if viewer == self.core.player_slot() {
            self.view.reset_viewpoint();
        } else {
            self.view.set_viewpoint(&self.core, viewer);
        }
        let markers = self.rear_markers_over(viewer, |target, range| {
            let body = self.view.body_between(&self.core, target);
            self.view
                .project_for_sight(&self.core, body.position, screen, range)
        });
        match drawing {
            Some(extra) => self.view.set_viewpoint(&self.core, extra),
            None => self.view.reset_viewpoint(),
        }
        markers
    }
}
